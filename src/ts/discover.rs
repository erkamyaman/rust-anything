//! Finds the packages and source files of a JS/TS repository.

use crate::walk::Canonical;
use std::path::Path;

use anyhow::{Context, Result};

/// A folder with a `package.json`.
#[derive(Clone, Debug)]
pub struct Package {
    pub name: String,
    /// Path relative to the root, `/`-separated; empty for the root.
    pub dir: String,
    /// `dir/src` when it exists, else `dir`.
    pub src_root: String,
    /// Runtime dependencies (`dependencies`, `peerDependencies`, `optionalDependencies`).
    pub deps: Vec<String>,
    pub dev_deps: Vec<String>,
    /// Namespaces the package's own code declares (PHP's PSR-4 `autoload` and `autoload-dev`
    /// prefixes); empty for the other languages.
    pub namespaces: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Source,
    Test,
    /// Components and single-file components: flagged, not ported.
    Ui,
}

#[derive(Clone, Debug)]
pub struct SourceFile {
    /// Path relative to the root, `/`-separated.
    pub path: String,
    pub package: usize,
    pub kind: FileKind,
}

#[derive(Debug)]
pub struct Workspace {
    pub packages: Vec<Package>,
    pub files: Vec<SourceFile>,
}

/// Folders that never hold product code.
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "fixtures",
    "__fixtures__",
    "__snapshots__",
    "playground",
    "examples",
];
/// Build output, skipped beside a `package.json` (or at the root): `src/commands/build` is code.
const OUTPUT_DIRS: &[&str] = &["dist", "build", "out", "target", "coverage"];
pub(crate) const SOURCE_EXTS: &[&str] = &["ts", "mts", "cts", "js", "mjs", "cjs"];
pub(crate) const UI_EXTS: &[&str] = &["tsx", "jsx", "vue", "svelte", "astro"];
const TEST_DIRS: &[&str] = &["test", "tests", "__tests__", "__mocks__", "e2e"];
/// `login.test.ts`, `login.cy.ts` (Cypress), `login.e2e.ts`, `app.e2e-spec.ts` (Nest).
const TEST_NAMES: &[&str] = &[".test.", ".spec.", ".cy.", ".e2e.", ".e2e-spec."];

/// Whether discovery skips the folder named `name` under `parent`, in the repository `top`,
/// because of that name. The obligation registry asks here too, so the folders it calls skipped
/// are the ones the walk below leaves out.
pub(crate) fn skips(top: &Path, parent: Option<&Path>, name: &str) -> bool {
    SKIP_DIRS.contains(&name)
        || (OUTPUT_DIRS.contains(&name)
            && parent.is_some_and(|parent| parent == top || parent.join("package.json").is_file()))
}

pub fn discover(root: &Path) -> Result<Workspace> {
    let mut manifests = Vec::new();
    let mut candidates = Vec::new();
    let top = root.to_path_buf();
    use crate::walk::Entries;
    let walker = crate::walk::filtered(root, move |entry| {
        let name = entry.file_name().to_string_lossy();
        !(entry.file_type().is_some_and(|t| t.is_dir())
            && skips(&top, entry.path().parent(), &name))
    })
    .hidden(true)
    .require_git(false)
    .entries();
    for entry in walker {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) if e.depth().is_some_and(|d| d > 0) => continue,
            Err(e) => return Err(e.into()),
        };
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(root) else {
            continue;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if rel == "package.json" || rel.ends_with("/package.json") {
            manifests.push(rel);
        } else if let Some(kind) = classify(&rel) {
            candidates.push((rel, kind));
        }
    }

    let mut packages = Vec::new();
    for rel in &manifests {
        if let Some(package) = read_package(root, rel)? {
            packages.push(package);
        }
    }
    if !packages.iter().any(|p: &Package| p.dir.is_empty()) {
        let name = root
            .canonical()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "root".into());
        packages.push(Package {
            src_root: if root.join("src").is_dir() {
                "src".into()
            } else {
                String::new()
            },
            name,
            dir: String::new(),
            deps: Vec::new(),
            dev_deps: Vec::new(),
            namespaces: Vec::new(),
        });
    }
    packages.sort_by(|a, b| a.dir.cmp(&b.dir));

    candidates.sort_by(|a, b| a.0.cmp(&b.0));
    let files = candidates
        .into_iter()
        .map(|(path, kind)| SourceFile {
            package: owning_package(&packages, &path),
            path,
            kind,
        })
        .collect();
    Ok(Workspace { packages, files })
}

/// What a file is, or `None` when it is not code we analyze.
fn classify(rel: &str) -> Option<FileKind> {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let ext = name.rsplit_once('.').map(|(_, e)| e)?;
    if name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts") {
        return None;
    }
    // Tool configs (`vite.config.ts`, `eslint.config.js`) are not product code.
    if name.contains(".config.") || name.starts_with('.') {
        return None;
    }
    let is_test = TEST_NAMES.iter().any(|mark| name.contains(mark))
        || rel.split('/').any(|part| TEST_DIRS.contains(&part));
    if SOURCE_EXTS.contains(&ext) {
        Some(if is_test {
            FileKind::Test
        } else {
            FileKind::Source
        })
    } else if UI_EXTS.contains(&ext) {
        Some(if is_test {
            FileKind::Test
        } else {
            FileKind::Ui
        })
    } else {
        None
    }
}

/// Read a package manifest. An EJS template is not a workspace manifest until rendered;
/// other read or parse failures must not silently remove a package from discovery.
fn read_package(root: &Path, rel: &str) -> Result<Option<Package>> {
    let text = std::fs::read_to_string(root.join(rel)).with_context(|| format!("reading {rel}"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let json: serde_json::Value = match serde_json::from_str(text) {
        Ok(json) => json,
        Err(_) if text.contains("<%") && text.contains("%>") => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("parsing {rel}")),
    };
    let dir = rel
        .strip_suffix("package.json")
        .unwrap_or("")
        .trim_end_matches('/')
        .to_string();
    let keys = |field: &str| -> Vec<String> {
        json.get(field)
            .and_then(|v| v.as_object())
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    };
    let mut deps = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for field in ["dependencies", "peerDependencies", "optionalDependencies"] {
        for dep in keys(field) {
            if seen.insert(dep.clone()) {
                deps.push(dep);
            }
        }
    }
    let src = join(&dir, "src");
    Ok(Some(Package {
        name: json
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map_or_else(
                || {
                    if dir.is_empty() {
                        "root".into()
                    } else {
                        dir.clone()
                    }
                },
                str::to_owned,
            ),
        src_root: if root.join(&src).is_dir() {
            src
        } else {
            dir.clone()
        },
        dir,
        deps,
        dev_deps: keys("devDependencies"),
        namespaces: Vec::new(),
    }))
}

/// The files a `#name` import may point at, from `imports` of the nearest package.json at or above
/// `dir`: root-relative, in the order the manifest lists them.
pub(crate) fn subpath_imports(root: &Path, dir: &str, spec: &str) -> Vec<String> {
    let mut current = dir;
    let (folder, text) = loop {
        let manifest = root.join(current).join("package.json");
        if let Ok(text) = std::fs::read_to_string(manifest) {
            break (current, text);
        }
        if current.is_empty() {
            return Vec::new();
        }
        current = current.rsplit_once('/').map_or("", |(up, _)| up);
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    // Node takes an exact name first, then the longest prefix before a `*`.
    let matched = json["imports"].as_object().and_then(|imports| {
        imports
            .iter()
            .filter_map(|(name, target)| {
                let Some((prefix, suffix)) = name.split_once('*') else {
                    return (name == spec).then_some((usize::MAX, "", target));
                };
                let star = spec.strip_prefix(prefix)?.strip_suffix(suffix)?;
                (!star.is_empty()).then_some((prefix.len(), star, target))
            })
            .max_by_key(|(weight, ..)| *weight)
    });
    let mut out = Vec::new();
    if let Some((_, star, target)) = matched {
        targets(target, &mut |path| {
            if let Some(path) = path.strip_prefix("./") {
                out.push(join(folder, &path.replace('*', star)));
            }
        });
    }
    out
}

/// Every path of an `imports` target: a string, a fallback list or an object of conditions.
fn targets(target: &serde_json::Value, found: &mut impl FnMut(&str)) {
    match target {
        serde_json::Value::String(path) => found(path),
        serde_json::Value::Array(list) => list.iter().for_each(|t| targets(t, found)),
        serde_json::Value::Object(map) => {
            let node = |key: &str| {
                matches!(
                    key,
                    "node" | "import" | "module-sync" | "require" | "default"
                )
            };
            for first in [true, false] {
                map.iter()
                    .filter(|(key, _)| node(key) == first)
                    .for_each(|(_, t)| targets(t, found));
            }
        }
        _ => {}
    }
}

/// The package whose folder is the longest prefix of `path`.
fn owning_package(packages: &[Package], path: &str) -> usize {
    packages
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.dir.is_empty()
                || path
                    .strip_prefix(p.dir.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        })
        .max_by_key(|(_, p)| p.dir.len())
        .map_or(0, |(i, _)| i)
}

pub fn join(dir: &str, rest: &str) -> String {
    if dir.is_empty() {
        rest.to_string()
    } else {
        format!("{dir}/{rest}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owning_package_is_the_longest_folder_prefix() {
        let package = |dir: &str| Package {
            name: dir.to_string(),
            dir: dir.to_string(),
            src_root: dir.to_string(),
            deps: Vec::new(),
            dev_deps: Vec::new(),
            namespaces: Vec::new(),
        };
        let packages = [
            package(""),
            package("packages/a"),
            package("packages/ab"),
            package("packages/a/nested"),
        ];
        let owner = |path: &str| packages[owning_package(&packages, path)].dir.as_str();
        assert_eq!(owner("packages/a/src/x.ts"), "packages/a");
        assert_eq!(owner("packages/ab/src/x.ts"), "packages/ab");
        assert_eq!(owner("packages/abc/src/x.ts"), "");
        assert_eq!(owner("packages/a/nested/x.ts"), "packages/a/nested");
        assert_eq!(owner("packages/a"), "");
        assert_eq!(owner("x.ts"), "");
        assert_eq!(owning_package(&packages[1..], "elsewhere/x.ts"), 0);
    }

    #[test]
    fn classifies_files() {
        assert_eq!(classify("src/a.ts"), Some(FileKind::Source));
        assert_eq!(classify("src/a.test.ts"), Some(FileKind::Test));
        assert_eq!(classify("test/_utils.ts"), Some(FileKind::Test));
        for test in [
            "src/__mocks__/api.ts",
            "src/login.cy.ts",
            "playwright/login.e2e.ts",
            "src/app.e2e-spec.ts",
        ] {
            assert_eq!(classify(test), Some(FileKind::Test), "{test}");
        }
        assert_eq!(
            classify("packages/cypress/src/index.ts"),
            Some(FileKind::Source)
        );
        assert_eq!(classify("src/cy.ts"), Some(FileKind::Source));
        assert_eq!(classify("src/App.vue"), Some(FileKind::Ui));
        assert_eq!(classify("src/types.d.ts"), None);
        assert_eq!(classify("vite.config.ts"), None);
        assert_eq!(classify("README.md"), None);
    }

    #[test]
    fn subpath_imports_name_files_of_the_package() {
        let root = tree(
            "subpath",
            &[(
                "web/package.json",
                r##"{"name":"web","imports":{"#lib/*":"./src/lib/*.js","#lib/db/*":{"types":"./src/db/*.ts","default":"./dist/db/*.js"},"#env":["./src/env.ts"],"#dep":"zod","#db":{"test":"./src/mock.ts","default":"./src/db.ts"}}}"##,
            )],
        );
        let found = |spec| subpath_imports(&root, "web/src/pages", spec);
        assert_eq!(found("#lib/date"), ["web/src/lib/date.js"]);
        let mut db = found("#lib/db/user");
        db.sort();
        assert_eq!(db, ["web/dist/db/user.js", "web/src/db/user.ts"]);
        assert_eq!(found("#env"), ["web/src/env.ts"]);
        assert_eq!(found("#db"), ["web/src/db.ts", "web/src/mock.ts"]);
        assert!(found("#dep").is_empty() && found("#gone").is_empty());
        assert!(subpath_imports(&root, "other", "#env").is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_package_json_with_utf8_bom() {
        let root = std::env::temp_dir().join(format!("ra-ts-bom-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join("package.json"),
            "\u{feff}{\"name\":\"demo\",\"version\":\"1.0.0\"}\n",
        )
        .unwrap();
        std::fs::write(
            root.join("src/index.ts"),
            "export const f = (a: number) => a + 1;\n",
        )
        .unwrap();

        let pkg = read_package(&root, "package.json").unwrap().unwrap();
        assert_eq!(pkg.name, "demo");
        let ws = discover(&root).unwrap();
        assert_eq!(ws.packages.len(), 1);
        assert_eq!(ws.packages[0].name, "demo");

        let _ = std::fs::remove_dir_all(&root);
    }

    fn tree(tag: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let root =
            std::env::temp_dir().join(format!("ra-ts-discover-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (path, text) in files {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        root
    }

    fn paths(ws: &Workspace) -> Vec<&str> {
        ws.files.iter().map(|f| f.path.as_str()).collect()
    }

    #[test]
    fn a_template_package_json_does_not_stop_the_walk() {
        let root = tree(
            "template",
            &[
                ("package.json", r#"{ "name": "a" }"#),
                ("src/index.ts", "export const f = (a: number) => a + 1\n"),
                (
                    "templates/app/package.json",
                    "{\n  \"name\": \"<%= name %>\",\n  \"private\": <%= isPrivate %>\n}\n",
                ),
            ],
        );
        let ws = discover(&root).unwrap();
        assert_eq!(paths(&ws), ["src/index.ts"]);
        assert_eq!(ws.packages.len(), 1);
        assert_eq!(ws.packages[0].name, "a");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn malformed_nested_package_manifest_is_reported() {
        let root = tree(
            "malformed-nested-manifest",
            &[
                ("package.json", r#"{ "name": "root" }"#),
                ("packages/broken/package.json", r#"{ "name": "broken", "#),
                (
                    "packages/broken/src/index.ts",
                    "export const broken = true;\n",
                ),
            ],
        );

        let error = discover(&root).unwrap_err().to_string();
        assert!(error.contains("parsing packages/broken/package.json"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_folder_does_not_stop_the_walk() {
        use std::os::unix::fs::PermissionsExt;
        let root = tree(
            "unreadable",
            &[
                ("package.json", r#"{ "name": "b" }"#),
                ("src/index.ts", "export const f = (a: number) => a + 1\n"),
                ("secret/x.ts", "export const g = 1\n"),
            ],
        );
        let secret = root.join("secret");
        std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).unwrap();
        let readable = std::fs::read_dir(&secret).is_ok();
        let ws = discover(&root);
        std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        if readable {
            return;
        }
        assert_eq!(paths(&ws.unwrap()), ["src/index.ts"]);
    }

    #[test]
    fn build_output_names_are_skipped_only_beside_a_package_json() {
        let root = tree(
            "nested-build",
            &[
                ("package.json", r#"{ "name": "cli" }"#),
                ("src/commands/build/index.ts", "export const b = 1\n"),
                ("src/commands/serve/index.ts", "export const s = 1\n"),
                ("src/out/index.ts", "export const o = 1\n"),
                ("build/index.js", "exports.b = 1\n"),
                ("dist/index.js", "exports.d = 1\n"),
                ("packages/x/package.json", r#"{ "name": "x" }"#),
                ("packages/x/dist/index.js", "exports.d = 1\n"),
                ("packages/x/lib/index.ts", "export const x = 1\n"),
                ("src/node_modules/y/index.js", "exports.y = 1\n"),
            ],
        );
        let ws = discover(&root).unwrap();
        assert_eq!(
            paths(&ws),
            [
                "packages/x/lib/index.ts",
                "src/commands/build/index.ts",
                "src/commands/serve/index.ts",
                "src/out/index.ts",
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn empty_package_name_falls_back_and_deps_are_deduplicated() {
        let root = tree(
            "empty-name-dedup",
            &[
                (
                    "package.json",
                    r#"{ "name": "  ", "dependencies": { "zod": "^3", "chalk": "^5" }, "peerDependencies": { "zod": "^3" }, "optionalDependencies": { "chalk": "^5" } }"#,
                ),
                ("src/index.ts", "export const x = 1\n"),
            ],
        );
        let ws = discover(&root).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(ws.packages[0].name, "root");
        assert_eq!(ws.packages[0].deps.len(), 2);
    }
}
