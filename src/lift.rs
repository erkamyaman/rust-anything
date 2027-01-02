//! `app lift`: once the front door answers every recorded case in Rust, remove the fallback, the
//! kill switches and the units' bindings, and prove the pure binary on the recorded cases.
//!
//! The lift is made on a copy of `rust/` and only copied back when every check passes, so a lift
//! that fails leaves the repository as it was.

use crate::walk::{Canonical, Entries};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde::{Deserialize, Serialize};
use toml_edit::{DocumentMut, Item as TomlItem, value};

use crate::app::{self, ReplayOptions, ReplayOutcome};
use crate::front_door::{self, APP_DIR, AppKind, MAIN_RS, STATE_FILE, State};
use crate::front_door_http as http_door;
use crate::gate::{self, Check};

const BINDING_DEPS: [&str; 9] = [
    "napi",
    "napi-derive",
    "napi-build",
    "wasm-bindgen",
    "pyo3",
    "pyo3-build-config",
    "magnus",
    "rb-sys",
    "jni",
];
const GENERATED_FILES: [&str; 3] = ["build.rs", "index.cjs", "index.d.ts"];
const GENERATED_DIRS: [&str; 11] = [
    "python", "go", "ruby", "java", "php", "cs", "ps", "swift", "include", "shadow", "pkg",
];
const GENERATED_MODULES: [&str; 6] = ["js", "wire", "pyconv", "rbconv", "utf16", "pynum"];
const ASSET_DIRS: [&str; 9] = [
    "assets",
    "templates",
    "static",
    "data",
    "locales",
    "i18n",
    "public",
    "resources",
    "share",
];
const TARGET_TRIPLE: &str = r"\b(?:x86_64|aarch64|i686|i586|armv7|arm|thumbv7em|wasm32|wasm64|riscv64gc|powerpc64le|s390x|loongarch64)-[a-z0-9_]+(?:-[a-z0-9_]+){1,2}\b";

const LIFTED_MAIN: &str = "mod cli;
mod units;

use std::process::ExitCode;

fn main() -> ExitCode {
    let matches = cli::command().get_matches();
    let (command, sub) = matches.subcommand().unwrap_or((cli::ROOT, &matches));
    units::dispatch(command, sub).unwrap_or_else(|| {
        eprintln!(\"{}: no handler for `{command}`\", cli::ROOT);
        ExitCode::from(2)
    })
}
";

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Pass,
    Warn,
    Fail,
    Skip,
}

/// One line of the lift checklist.
#[derive(Debug, Serialize)]
pub struct Item {
    pub name: String,
    pub mark: Mark,
    pub detail: String,
}

impl Item {
    fn new(name: impl Into<String>, mark: Mark, detail: impl Into<String>) -> Self {
        Item {
            name: name.into(),
            mark,
            detail: detail.into(),
        }
    }

    fn from_check(prefix: &str, check: Check) -> Self {
        Item::new(
            format!("{prefix}: {}", check.name),
            if check.passed { Mark::Pass } else { Mark::Fail },
            check.detail,
        )
    }
}

pub struct LiftOptions<'a> {
    pub repo: &'a Path,
    /// Command that starts the built binary during the lift's replays, with the binary's path
    /// appended as its next argument (e.g. `./with-home.sh`).
    pub wrapper: Option<&'a str>,
}

#[derive(Debug, Serialize)]
pub struct LiftOutcome {
    pub lifted: bool,
    /// Why the lift did not happen.
    pub blockers: Vec<String>,
    pub checklist: Vec<Item>,
    pub units: Vec<String>,
    /// Files the lift removed, relative to the repository.
    pub removed: Vec<String>,
    pub binary: Option<PathBuf>,
    /// The recorded cases against the lifted binary.
    pub replay: Option<ReplayOutcome>,
    /// The copy the lift was checked in, kept when a check failed.
    pub stage: Option<PathBuf>,
    /// Wrapper command passed to `--wrapper`, when the lifted binary did not run bare.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrapper: Option<String>,
}

impl LiftOutcome {
    fn refused(
        blockers: Vec<String>,
        checklist: Vec<Item>,
        stage: Option<PathBuf>,
        wrapper: Option<String>,
    ) -> Self {
        LiftOutcome {
            lifted: false,
            blockers,
            checklist,
            units: Vec::new(),
            removed: Vec::new(),
            binary: None,
            replay: None,
            stage,
            wrapper,
        }
    }
}

/// Parses `--wrapper` into its trimmed display form and shell-split words.
fn parse_wrapper(raw: Option<&str>) -> Result<Option<(String, Vec<String>)>> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    ensure!(!trimmed.is_empty(), "`--wrapper` cannot be empty");
    let words =
        app::shell_split(trimmed).with_context(|| format!("parsing `--wrapper` `{trimmed}`"))?;
    ensure!(!words.is_empty(), "`--wrapper` cannot be empty");
    Ok(Some((trimmed.to_string(), words)))
}

/// Builds the `--build` command string for `app::replay`: either the bare quoted binary, or the
/// wrapper words followed by the quoted binary path.
fn replay_build(wrapper: Option<&[String]>, exe: &Path) -> String {
    let quoted = app::shell_quote(&exe.to_string_lossy());
    match wrapper {
        Some(words) => words
            .iter()
            .map(|w| app::shell_quote(w))
            .chain(std::iter::once(quoted))
            .collect::<Vec<_>>()
            .join(" "),
        None => quoted,
    }
}

/// What the obligation ledger adds to what blocks `app lift`: what nobody waived or attested (one
/// sentence per group), or, when the decisions, the bindings or the cases cannot be read, one
/// blocker that says so. A read error never turns into "nothing blocks". `shown` is the repository
/// as the person named it, so the commands can be copied.
pub(crate) fn obligation_blockers(repo: &Path, shown: &str) -> Vec<String> {
    match crate::obligations::standing::standing(repo) {
        Ok(standing) => crate::obligations::standing::lift_blockers(&standing, shown),
        Err(e) => vec![format!("{OBLIGATIONS_UNCHECKED}{e:#}")],
    }
}

/// The start of the line that says the obligations could not be read.
pub const OBLIGATIONS_UNCHECKED: &str = "the obligations could not be checked: ";

/// Whether this blocker line comes from the obligation registry (a sentence of `lift_blockers`
/// or the read that failed). The MCP server uses it to point to `obligations --check`; the two
/// texts are the ones this module writes, not copies.
pub fn is_obligation_blocker(line: &str) -> bool {
    line.starts_with(OBLIGATIONS_UNCHECKED)
        || line.contains(crate::obligations::standing::LISTS_THEM_ALL)
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    copy_tree_inner(from, to, true)
}

/// Copies the tree `lift` works on into its stage, and — through `sync` — the stage back over the
/// tree. Symbolic links are refused: `entry.file_type()` does not follow them, so a link is
/// neither copied nor recursed into, the stage then has no file where the repository has one, and
/// whichever code reads the stage takes the branch for a file that is not there. A generated file
/// written into the stage at that path is worse: the copy back follows a link at the destination,
/// so `std::fs::copy` writes over the file the link points at, outside the tree being lifted.
fn copy_tree_inner(from: &Path, to: &Path, is_root: bool) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)?.flatten() {
        let name = entry.file_name();
        if is_root && (name == "target" || name == ".git") {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree_inner(&entry.path(), &to.join(&name), false)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), to.join(&name))?;
        } else if kind.is_symlink() {
            let target = std::fs::read_link(entry.path())
                .map(|target| target.display().to_string())
                .unwrap_or_else(|_| "a target this could not read".to_string());
            bail!(
                "{} is a symlink to {target}: `lift` copies what it lifts into a stage and copies \
                 it back, and a link is not copied, so the stage would have no file here and the \
                 copy back would write over {target} instead; replace it with a regular file, then \
                 run `rust-anything app lift` again",
                entry.path().display()
            );
        }
    }
    Ok(())
}

fn files_under(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if dir == root && (entry.file_name() == "target" || entry.file_name() == ".git") {
                continue;
            }
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(path),
                Ok(t) if t.is_file() => out.push(path),
                _ => {}
            }
        }
    }
    out.sort();
    out
}

fn remove_empty_dirs(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) && entry.file_name() != "target" {
            remove_empty_dirs(&entry.path());
            let _ = std::fs::remove_dir(entry.path());
        }
    }
}

/// Makes `to` hold what `from` holds (its `target/` aside); returns the files removed from `to`.
fn sync(from: &Path, to: &Path) -> Result<()> {
    std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))?;
    for path in files_under(to) {
        let rel = path.strip_prefix(to).unwrap_or(&path);
        if !from.join(rel).exists() {
            std::fs::remove_file(&path)?;
        }
    }
    copy_tree(from, to)?;
    remove_empty_dirs(to);
    Ok(())
}

/// Modules `port.rs` reaches through `crate::` and `super::`, transitively.
fn port_modules(src: &Path) -> BTreeSet<String> {
    let single = Regex::new(r"(?:crate|super)::([A-Za-z_][A-Za-z0-9_]*)").expect("valid regex");
    let group = Regex::new(r"(?:crate|super)::\{([^}]*)\}").expect("valid regex");
    let module_file = |name: &str| -> Option<PathBuf> {
        [
            src.join(format!("{name}.rs")),
            src.join(name).join("mod.rs"),
        ]
        .into_iter()
        .find(|p| p.is_file())
    };
    let mut keep = BTreeSet::new();
    let mut queue = vec![src.join("port.rs")];
    while let Some(file) = queue.pop() {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut names: Vec<String> = single
            .captures_iter(&text)
            .map(|c| c[1].to_string())
            .collect();
        for c in group.captures_iter(&text) {
            names.extend(
                c[1].split(',')
                    .filter_map(|n| n.split("::").next())
                    .map(|n| n.trim().to_string()),
            );
        }
        for name in names {
            if name == "port" || keep.contains(&name) {
                continue;
            }
            if let Some(path) = module_file(&name) {
                keep.insert(name);
                queue.push(path);
            }
        }
    }
    keep
}

/// Turns a unit crate into a plain library: no `cdylib`, no binding dependencies, `lib.rs` that
/// only exposes `port` (and the modules it uses), and, for a crate `bridge` made, no generated
/// wrappers. Returns the paths it removed.
/// The crates under `rust_dir` that `roots` depend on by path, transitively, roots excluded.
fn path_dependencies(roots: &[PathBuf], rust_dir: &Path) -> Vec<PathBuf> {
    let mut seen: BTreeSet<PathBuf> = roots.iter().cloned().collect();
    let mut found = Vec::new();
    let mut queue: Vec<PathBuf> = roots.to_vec();
    while let Some(dir) = queue.pop() {
        let Ok(text) = std::fs::read_to_string(dir.join("Cargo.toml")) else {
            continue;
        };
        let Ok(doc) = crate::lang::without_bom(&text).parse::<DocumentMut>() else {
            continue;
        };
        for table in ["dependencies", "dev-dependencies", "build-dependencies"] {
            let Some(deps) = doc.get(table).and_then(TomlItem::as_table_like) else {
                continue;
            };
            for (_, dep) in deps.iter() {
                let Some(path) = dep.get("path").and_then(TomlItem::as_str) else {
                    continue;
                };
                let Ok(target) = dir.join(path).canonical() else {
                    continue;
                };
                if target.starts_with(rust_dir) && seen.insert(target.clone()) {
                    found.push(target.clone());
                    queue.push(target);
                }
            }
        }
    }
    found.sort();
    found
}

fn manifest(dir: &Path) -> Option<DocumentMut> {
    let text = std::fs::read_to_string(dir.join("Cargo.toml")).ok()?;
    crate::lang::without_bom(&text).parse().ok()
}

/// Whether anything in a manifest is `workspace = true`.
fn inherits(item: &TomlItem) -> bool {
    item.as_table_like().is_some_and(|table| {
        table
            .iter()
            .any(|(key, item)| key == "workspace" && item.as_bool() == Some(true) || inherits(item))
    })
}

/// Crates under `rust/` may inherit `version.workspace`, workspace dependencies such as
/// `serde_json.workspace = true`, and `[lints] workspace = true` from the workspace root at
/// `rust/Cargo.toml`. The stage is built outside the repository, so for them that root is copied
/// beside the staged `crates`, with its members narrowed to those without a workspace of their
/// own. Returns whether it was: crates that inherit nothing build without one.
fn stage_workspace_root(
    rust_dir: &Path,
    stage_rust: &Path,
    crates: &BTreeSet<PathBuf>,
) -> Result<bool> {
    let mut own_roots: Vec<&Path> = Vec::new();
    let mut members = toml_edit::Array::new();
    let mut needed = false;
    for dir in crates {
        let Some(doc) = manifest(dir) else {
            continue;
        };
        if doc.contains_key("workspace") {
            own_roots.push(dir);
        } else if !own_roots.iter().any(|root| dir.starts_with(root)) {
            needed |= inherits(doc.as_item());
            let member = dir.strip_prefix(rust_dir).unwrap_or(dir);
            members.push(member.to_string_lossy().replace('\\', "/"));
        }
    }
    let Some(mut root) = manifest(rust_dir).filter(|_| needed) else {
        return Ok(false);
    };
    let Some(workspace) = root
        .get_mut("workspace")
        .and_then(TomlItem::as_table_like_mut)
    else {
        return Ok(false);
    };
    workspace.insert("members", value(members));
    workspace.remove("default-members");
    root.retain(|key, _| ["workspace", "profile", "patch", "replace"].contains(&key));
    let staged = stage_rust.join("Cargo.toml");
    std::fs::write(&staged, root.to_string())
        .with_context(|| format!("writing {}", staged.display()))?;
    // Keep the versions the repository locked: without the lock a fresh stage resolves newer
    // dependencies (and their new deprecation warnings, which the `-D warnings` gate fails on).
    let lock = rust_dir.join("Cargo.lock");
    if lock.is_file() {
        std::fs::copy(&lock, stage_rust.join("Cargo.lock"))
            .with_context(|| format!("copying {}", lock.display()))?;
    }
    Ok(true)
}

/// The stage is built outside the repository, so the data files around `rust/` that its `crates`
/// read while they build are copied to the same place in it: what `include_str!` and
/// `include_bytes!` name, and what a build script names at the top of the repository (`skill`,
/// `package.json`). As in `gate`, a file without an extension or in a language the original may be
/// written in is not data, so the stage never holds the original. Returns the copies.
fn stage_repo_inputs(
    repo: &Path,
    rust_dir: &Path,
    stage: &Path,
    crates: &BTreeSet<PathBuf>,
) -> Result<Vec<PathBuf>> {
    let include = Regex::new(r#"include_(?:str|bytes)!\s*\(\s*"([^"]+)""#).expect("valid regex");
    let literal = Regex::new(r#""([^"\n]+)""#).expect("valid regex");
    let mut named: BTreeSet<PathBuf> = BTreeSet::new();
    for dir in crates {
        let build = dir.join("build.rs");
        let mut sources = files_under(&dir.join("src"));
        sources.retain(|file| file.extension().is_some_and(|e| e == "rs"));
        sources.push(build.clone());
        for file in sources {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let folder = file.parent().unwrap_or(dir);
            named.extend(include.captures_iter(&text).map(|c| folder.join(&c[1])));
            if file == build {
                named.extend(
                    literal
                        .captures_iter(&text)
                        .filter(|c| !c[1].starts_with('.') && !c[1].contains(['/', '\\']))
                        .map(|c| repo.join(&c[1])),
                );
            }
        }
    }
    let is_data = |file: &Path| {
        file.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            !crate::lang::Lang::ALL
                .iter()
                .any(|lang| lang.extensions().contains(&e))
        })
    };
    let mut copies = Vec::new();
    for input in named {
        let Ok(input) = input.canonical() else {
            continue;
        };
        let name = input.file_name().unwrap_or_default().to_string_lossy();
        if !input.starts_with(repo)
            || input.starts_with(rust_dir)
            || rust_dir.starts_with(&input)
            || crate::walk::never_holds_source(&name)
        {
            continue;
        }
        for entry in crate::walk::builder(&input).entries().flatten() {
            let file = entry.path();
            if !entry.file_type().is_some_and(|t| t.is_file()) || !is_data(file) {
                continue;
            }
            let copy = stage.join(file.strip_prefix(repo).unwrap_or(file));
            std::fs::create_dir_all(copy.parent().unwrap_or(stage))?;
            std::fs::copy(file, &copy).with_context(|| format!("copying {}", file.display()))?;
            copies.push(copy);
        }
    }
    Ok(copies)
}

/// `lib.rs` of a stripped unit: `port` and the generated modules it uses, in the order rustfmt
/// keeps module declarations.
fn stripped_lib_rs(keep: &[String]) -> String {
    let mut modules: Vec<&str> = keep.iter().map(String::as_str).collect();
    modules.push("port");
    modules.sort_unstable();
    modules.dedup();
    modules.iter().map(|m| format!("pub mod {m};\n")).collect()
}

pub fn strip_unit(dir: &Path) -> Result<Vec<PathBuf>> {
    let cargo = dir.join("Cargo.toml");
    let mut doc: DocumentMut = std::fs::read_to_string(&cargo)
        .with_context(|| format!("reading {}", cargo.display()))?
        .parse()
        .with_context(|| format!("parsing {}", cargo.display()))?;
    if let Some(lib) = doc.get_mut("lib").and_then(TomlItem::as_table_mut) {
        lib.remove("crate-type");
        if lib.is_empty() {
            doc.remove("lib");
        }
    }
    for table in ["dependencies", "build-dependencies"] {
        if let Some(deps) = doc.get_mut(table).and_then(TomlItem::as_table_like_mut) {
            for dep in BINDING_DEPS {
                deps.remove(dep);
            }
        }
    }
    if doc
        .get("build-dependencies")
        .and_then(TomlItem::as_table_like)
        .is_some_and(|t| t.is_empty())
    {
        doc.remove("build-dependencies");
    }
    if let Some(package) = doc.get_mut("package").and_then(TomlItem::as_table_mut) {
        package.remove("build");
    }
    std::fs::write(&cargo, doc.to_string())?;

    let mut removed = Vec::new();
    if !dir.join(crate::bridge::MANIFEST).exists() {
        return Ok(removed);
    }
    let src = dir.join("src");
    let keep = port_modules(&src);
    let kept: Vec<String> = keep.iter().cloned().collect();
    std::fs::write(src.join("lib.rs"), stripped_lib_rs(&kept))?;
    for file in GENERATED_FILES {
        let path = dir.join(file);
        if path.is_file() {
            std::fs::remove_file(&path)?;
            removed.push(path);
        }
    }
    for sub in GENERATED_DIRS {
        let path = dir.join(sub);
        if path.is_dir() {
            removed.extend(files_under(&path));
            std::fs::remove_dir_all(&path)?;
        }
    }
    for module in GENERATED_MODULES {
        let path = src.join(format!("{module}.rs"));
        if !keep.contains(module) && path.is_file() {
            std::fs::remove_file(&path)?;
            removed.push(path);
        }
    }
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "node") && path.is_file() {
            std::fs::remove_file(&path)?;
            removed.push(path);
        }
    }
    Ok(removed)
}

fn lifted_units_rs(state: &State) -> String {
    let mut out = String::from(
        "//! Written by `rust-anything app lift`: every command is answered in Rust.\n\n\
         use std::process::ExitCode;\n\n\
         use clap::ArgMatches;\n\n",
    );
    for unit in &state.units {
        out += &format!("mod {};\n", front_door::ident(&unit.name));
    }
    out += "\npub fn dispatch(command: &str, matches: &ArgMatches) -> Option<ExitCode> {\n    match command {\n";
    for unit in &state.units {
        let pattern: Vec<String> = unit.commands.iter().map(|c| format!("{c:?}")).collect();
        out += &format!(
            "        {} => Some({}::run(command, matches)),\n",
            pattern.join(" | "),
            front_door::ident(&unit.name)
        );
    }
    out += "        _ => None,\n    }\n}\n";
    out
}

/// The cases `rust/app/tests/app_cases.rs` skips and `app replay` still checks: trycmd compares
/// line order exactly, written files by their exact paths, and a `[..]` only inside one line.
fn trycmd_skips<'a>(
    unordered: &[&'a String],
    renamed: &'a [String],
    across: &'a [String],
) -> Vec<&'a String> {
    let mut skipped: Vec<&String> = unordered.to_vec();
    for case in renamed.iter().chain(across) {
        if !skipped.contains(&case) {
            skipped.push(case);
        }
    }
    skipped
}

/// After `app record` re-records a lifted app, rewrite `rust/app/tests/app_cases.rs` so it skips
/// the cases trycmd cannot check in the new recording, as `app lift` chose them for the old one.
/// Returns how many cases it skips, or `None` when there is no lifted trycmd test to rewrite.
pub fn refresh_cases_test(repo: &Path) -> Result<Option<usize>> {
    if !repo.join(APP_DIR).join(CASES_TEST).is_file() {
        return Ok(None);
    }
    let Some(config) = app::Config::load(repo)? else {
        return Ok(None);
    };
    Ok(update_cases_test(repo, &config, None, &BTreeSet::new())?.map(|(count, _)| count))
}

const CASES_TEST: &str = "tests/app_cases.rs";
const MANUAL_SKIP: &str = "// Hand-added skip.";
const RECORDED_SKIPS: &str = "// Automatically skipped cases: ";

// A refresh can succeed before the new case metadata is saved. Keep skip ownership in
// the test itself so a retry can still remove a skip that the new recording no longer needs.
fn recorded_skips_header(test: &str) -> Option<(BTreeSet<String>, &str)> {
    let (names, body) = test.strip_prefix(RECORDED_SKIPS)?.split_once('\n')?;
    let names: Vec<String> = serde_json::from_str(names).ok()?;
    let count = names.len();
    let unique: BTreeSet<_> = names.into_iter().collect();
    (unique.len() == count).then_some((unique, body))
}

// Only skip templates that the recorder reformatted and that still have
// their recorded contents. Hand-edited cases stay in the lifted tests.
fn json_layout_skips(repo: &Path, config: &app::Config) -> Result<Vec<String>> {
    if !config
        .normalize
        .iter()
        .any(|n| matches!(n.as_str(), "key-order" | "json"))
    {
        return Ok(Vec::new());
    }
    let dir = app::cases_dir(repo);
    let Some(meta) = app::CaseMeta::load(&dir)? else {
        return Ok(Vec::new());
    };
    Ok(config
        .recorded
        .iter()
        .filter(|name| {
            meta.cases.get(*name).is_some_and(|entry| {
                entry.json_layout && entry.digest == app::case_digest(&dir, name)
            })
        })
        .cloned()
        .collect())
}

fn recording_skips(repo: &Path, config: &app::Config) -> Result<BTreeSet<String>> {
    let unordered: Vec<_> = config.unordered.keys().collect();
    let renamed = app::cases_with_normalized_file_names(repo, config)?;
    let mut across = app::cases_normalized_across_lines(repo, config);
    across.extend(json_layout_skips(repo, config)?);
    for name in app::cases_with_status_only_stderr(repo, config) {
        if !across.contains(&name) {
            across.push(name);
        }
    }
    Ok(trycmd_skips(&unordered, &renamed, &across)
        .into_iter()
        .cloned()
        .collect())
}

/// Before a record replaces the cases, remember which skips the old recording required.
/// Those may disappear even if the same case now has stable output.
pub(crate) fn previous_cases_test_skips(
    repo: &Path,
    config: Option<&app::Config>,
) -> BTreeSet<String> {
    let Ok(test) = std::fs::read_to_string(repo.join(APP_DIR).join(CASES_TEST)) else {
        return BTreeSet::new();
    };
    if let Some((skips, _)) = recorded_skips_header(&test) {
        return skips;
    }
    if let Some(config) = config {
        // An invalid old normalizer can be fixed by this recording. If its old skips cannot
        // be inferred, preserve any live skips in the test.
        let mut skips = recording_skips(repo, config).unwrap_or_default();
        let dir = app::cases_dir(repo);
        let meta = app::CaseMeta::load(&dir).ok().flatten();
        // A failed refresh can leave newer case files beside the previous config and metadata.
        // Only trust a file-derived skip if those files still match the completed recording.
        skips.retain(|name| {
            config.unordered.contains_key(name)
                || meta
                    .as_ref()
                    .and_then(|m| m.cases.get(name))
                    .is_some_and(|entry| entry.digest == app::case_digest(&dir, name))
        });
        return skips;
    }
    BTreeSet::new()
}

/// rustfmt can move arguments between lines and omit their trailing comma. Keep string
/// literals intact: whitespace in a filename or an ignore reason is part of the user's edit.
fn cases_test_tokens(code: &str) -> impl Iterator<Item = &str> {
    static TOKEN: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
        Regex::new(r#"//[^\r\n]*|"(?:\\.|[^"\\])*"|\w+|[^\s]"#).expect("valid Rust token pattern")
    });
    TOKEN
        .find_iter(code)
        .filter(|m| m.as_str() != "," || !code[m.end()..].trim_start().starts_with(')'))
        .map(|m| m.as_str())
}

pub(crate) fn refresh_record_test(
    repo: &Path,
    config: &app::Config,
    previous: Option<&app::Config>,
    previous_skips: &BTreeSet<String>,
) -> Result<Option<String>> {
    Ok(update_cases_test(repo, config, previous, previous_skips)?.map(|(_, note)| note))
}

fn update_cases_test(
    repo: &Path,
    config: &app::Config,
    previous: Option<&app::Config>,
    previous_skips: &BTreeSet<String>,
) -> Result<Option<(usize, String)>> {
    let app_dir = repo.join(APP_DIR);
    let test = app_dir.join(CASES_TEST);
    if !test.is_file() {
        return Ok(None);
    }
    let state = State::load(repo)?;
    if !state.lifted {
        return Ok(None);
    }
    let wrapper = state.wrapper.as_deref();
    let doc: DocumentMut = std::fs::read_to_string(app_dir.join("Cargo.toml"))?.parse()?;
    let binary = doc["package"]["name"]
        .as_str()
        .context("rust/app/Cargo.toml has no package name")?;
    let before = std::fs::read_to_string(&test)?;
    let header = recorded_skips_header(&before);
    let (previous_skips, body) = match &header {
        Some((skips, body)) => (skips, *body),
        None => (previous_skips, before.as_str()),
    };
    // `.skip("../app-cases/x.toml")`, or `.skip(cases.join("x.toml"))` in a test that runs the
    // cases from a copy holding the `--fresh` snapshot.
    let skip = Regex::new(&format!(r#"(?:(?P<manual>{})\s*)?\.\s*skip\s*\(\s*(?:"\.\./app-cases/(?P<name>[\w .-]+)\.toml"|cases\s*\.\s*join\s*\(\s*"(?P<joined>[\w .-]+)\.toml"\s*,?\s*\))\s*,?\s*\)"#, regex::escape(MANUAL_SKIP)))
        .expect("valid skip pattern");
    let mut marked = BTreeSet::new();
    let old: Vec<String> = skip
        .captures_iter(body)
        .map(|c| {
            let name = c
                .name("name")
                .or_else(|| c.name("joined"))
                .map_or_else(String::new, |m| m.as_str().to_owned());
            if c.name("manual").is_some() {
                marked.insert(name.clone());
            }
            name
        })
        .collect();
    let existing: BTreeSet<_> = old.iter().cloned().collect();
    let needed = recording_skips(repo, config)?;
    let cases = app::cases_dir(repo);
    let manual: BTreeSet<_> = existing
        .iter()
        .filter(|name| marked.contains(*name) || !previous_skips.contains(*name))
        .filter(|name| cases.join(format!("{name}.toml")).is_file())
        .cloned()
        .collect();
    let reset = config.effects.as_ref().and_then(|e| e.db_reset.as_deref());
    let old_refs: Vec<_> = old.iter().collect();
    let old_name = previous.map_or(config.name.as_str(), |p| &p.name);
    let old_reset = previous.and_then(|p| p.effects.as_ref()?.db_reset.as_deref());
    // Either shape counts as generated: one lifted before the `--fresh` copy existed has none.
    let matches_before = |reset| {
        [false, true].into_iter().any(|fresh| {
            let expected = cases_test_body_with_wrapper(
                old_name, binary, &old_refs, reset, wrapper, &marked, fresh,
            );
            // A `--fresh` test lifted by an earlier version carries that version's helper.
            let earlier: Vec<String> = if fresh {
                fresh_helpers_before()
                    .iter()
                    .map(|before| expected.replace(&fresh_helper(), before))
                    .collect()
            } else {
                Vec::new()
            };
            std::iter::once(expected)
                .chain(earlier)
                .any(|expected| cases_test_tokens(body).eq(cases_test_tokens(&expected)))
        })
    };
    let generated = old.len() == existing.len()
        && (matches_before(old_reset) || (previous.is_none() && matches_before(Some(""))));
    let added: Vec<_> = needed.difference(&existing).cloned().collect();
    let list = |names: Vec<String>| {
        if names.is_empty() {
            "none".into()
        } else {
            names
                .into_iter()
                .map(|name| format!("{name}.toml"))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let path = format!("{APP_DIR}/{CASES_TEST}");
    let ignored = reset.is_some() || wrapper.is_some();
    if !generated {
        let guidance = if reset.is_some() {
            "ignore this test and run `app replay` instead: trycmd cannot run --db-reset"
                .to_string()
        } else if let Some(wrapper) = wrapper {
            format!(
                "ignore this test and run `app replay` instead: trycmd cannot run wrapper `{wrapper}`"
            )
        } else {
            format!(
                "required trycmd skips: {}",
                list(needed.into_iter().collect())
            )
        };
        return Ok(Some((
            existing.len(),
            format!("{path} was edited and left unchanged; {guidance}"),
        )));
    }
    let skipped: Vec<_> = if ignored {
        manual.iter().collect()
    } else {
        needed.union(&manual).collect()
    };
    let fresh = !config.fresh.is_empty();
    let after = cases_test_rs_with_wrapper_and_manual(
        &config.name,
        binary,
        &skipped,
        reset,
        wrapper,
        &manual,
        fresh,
    );
    if !cases_test_tokens(&before).eq(cases_test_tokens(&after)) {
        crate::setup::write(&test, &after)?;
        front_door::rustfmt(&test);
    }
    let note = if reset.is_some() {
        format!("{path} is ignored: trycmd cannot run --db-reset; run `app replay` for these cases")
    } else if let Some(wrapper) = wrapper {
        format!(
            "{path} is ignored: trycmd cannot run wrapper `{wrapper}`; run `app replay` for these cases"
        )
    } else {
        format!(
            "{path}: added trycmd skips: {}; kept skips: {}",
            list(added),
            list(
                skipped
                    .iter()
                    .filter(|name| existing.contains(**name))
                    .map(|name| (**name).clone())
                    .collect()
            )
        )
    };
    Ok(Some((skipped.len(), note)))
}

/// `rust/app/tests/app_cases.rs`: the recorded cases through trycmd. A recording that resets
/// state before each case (`--db-reset`) or runs through a `--wrapper` command cannot be run that
/// way, since trycmd has no hook for either: the test stays, ignored, and says where the cases are
/// run.
#[cfg(test)]
fn cases_test_rs(
    case_bin: &str,
    binary: &str,
    unordered: &[&String],
    reset: Option<&str>,
    fresh: bool,
) -> String {
    cases_test_rs_with_wrapper_and_manual(
        case_bin,
        binary,
        unordered,
        reset,
        None,
        &BTreeSet::new(),
        fresh,
    )
}

fn cases_test_rs_with_wrapper(
    case_bin: &str,
    binary: &str,
    unordered: &[&String],
    reset: Option<&str>,
    wrapper: Option<&str>,
    fresh: bool,
) -> String {
    cases_test_rs_with_wrapper_and_manual(
        case_bin,
        binary,
        unordered,
        reset,
        wrapper,
        &BTreeSet::new(),
        fresh,
    )
}

#[cfg(test)]
fn cases_test_rs_with_manual(
    case_bin: &str,
    binary: &str,
    unordered: &[&String],
    reset: Option<&str>,
    manual: &BTreeSet<String>,
    fresh: bool,
) -> String {
    cases_test_rs_with_wrapper_and_manual(case_bin, binary, unordered, reset, None, manual, fresh)
}

fn cases_test_rs_with_wrapper_and_manual(
    case_bin: &str,
    binary: &str,
    unordered: &[&String],
    reset: Option<&str>,
    wrapper: Option<&str>,
    manual: &BTreeSet<String>,
    fresh: bool,
) -> String {
    let recorded: Vec<_> = unordered
        .iter()
        .filter(|case| !manual.contains(**case))
        .collect();
    let names = serde_json::to_string(&recorded).expect("case names serialize to JSON");
    let body =
        cases_test_body_with_wrapper(case_bin, binary, unordered, reset, wrapper, manual, fresh);
    format!("{RECORDED_SKIPS}{names}\n{body}")
}

/// Formats `<wrapper> <the binary>` as a single POSIX-quoted `--build` argument for terminal
/// hints, preserving any quoting inside `wrapper` when appending an argument stays intact.
fn wrapped_build_hint(wrapper: &str) -> String {
    let prefix = match app::shell_split(wrapper) {
        Ok(words) => {
            let safe = app::shell_split(&format!("{wrapper} _")).is_ok_and(|appended| {
                appended.len() == words.len() + 1
                    && appended[..words.len()] == words[..]
                    && appended[words.len()] == "_"
            });
            if safe {
                wrapper.to_string()
            } else {
                words
                    .iter()
                    .map(|w| app::shell_quote(w))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
        Err(_) => wrapper.to_string(),
    };
    app::shell_quote(&format!("{prefix} <the binary>"))
}

fn cases_test_ignore(reset: Option<&str>, wrapper: Option<&str>) -> Option<String> {
    match (reset.is_some(), wrapper) {
        (true, Some(w)) => {
            let build = wrapped_build_hint(w);
            Some(format!(
                "the recording runs a --db-reset command and the wrapper `{w}`, which trycmd cannot: run `rust-anything app replay <repo> --build {build}`"
            ))
        }
        (true, None) => Some(
            "the recording runs a --db-reset command before each case, which trycmd cannot: run `rust-anything app replay <repo> --build <the binary>`"
                .to_string(),
        ),
        (false, Some(w)) => {
            let build = wrapped_build_hint(w);
            Some(format!(
                "the recording runs through the wrapper `{w}`, which trycmd cannot: run `rust-anything app replay <repo> --build {build}`"
            ))
        }
        (false, None) => None,
    }
}

#[cfg(test)]
fn cases_test_body(
    case_bin: &str,
    binary: &str,
    unordered: &[&String],
    reset: Option<&str>,
    manual: &BTreeSet<String>,
    fresh: bool,
) -> String {
    cases_test_body_with_wrapper(case_bin, binary, unordered, reset, None, manual, fresh)
}

fn cases_test_body_with_wrapper(
    case_bin: &str,
    binary: &str,
    unordered: &[&String],
    reset: Option<&str>,
    wrapper: Option<&str>,
    manual: &BTreeSet<String>,
    fresh: bool,
) -> String {
    let ignore = match cases_test_ignore(reset, wrapper) {
        Some(reason) => format!("#[ignore = {reason:?}]\n"),
        None => String::new(),
    };
    if (reset.is_some() || wrapper.is_some()) && unordered.is_empty() {
        return format!("#[test]\n{ignore}fn recorded_cases() {{}}\n");
    }
    let skips: String = unordered
        .iter()
        .map(|case| {
            let marker = if manual.contains(*case) {
                format!("\n        {MANUAL_SKIP}")
            } else {
                String::new()
            };
            if fresh {
                format!(
                    "{marker}\n        .skip(cases.join({:?}))",
                    format!("{case}.toml")
                )
            } else {
                format!(
                    "{marker}\n        .skip({:?})",
                    format!("../app-cases/{case}.toml")
                )
            }
        })
        .collect();
    let bin_env = format!("CARGO_BIN_EXE_{binary}");
    let (prepare, glob, helper) = if fresh {
        (
            "    let cases = fresh_cases();\n",
            "cases.join(\"*.toml\")",
            fresh_helper(),
        )
    } else {
        ("", "\"../app-cases/*.toml\"", String::new())
    };
    format!(
        "#[test]\n{ignore}\
         fn recorded_cases() {{\n\
             {prepare}    \
             trycmd::TestCases::new()\n        \
                 .register_bin(\n            \
                     {case_bin:?},\n            \
                     std::path::Path::new(env!({bin_env:?})),\n        \
                 )\n        \
                 .case({glob}){skips};\n\
         }}\n{helper}"
    )
}

/// A recording made with `--fresh` starts every case from a snapshot, which trycmd does not: the
/// lifted test runs the cases from a copy that gives each case the snapshot (issue #2123).
const FRESH_CASES_FN: &str = "/// `app record --fresh` starts every case from the snapshot in `app-cases/files`, as `app\n\
/// replay` does: trycmd runs a copy of the cases in which each case's files hold it. The copy is\n\
/// this run's own, so two runs at once do not delete each other's files, and it is removed when\n\
/// the test ends, whether its cases pass or fail.\n\
fn fresh_cases() -> StagedCases {\n    \
    // The guard comes first, so a copy that fails halfway is removed too.\n    \
    let cases = StagedCases(\n        \
        std::path::Path::new(env!(\"CARGO_TARGET_TMPDIR\"))\n            \
            .join(format!(\"app-cases-{}\", std::process::id())),\n    \
    );\n    \
    stage_fresh_cases(std::path::Path::new(\"../app-cases\"), &cases)\n        \
        .expect(\"copying ../app-cases with its --fresh snapshot\");\n    \
    cases\n\
}\n\
\n\
struct StagedCases(std::path::PathBuf);\n\
\n\
impl std::ops::Deref for StagedCases {\n    \
    type Target = std::path::Path;\n\
\n    \
    fn deref(&self) -> &std::path::Path {\n        \
        &self.0\n    \
    }\n\
}\n\
\n\
impl Drop for StagedCases {\n    \
    fn drop(&mut self) {\n        \
        let _ = std::fs::remove_dir_all(&self.0);\n    \
    }\n\
}\n";

/// What [`FRESH_CASES_FN`] calls, written into the lifted test and tested here.
const FRESH_CASES: &str = include_str!("lift_fresh_cases.rs.in");

/// What a lifted `--fresh` test carries after its `recorded_cases`.
fn fresh_helper() -> String {
    format!("\n{FRESH_CASES_FN}\n{FRESH_CASES}")
}

/// [`fresh_helper`] as it was first written, before each run staged its own copy: a test lifted
/// with it still reads as generated, so a refresh moves it to the current helper.
const FRESH_HELPER_BEFORE: &str = concat!("\n", include_str!("lift_fresh_cases_v1.rs.in"));

const FRESH_CASES_V2: &str = include_str!("lift_fresh_cases_v2.rs.in");

fn fresh_helpers_before() -> [String; 2] {
    [
        FRESH_HELPER_BEFORE.to_string(),
        format!("\n{FRESH_CASES_FN}\n{FRESH_CASES_V2}"),
    ]
}

fn same_code(a: &str, b: &str) -> bool {
    let squash = |s: &str| s.split_whitespace().collect::<String>();
    squash(a) == squash(b)
}

const MODE_GUARD: &str = "    if std::env::var_os(\"RUST_ANYTHING_MODE\").is_none_or(|mode| mode != \"old\")\n        && let Ok(matches) = cli::command().try_get_matches_from(&argv)\n    {\n";
const BEFORE_MODE_GUARD: &str =
    "    if let Ok(matches) = cli::command().try_get_matches_from(&argv) {\n";

fn generated_mains(state: &State) -> Vec<String> {
    match state.kind {
        AppKind::Cli => vec![
            MAIN_RS.to_string(),
            MAIN_RS.replace(MODE_GUARD, BEFORE_MODE_GUARD),
        ],
        AppKind::Http => http_door::main_rs_versions(),
        AppKind::Library => Vec::new(),
    }
}

fn is_generated_main(code: &str, state: &State) -> bool {
    generated_mains(state).iter().any(|m| same_code(code, m))
}

fn ship_settings(doc: &mut DocumentMut) {
    if doc["package"].get("rust-version").is_none() {
        doc["package"]["rust-version"] = value(crate::MIN_RUST);
    }
    let release = doc["profile"]["release"].or_insert(toml_edit::table());
    if let Some(release) = release.as_table_like_mut() {
        if release.get("lto").is_none() {
            release.insert("lto", value(true));
        }
        if release.get("codegen-units").is_none() {
            release.insert("codegen-units", value(1));
        }
    }
    if let Some(profile) = doc["profile"].as_table_mut() {
        profile.set_implicit(true);
    }
}

fn lift_library(stage_app: &Path, state: &mut State) -> Result<()> {
    state.lifted = true;
    state.wrapper = None;
    let _ = std::fs::remove_file(stage_app.join(crate::library::CARGO_CONFIG));
    let lib = stage_app.join("src/lib.rs");
    std::fs::write(&lib, crate::library::lib_rs(state, true))?;
    front_door::rustfmt(&lib);
    std::fs::write(
        stage_app.join(STATE_FILE),
        serde_json::to_string_pretty(state)? + "\n",
    )?;
    let cargo = stage_app.join("Cargo.toml");
    let mut doc: DocumentMut = std::fs::read_to_string(&cargo)?.parse()?;
    doc["package"]["description"] = value(format!(
        "`{}` in Rust, lifted by rust-anything from its units' ports",
        state.name
    ));
    ship_settings(&mut doc);
    std::fs::write(&cargo, doc.to_string())?;
    Ok(())
}

fn lift_app(
    stage_app: &Path,
    state: &mut State,
    case_bin: &str,
    unordered: &[&String],
    reset: Option<&str>,
    wrapper: Option<&str>,
    fresh: bool,
) -> Result<()> {
    if state.kind == AppKind::Library {
        return lift_library(stage_app, state);
    }
    // Read before anything is written, because this is what the `mod` lines are kept from: a stage
    // copied from an app that has no `src/units/mod.rs` yet has none, but one that is there and
    // cannot be read or decoded is not empty, and `keep_helper_modules` would keep nothing from it
    // while the write below replaced it, in the stage and then in `rust/app` when the journal
    // copies the stage back.
    let units = stage_app.join("src/units/mod.rs");
    let existing_units = match std::fs::read_to_string(&units) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(e).with_context(|| {
                format!(
                    "reading {}: `lift` keeps the `mod` lines it declares, so nothing was written; \
                     make it a readable UTF-8 file, then run `rust-anything app lift` again",
                    units.display()
                )
            });
        }
    };
    let http = state.kind == AppKind::Http;
    let main = stage_app.join("src/main.rs");
    if is_generated_main(&std::fs::read_to_string(&main)?, state) {
        let lifted = if http {
            http_door::lifted_main_rs()
        } else {
            LIFTED_MAIN.to_string()
        };
        std::fs::write(&main, lifted)?;
    }
    let _ = std::fs::remove_file(stage_app.join("src/original.rs"));
    let cli = stage_app.join("src/cli.rs");
    if let Ok(text) = std::fs::read_to_string(&cli) {
        std::fs::write(
            &cli,
            text.replace(
                "/// Routes argv to a command. Anything this parser rejects runs the original, so it never\n/// has to match every way the original accepts its arguments.\n",
                "/// Parses argv into a command and its arguments.\n",
            ),
        )?;
    }
    state.lifted = true;
    state.wrapper = wrapper.map(str::to_string);
    let routing = if http {
        http_door::units_rs(state, true)
    } else {
        lifted_units_rs(state)
    };
    let names: Vec<String> = state
        .units
        .iter()
        .map(|unit| front_door::ident(&unit.name))
        .collect();
    let unit_names: Vec<&str> = names.iter().map(String::as_str).collect();
    let routing = front_door::keep_helper_modules(&existing_units, &routing, &unit_names);
    std::fs::write(&units, routing)?;
    front_door::rustfmt(&units);
    std::fs::write(
        stage_app.join(STATE_FILE),
        serde_json::to_string_pretty(state)? + "\n",
    )?;

    let cargo = stage_app.join("Cargo.toml");
    let mut doc: DocumentMut = std::fs::read_to_string(&cargo)?.parse()?;
    let binary = doc["package"]["name"]
        .as_str()
        .context("rust/app/Cargo.toml has no package name")?
        .to_string();
    if let Some(description) = doc["package"].get("description").and_then(|d| d.as_str())
        && description.starts_with("Front door for")
    {
        doc["package"]["description"] = value(format!(
            "`{}` in Rust, lifted by rust-anything from its front door",
            state.name
        ));
    }
    ship_settings(&mut doc);
    if http {
        if let Some(deps) = doc
            .get_mut("dependencies")
            .and_then(TomlItem::as_table_like_mut)
        {
            deps.remove("reqwest");
        }
        std::fs::write(&cargo, doc.to_string())?;
        front_door::rustfmt(&main);
        return Ok(());
    }
    doc["dev-dependencies"]["trycmd"] = value("1");
    std::fs::write(&cargo, doc.to_string())?;
    std::fs::create_dir_all(stage_app.join("tests"))?;
    let test = stage_app.join("tests/app_cases.rs");
    let skips = if reset.is_some() || wrapper.is_some() {
        &[][..]
    } else {
        unordered
    };
    std::fs::write(
        &test,
        cases_test_rs_with_wrapper(case_bin, &binary, skips, reset, wrapper, fresh),
    )?;
    front_door::rustfmt(&test);
    front_door::rustfmt(&main);
    Ok(())
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn target_items(repo: &Path, stage_app: &Path, target_dir: &Path) -> Vec<Item> {
    let decisions = repo.join("rust/DECISIONS.md");
    let Ok(text) = std::fs::read_to_string(&decisions) else {
        return vec![Item::new(
            "targets",
            Mark::Skip,
            "no rust/DECISIONS.md: only the host target was built",
        )];
    };
    let triple = Regex::new(TARGET_TRIPLE).expect("valid regex");
    let targets: BTreeSet<&str> = triple.find_iter(&text).map(|m| m.as_str()).collect();
    if targets.is_empty() {
        return vec![Item::new(
            "targets",
            Mark::Skip,
            "rust/DECISIONS.md names no target triple: only the host target was built",
        )];
    }
    let host = command_output("rustc", &["-vV"]).and_then(|v| {
        v.lines()
            .find_map(|l| l.strip_prefix("host: ").map(str::to_string))
    });
    let installed: Vec<String> = command_output("rustup", &["target", "list", "--installed"])
        .map(|t| t.lines().map(str::to_string).collect())
        .unwrap_or_default();
    targets
        .into_iter()
        .map(|target| {
            let name = format!("target {target}");
            if host.as_deref() == Some(target) {
                return Item::new(name, Mark::Pass, "the host: built and tested above");
            }
            if !installed.iter().any(|t| t == target) {
                return Item::new(
                    name,
                    Mark::Skip,
                    format!("not installed here: `rustup target add {target}` to check it"),
                );
            }
            let out = Command::new("cargo")
                .args(["check", "--quiet", "--target", target, "--manifest-path"])
                .arg(stage_app.join("Cargo.toml"))
                .env("CARGO_TARGET_DIR", target_dir)
                .output();
            match out {
                Ok(o) if o.status.success() => {
                    Item::new(name, Mark::Pass, "`cargo check` passes (not linked)")
                }
                Ok(o) => Item::new(
                    name,
                    Mark::Fail,
                    String::from_utf8_lossy(&o.stderr)
                        .lines()
                        .rev()
                        .take(10)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                Err(e) => Item::new(name, Mark::Fail, e.to_string()),
            }
        })
        .collect()
}

/// Folders of the machine itself: a file there belongs to the host, so it cannot be embedded or
/// shipped with the binary.
const HOST_DIRS: [&str; 7] = [
    "/proc/", "/sys/", "/dev/", "/etc/", "/usr/", "/var/", "/run/",
];

fn is_host_path(path: &str) -> bool {
    HOST_DIRS.iter().any(|dir| path.starts_with(dir))
}

fn asset_items(repo: &Path, sources: &[PathBuf]) -> Vec<Item> {
    let reads =
        Regex::new(r#"(?:read_to_string|read|read_dir|read_to_end|File::open|open)\(\s*"([^"]+)""#)
            .expect("valid regex");
    let mut items = Vec::new();
    let mut included = String::new();
    for root in sources {
        for file in files_under(root) {
            if file.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            for line in text.lines().filter(|l| l.contains("include_")) {
                included += line;
            }
            for c in reads.captures_iter(&text).filter(|c| !is_host_path(&c[1])) {
                items.push(Item::new(
                    "assets",
                    Mark::Warn,
                    format!(
                        "{} reads `{}` at run time from the working directory: embed it with include_str!/include_bytes! or ship it with the binary",
                        file.file_name().unwrap_or_default().to_string_lossy(),
                        &c[1]
                    ),
                ));
            }
        }
    }
    for dir in ASSET_DIRS {
        if repo.join(dir).is_dir() && !included.contains(dir) {
            items.push(Item::new(
                "assets",
                Mark::Warn,
                format!(
                    "the original has `{dir}/` and no include_str!/include_bytes! names it: embed what the app reads, or ship it with the binary"
                ),
            ));
        }
    }
    if items.is_empty() {
        items.push(Item::new(
            "assets",
            Mark::Pass,
            "no file read at run time from a fixed path, and no asset folder in the original",
        ));
    }
    items
}

/// Source with its comments blanked (strings are kept), so a scan reads code and not prose.
fn without_comments(src: &str) -> String {
    blanked(src, true)
}

/// Source with its comments and the text of its string literals blanked: only code is left.
fn code_only(src: &str) -> String {
    blanked(src, false)
}

fn blanked(src: &str, keep_strings: bool) -> String {
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut in_str = false;
    while i < b.len() {
        let c = b[i];
        if in_str {
            if c == b'\\' && i + 1 < b.len() {
                let len = src[i + 1..].chars().next().map_or(1, char::len_utf8);
                if keep_strings {
                    out.push_str(&src[i..i + 1 + len]);
                } else if b[i + 1] == b'\n' {
                    out.push('\n');
                }
                i += 1 + len;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
            let len = src[i..].chars().next().map_or(1, char::len_utf8);
            if keep_strings || c == b'"' || c == b'\n' {
                out.push_str(&src[i..i + len]);
            }
            i += len;
        } else if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            let mut depth = 1;
            i += 2;
            while i < b.len() && depth > 0 {
                if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
                    depth += 1;
                    i += 2;
                } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    if b[i] == b'\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
        } else if c == b'\'' {
            // A char literal such as '"' must not open a string.
            let len = char_literal_len(&src[i..]).unwrap_or(1);
            out.push_str(&src[i..i + len]);
            i += len;
        } else if let Some(len) = raw_string_len(src, i) {
            if keep_strings {
                out.push_str(&src[i..i + len]);
            } else {
                out.extend(src[i..i + len].chars().filter(|&c| c == '\n'));
                out.push_str("\"\"");
            }
            i += len;
        } else {
            if c == b'"' {
                in_str = true;
            }
            let len = src[i..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&src[i..i + len]);
            i += len;
        }
    }
    out
}

/// The length of the char literal `s` starts with (`'"'`, `'\''`, `'\u{22}'`); `None` for a
/// lifetime or a label.
fn char_literal_len(s: &str) -> Option<usize> {
    let mut chars = s.char_indices().skip(1);
    let (_, first) = chars.next()?;
    match first {
        '\'' => None,
        '\\' => {
            chars.next()?;
            chars.take(10).find(|&(_, c)| c == '\'').map(|(j, _)| j + 1)
        }
        _ => chars.next().filter(|&(_, c)| c == '\'').map(|(j, _)| j + 1),
    }
}

/// The length of the raw string literal (`r"…"`, `br#"…"#`, `cr"…"`) that starts at byte `i`.
fn raw_string_len(src: &str, i: usize) -> Option<usize> {
    let b = src.as_bytes();
    if !matches!(b[i], b'r' | b'b' | b'c')
        || (i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'))
    {
        return None;
    }
    let mut j = i + usize::from(b[i] != b'r');
    if b.get(j) != Some(&b'r') {
        return None;
    }
    j += 1;
    let hashes = b[j..].iter().take_while(|&&c| c == b'#').count();
    j += hashes;
    if b.get(j) != Some(&b'"') {
        return None;
    }
    j += 1;
    let close = format!("\"{}", "#".repeat(hashes));
    let end = src[j..]
        .find(&close)
        .map_or(src.len(), |k| j + k + close.len());
    Some(end - i)
}

/// Programs that run other programs or interpret the original's language.
const INTERPRETERS: [&str; 24] = [
    "node",
    "nodejs",
    "python",
    "python3",
    "py",
    "ruby",
    "java",
    "php",
    "dotnet",
    "deno",
    "bun",
    "tsx",
    "ts-node",
    "sh",
    "bash",
    "zsh",
    "dash",
    "cmd",
    "powershell",
    "pwsh",
    "env",
    "npx",
    "npm",
    "perl",
];

/// Crates that embed an interpreter or a VM, or run other processes: a front door built on one
/// answers from the original's language, not from Rust.
const EMBEDDED_RUNTIMES: [&str; 18] = [
    "pyo3",
    "rquickjs",
    "deno_core",
    "deno_runtime",
    "boa_engine",
    "mlua",
    "rlua",
    "rustpython",
    "rustpython-vm",
    "magnus",
    "rutie",
    "v8",
    "wasmtime",
    "wasmer",
    "duct",
    "subprocess",
    "xshell",
    "cmd_lib",
];

mod exec;

/// The independent source checks still cover unexpanded references, but not
/// top-level modules explicitly excluded from production builds.
fn runtime_source(mut source: String) -> String {
    use syn::spanned::Spanned;
    if !source.contains("cfg") || !source.contains("test") {
        return source;
    }
    if source.starts_with('\u{feff}') {
        source.remove(0);
    }
    if source.starts_with("#!") && !source[2..].trim_start().starts_with('[') {
        source.drain(..source.find('\n').unwrap_or(source.len()));
    }
    let Ok(file) = syn::parse_str::<syn::File>(&source) else {
        return source;
    };
    for item in file.items.into_iter().rev() {
        if let syn::Item::Mod(module) = item
            && module.attrs.iter().any(|a| {
                a.path().is_ident("cfg")
                    && a.parse_args::<syn::Ident>()
                        .is_ok_and(|name| name == "test")
            })
        {
            let range = module.span().byte_range();
            let lines = source[range.clone()]
                .bytes()
                .filter(|&b| b == b'\n')
                .count();
            source.replace_range(range, &"\n".repeat(lines));
        }
    }
    source
}

/// What the scan of a lifted front door looks for: the recorded command's words and the
/// repository folder name the original; everything else is generic.
struct EscapeScan<'a> {
    repo: &'a Path,
    /// The recorded command's words that name a file (`tcli.py`, `dist/cli.js`).
    entry_words: Vec<String>,
    /// The program names those words give (`tcli`).
    entry_stems: Vec<String>,
}

impl<'a> EscapeScan<'a> {
    fn new(repo: &'a Path, run: &[String]) -> Self {
        let entry_words: Vec<String> = run
            .iter()
            .filter(|w| !w.starts_with('-') && (w.contains('.') || w.contains('/')))
            .filter(|w| repo.join(w).exists())
            .cloned()
            .collect();
        let entry_stems = run
            .iter()
            .filter(|w| !w.starts_with('-'))
            .filter_map(|w| {
                Path::new(w)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_lowercase())
            })
            .collect();
        EscapeScan {
            repo,
            entry_words,
            entry_stems,
        }
    }

    /// Whether a program is the original's interpreter or the original itself.
    fn is_original(&self, program: &str) -> bool {
        Path::new(program).file_stem().is_some_and(|stem| {
            let base = stem.to_string_lossy().to_lowercase();
            INTERPRETERS.contains(&base.as_str())
                || base.starts_with("python")
                || self.entry_stems.contains(&base)
        })
    }

    /// Scan the app and the staged libraries it selects. Only the app's Cargo
    /// artifacts describe the features to reproduce in the library probes.
    fn scan(
        &self,
        app: (&Path, &Path),
        libraries: &[(&Path, PathBuf)],
    ) -> (Vec<String>, Vec<String>) {
        // Clippy resolves std process calls. Keep the separate non-std checks.
        let spawn = Regex::new(
            r"\btokio::process\b|\blibc::(?:exec\w*|system|popen|posix_spawn\w*|fork)\b",
        )
        .expect("valid regex");
        let literal = Regex::new(r#"Command::new\(\s*&?\s*"([^"]*)""#).expect("valid regex");
        let repo_path = self.repo.to_string_lossy().into_owned();
        let mut failures = Vec::new();
        let mut warnings = Vec::new();
        let mut graph = exec::HostGraph::default();
        // Binary names the lifted app and its staged crates ship, so a start of one of them
        // (`dest/bridge.exe`, a sibling `bb-cli.exe`) is a product entry point, not the original.
        let mut products: BTreeSet<String> = BTreeSet::new();
        let name =
            |table: &dyn toml_edit::TableLike| Some(table.get("name")?.as_str()?.to_string());
        for dir in std::iter::once(app.0).chain(libraries.iter().map(|(dir, _)| *dir)) {
            let Some(doc) = manifest(dir) else {
                continue;
            };
            if dir.join("src/main.rs").is_file() {
                let package = doc.get("package").and_then(TomlItem::as_table_like);
                products.extend(package.and_then(name));
            }
            let bins = doc.get("bin").and_then(TomlItem::as_array_of_tables);
            products.extend(bins.into_iter().flatten().filter_map(|bin| name(bin)));
        }
        products.retain(|name| !self.is_original(name));
        let dependencies = libraries
            .iter()
            .map(|(dir, target)| (*dir, target.as_path()));
        for (dir, target) in std::iter::once(app).chain(dependencies) {
            let before = failures.len();
            let crate_name = dir
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            if let Ok(manifest) = std::fs::read_to_string(dir.join("Cargo.toml"))
                && let Ok(doc) = crate::lang::without_bom(&manifest).parse::<DocumentMut>()
            {
                for table in ["dependencies", "build-dependencies", "dev-dependencies"] {
                    for dep in doc
                        .get(table)
                        .and_then(TomlItem::as_table_like)
                        .into_iter()
                        .flat_map(|t| t.iter().map(|(k, _)| k.to_string()))
                    {
                        if EMBEDDED_RUNTIMES.contains(&dep.as_str()) {
                            failures.push(format!(
                                "{crate_name}: depends on `{dep}`, which runs an interpreter or another process: the lifted binary has to answer in Rust"
                            ));
                        }
                    }
                }
            }
            let mut files: Vec<PathBuf> = files_under(&dir.join("src"));
            let build = dir.join("build.rs");
            if build.is_file() {
                files.push(build);
            }
            let mut spawns = exec::Spawns::new();
            if failures.len() == before {
                match graph.scan(dir, target, dir == app.0, &products) {
                    Ok(found) => spawns = found,
                    Err(error) => failures.push(format!(
                        "{crate_name}: cannot verify process calls with Clippy: {error:#}"
                    )),
                }
            }
            for file in files {
                if file.extension().is_none_or(|e| e != "rs") {
                    continue;
                }
                let rel = file.strip_prefix(dir).unwrap_or(&file);
                let source = runtime_source(std::fs::read_to_string(&file).unwrap_or_default());
                let text = without_comments(&source);
                let code = code_only(&source);
                let code: Vec<&str> = code.lines().collect();
                let all: Vec<&str> = text.lines().collect();
                for (n, line) in all.iter().enumerate() {
                    if spawn.is_match(line) {
                        let chunk = all[n..all.len().min(n + 3)].join(" ");
                        let program = match literal.captures(&chunk) {
                            Some(capture) => exec::Program::Literal(capture[1].to_owned()),
                            None => exec::Program::Unknown,
                        };
                        spawns.insert((rel.to_owned(), n + 1, program));
                    }
                }
                let rel = rel.display();
                for (n, line) in text.lines().enumerate() {
                    let at = format!("{crate_name}/{rel}:{}", n + 1);
                    if code.get(n).is_some_and(|l| l.contains("original::")) {
                        failures.push(format!(
                            "{at}: still calls `original::`: answer the case in Rust"
                        ));
                    }
                    if (!repo_path.is_empty() && line.contains(&repo_path))
                        || line.contains("RUST_ANYTHING_REPO")
                        || (line.contains("CARGO_MANIFEST_DIR") && line.contains(".."))
                    {
                        failures.push(format!(
                            "{at}: builds a path into the repository the original lives in: the lifted binary must not read it"
                        ));
                    }
                    for word in &self.entry_words {
                        if line.contains(&format!("\"{word}\""))
                            || line.contains(&format!("/{word}\""))
                        {
                            failures
                                .push(format!("{at}: names the original's entry point `{word}`"));
                        }
                    }
                }
            }
            for (file, line, program) in spawns {
                let at = format!("{crate_name}/{}:{line}", file.display());
                match program {
                    exec::Program::Literal(p) if !self.is_original(&p) => warnings.push(format!(
                        "{at}: starts the process `{p}`: the lifted binary needs it installed (the original hidden replay below ran it)"
                    )),
                    exec::Program::Literal(p) => failures.push(format!(
                        "{at}: starts `{p}`, the original's interpreter or program: a front door that shells out to the original is not Rust"
                    )),
                    exec::Program::SelfExe(_) => warnings.push(format!(
                        "{at}: starts itself from `current_exe`: a single executable answers its own roles"
                    )),
                    exec::Program::UserWord(_) => warnings.push(format!(
                        "{at}: starts the program its user names on the command line: the user chose it, not the port"
                    )),
                    exec::Program::Product => warnings.push(format!(
                        "{at}: starts a binary the lifted app ships: a product entry point, not the original"
                    )),
                    exec::Program::Unknown => failures.push(format!(
                        "{at}: spawns a process whose program is not a string literal, so the lift cannot tell it is not the original"
                    )),
                }
            }
        }
        for manifest in graph.unscanned() {
            failures.push(format!(
                "cannot verify process calls in unscanned path dependency: {}",
                manifest.display()
            ));
        }
        (failures, warnings)
    }
}

/// The original's files moved out of the way while the lifted binary is replayed, put back when
/// this is dropped (a failed lift, a panic and a finished lift alike).
struct HiddenOriginal {
    moved: Vec<(PathBuf, PathBuf)>,
    kept: Vec<PathBuf>,
}

const HIDDEN_SUFFIX: &str = ".rust-anything-hidden";

/// Fails when a folder still holds a path moved away by a lift that was stopped, or by one that
/// is replaying now.
fn refuse_leftover(dir: &Path) -> Result<()> {
    let leftover = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(HIDDEN_SUFFIX))
        });
    if let Some(hidden) = leftover {
        let name = hidden.to_string_lossy();
        bail!(
            "{} is left over from an earlier lift that was stopped, or another lift is replaying \
             now: once no lift runs, move it back to {} first",
            hidden.display(),
            &name[..name.len() - HIDDEN_SUFFIX.len()]
        );
    }
    Ok(())
}

fn strip_verbatim(path: &Path) -> &Path {
    path.to_str()
        .and_then(|s| s.strip_prefix(r"\\?\"))
        .filter(|rest| !rest.starts_with(r"UNC\"))
        .map(Path::new)
        .unwrap_or(path)
}

fn push_in_repo(repo: &Path, path: PathBuf, out: &mut Vec<PathBuf>) {
    if path.starts_with(repo) && path != repo && !out.contains(&path) {
        out.push(path);
    }
}

enum PathStep {
    Prefix(std::ffi::OsString),
    Root,
    Parent,
    Normal(std::ffi::OsString),
}

fn push_front_steps(path: &Path, pending: &mut std::collections::VecDeque<PathStep>) {
    use std::path::Component;
    let steps: Vec<PathStep> = strip_verbatim(path)
        .components()
        .filter_map(|c| match c {
            Component::Prefix(p) => Some(PathStep::Prefix(p.as_os_str().to_os_string())),
            Component::RootDir => Some(PathStep::Root),
            Component::CurDir => None,
            Component::ParentDir => Some(PathStep::Parent),
            Component::Normal(n) => Some(PathStep::Normal(n.to_os_string())),
        })
        .collect();
    for step in steps.into_iter().rev() {
        pending.push_front(step);
    }
}

fn disk_cased_symlink(path: &Path) -> PathBuf {
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        path.to_path_buf()
    }
    #[cfg(any(windows, target_os = "macos"))]
    {
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return path.to_path_buf();
        };
        let Ok(entries) = std::fs::read_dir(parent) else {
            return path.to_path_buf();
        };
        let target = name.to_string_lossy();
        let mut ci_match = None;
        for entry in entries.flatten() {
            let entry_name = entry.file_name();
            if entry_name == name {
                return path.to_path_buf();
            }
            if ci_match.is_none() && entry_name.to_string_lossy().eq_ignore_ascii_case(&target) {
                ci_match = Some(parent.join(entry_name));
            }
        }
        ci_match.unwrap_or_else(|| path.to_path_buf())
    }
}

/// Walks `start` step by step like the OS path resolver (capped at 40 symlink hops), recording
/// every in-repo symlink hop and in-repo final entry into `wrapper_paths`, and any in-repo
/// directory traversed before `..` into `traversed_dirs`.
fn collect_in_repo_hops(
    repo: &Path,
    start: &Path,
    wrapper_paths: &mut Vec<PathBuf>,
    traversed_dirs: &mut Vec<PathBuf>,
) {
    use std::collections::VecDeque;
    const MAX_SYMLINK_HOPS: usize = 40;

    let stripped = strip_verbatim(start);
    let mut cur = if stripped.is_absolute() {
        PathBuf::new()
    } else {
        repo.to_path_buf()
    };
    let mut pending = VecDeque::new();
    push_front_steps(stripped, &mut pending);

    let mut hops = 0usize;
    while let Some(step) = pending.pop_front() {
        match step {
            PathStep::Prefix(p) => cur.push(p),
            PathStep::Root => {
                cur.push(std::path::MAIN_SEPARATOR_STR);
                if !cur.starts_with(repo)
                    && let Ok(canon) = cur.canonical()
                    && canon.starts_with(repo)
                {
                    cur = canon;
                }
            }
            PathStep::Parent => {
                push_in_repo(repo, cur.clone(), traversed_dirs);
                if cur.parent().is_some() {
                    cur.pop();
                }
            }
            PathStep::Normal(name) => {
                cur.push(name);
                let Ok(meta) = cur.symlink_metadata() else {
                    return;
                };
                if meta.file_type().is_symlink() {
                    if cur.starts_with(repo) && cur != repo {
                        push_in_repo(repo, disk_cased_symlink(&cur), wrapper_paths);
                    }
                    if hops >= MAX_SYMLINK_HOPS {
                        return;
                    }
                    hops += 1;
                    let Ok(target) = std::fs::read_link(&cur) else {
                        return;
                    };
                    let target = strip_verbatim(&target);
                    if target.is_absolute() {
                        cur.clear();
                    } else if target.has_root() {
                        if let Some(std::path::Component::Prefix(p)) = cur.components().next() {
                            let prefix = p.as_os_str().to_os_string();
                            cur.clear();
                            cur.push(prefix);
                        } else {
                            cur.clear();
                        }
                    } else {
                        cur.pop();
                    }
                    push_front_steps(target, &mut pending);
                } else if let Ok(canon) = cur.canonical()
                    && canon.starts_with(repo)
                {
                    cur = canon;
                }
            }
        }
    }
    if cur.symlink_metadata().is_ok() {
        push_in_repo(repo, cur, wrapper_paths);
    }
}

#[cfg(not(windows))]
fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        meta.permissions().mode() & 0o111 != 0
            && rustix::fs::access(path, rustix::fs::Access::EXEC_OK).is_ok()
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(not(windows))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnixCandidate {
    /// Not runnable (`ENOENT` / `EACCES` / broken shebang interpreter): `Command` skips it.
    Skip,
    /// Runnable (or fails with a terminal error like `ENOEXEC`/`ELOOP` where `PATH` search stops):
    /// protect and stop scanning.
    Match,
    /// Relative shebang interpreter while replay `cwd` is unknown: protect and keep scanning.
    #[cfg(unix)]
    Uncertain,
}

#[cfg(unix)]
fn parse_shebang_interpreter(path: &Path) -> Option<PathBuf> {
    use std::io::Read as _;
    use std::os::unix::ffi::OsStrExt as _;

    // Matches Linux `BINPRM_BUF_SIZE` (256) and macOS `MAXINTERP` (512) without reading whole
    // binaries. Linux can truncate optional arguments if the interpreter is complete.
    #[cfg(target_os = "linux")]
    const MAX_SHEBANG: usize = 256;
    #[cfg(not(target_os = "linux"))]
    const MAX_SHEBANG: usize = 512;

    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = [0u8; MAX_SHEBANG];
    let mut filled = 0;
    while filled < buf.len() {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => {
                filled += n;
                if buf[..filled].contains(&b'\n') {
                    break;
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
    let header = &buf[..filled];
    if !header.starts_with(b"#!") {
        return None;
    }
    // Unix kernels terminate shebang parsing at '\n' or '\0' and do NOT strip '\r' (so
    // `#!/bin/sh\r\n` looks up `/bin/sh\r` and fails `execve` with `ENOENT`).
    let line_end = match header.iter().position(|&b| b == b'\n' || b == b'\0') {
        Some(pos) => pos,
        #[cfg(target_os = "linux")]
        None if filled == buf.len() => {
            let rest = &header[2..filled - 1];
            let start = rest.iter().position(|&b| b != b' ' && b != b'\t')?;
            rest[start..]
                .iter()
                .position(|&b| b == b' ' || b == b'\t')?;
            filled - 1
        }
        #[cfg(not(target_os = "linux"))]
        None if filled == buf.len() => return None,
        None => header.len(),
    };
    let rest = &header[2..line_end];
    let start = rest.iter().position(|&b| b != b' ' && b != b'\t')?;
    let after_ws = &rest[start..];
    let token_len = after_ws
        .iter()
        .position(|&b| b == b' ' || b == b'\t')
        .unwrap_or(after_ws.len());
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(
        &after_ws[..token_len],
    )))
}

#[cfg(not(windows))]
fn classify_unix_executable(
    path: &Path,
    unix_cwd: Option<&Path>,
    interpreters: &mut Vec<PathBuf>,
) -> UnixCandidate {
    if !is_executable_file(path) {
        return UnixCandidate::Skip;
    }
    classify_unix_shebang_chain(path, unix_cwd, 0, interpreters)
}

#[cfg(not(windows))]
fn classify_unix_shebang_chain(
    path: &Path,
    unix_cwd: Option<&Path>,
    depth: usize,
    interpreters: &mut Vec<PathBuf>,
) -> UnixCandidate {
    #[cfg(unix)]
    {
        // Linux enforces `BINPRM_MAX_RECURSION` (4) shebang hops before returning `ELOOP` (which
        // stops `PATH` search).
        if depth >= 4 {
            return UnixCandidate::Match;
        }
        let Some(interp) = parse_shebang_interpreter(path) else {
            return UnixCandidate::Match;
        };
        let resolved = if interp.is_absolute() {
            interp
        } else if let Some(cwd) = unix_cwd {
            cwd.join(interp)
        } else {
            return UnixCandidate::Uncertain;
        };
        if !is_executable_file(&resolved) {
            interpreters.clear();
            return UnixCandidate::Skip;
        }
        interpreters.push(resolved);
        // Linux recursively resolves up to 4 nested shebangs; Darwin/BSD kernels reject nested
        // shebangs with `ENOEXEC`, where `PATH` search stops at this candidate.
        #[cfg(target_os = "linux")]
        if let Some(next) = interpreters.last().cloned() {
            return classify_unix_shebang_chain(&next, unix_cwd, depth + 1, interpreters);
        }
        UnixCandidate::Match
    }
    #[cfg(not(unix))]
    {
        let _ = (path, unix_cwd, depth, interpreters);
        UnixCandidate::Match
    }
}

/// Resolves bare wrapper executable candidate(s) for one case's `PATH` configuration, matching
/// `app::replay` / `http::Server::start` / `process::command_with_path`.
fn resolve_path_executables(
    word: &str,
    unix_cwd: Option<&Path>,
    parent_path: Option<&std::ffi::OsStr>,
    case_path: &app::CasePath,
) -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        let _ = unix_cwd;
        let cwd = std::env::current_dir().ok();
        let resolve_dirs = |paths: &std::ffi::OsStr| -> Vec<PathBuf> {
            std::env::split_paths(paths)
                .filter(|dir| !dir.as_os_str().is_empty())
                .map(|dir| {
                    if dir.is_absolute() {
                        dir
                    } else if let Some(base) = &cwd {
                        base.join(dir)
                    } else {
                        dir
                    }
                })
                .collect()
        };
        let child_dirs = match case_path {
            app::CasePath::Override(override_path) => resolve_dirs(override_path.as_os_str()),
            app::CasePath::Inherit | app::CasePath::Unset => Vec::new(),
        };
        let parent_dirs = parent_path.map(resolve_dirs).unwrap_or_default();
        // Matches `std::process::Command` and `process::batch_script`: Windows always searches
        // `child_dirs -> current_exe().parent() -> System32 -> Windows -> parent_dirs`.
        let native: Vec<PathBuf> = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .into_iter()
            .chain(
                std::env::var_os("SystemRoot")
                    .map(PathBuf::from)
                    .into_iter()
                    .flat_map(|root| [root.join("System32"), root]),
            )
            .collect();
        let name = Path::new(word);
        let found = if name.extension().is_none() {
            let mut exe = std::ffi::OsString::from(word);
            exe.push(".exe");
            child_dirs
                .iter()
                .chain(&native)
                .chain(&parent_dirs)
                .map(|dir| dir.join(&exe))
                .find(|cand| cand.is_file())
                .or_else(|| {
                    child_dirs.iter().chain(&parent_dirs).find_map(|dir| {
                        ["cmd", "bat"]
                            .iter()
                            .map(|ext| dir.join(name).with_extension(ext))
                            .find(|cand| cand.is_file())
                    })
                })
        } else {
            child_dirs
                .into_iter()
                .chain(native)
                .chain(parent_dirs)
                .map(|dir| dir.join(name))
                .find(|cand| cand.is_file())
        };
        found.into_iter().collect()
    }
    #[cfg(not(windows))]
    {
        let paths = match case_path {
            app::CasePath::Inherit => match parent_path {
                Some(path) => path,
                None => return Vec::new(),
            },
            app::CasePath::Override(override_path) => override_path.as_os_str(),
            // Matches `process::effective_path`: Unix `Command::spawn` uses the default search
            // path when `PATH` is removed or the environment is cleared without re-adding `PATH`.
            app::CasePath::Unset => std::ffi::OsStr::new("/bin:/usr/bin"),
        };
        let mut matches = Vec::new();
        for dir in std::env::split_paths(paths) {
            let cand = if dir.is_absolute() {
                dir.join(word)
            } else if let Some(cwd) = unix_cwd {
                cwd.join(&dir).join(word)
            } else if let Ok(rest) = dir.strip_prefix("../..") {
                // CLI case cwd is temp_dir/<run>/cwd. Preserve possible repository
                // wrappers without assuming these paths shadow later entries.
                let possible = std::env::temp_dir().join(rest).join(word);
                if is_executable_file(&possible) {
                    matches.push(possible);
                }
                continue;
            } else {
                continue;
            };
            let mut interpreters = Vec::new();
            match classify_unix_executable(&cand, unix_cwd, &mut interpreters) {
                UnixCandidate::Skip => {}
                UnixCandidate::Match => {
                    matches.push(cand);
                    matches.extend(interpreters);
                    break;
                }
                #[cfg(unix)]
                UnixCandidate::Uncertain => {
                    matches.push(cand);
                    matches.extend(interpreters);
                }
            }
        }
        matches
    }
}

impl HiddenOriginal {
    /// Hides what the recorded command runs: each word that names a file or folder of the
    /// repository (outside `rust/`), as the top-level folder or file that holds it. Paths named
    /// by `--wrapper` stay in place so the wrapper can still run; when a wrapper shares a
    /// top-level folder with an original entry point, only the highest subtree of the original
    /// that does not hold the wrapper is moved away.
    fn hide_for_replay(
        repo: &Path,
        run: &[String],
        wrapper: Option<&[String]>,
        config: Option<&app::Config>,
    ) -> Result<Self> {
        Self::hide_for_replay_with_path(
            repo,
            run,
            wrapper,
            config,
            std::env::var_os("PATH").as_deref(),
        )
    }

    #[cfg(test)]
    fn hide(repo: &Path, run: &[String], wrapper: Option<&[String]>) -> Result<Self> {
        Self::hide_with_path(repo, run, wrapper, std::env::var_os("PATH").as_deref())
    }

    #[cfg(test)]
    fn hide_with_path(
        repo: &Path,
        run: &[String],
        wrapper: Option<&[String]>,
        path_env: Option<&std::ffi::OsStr>,
    ) -> Result<Self> {
        let config = app::Config::load(repo)?;
        Self::hide_for_replay_with_path(repo, run, wrapper, config.as_ref(), path_env)
    }

    fn hide_for_replay_with_path(
        repo: &Path,
        run: &[String],
        wrapper: Option<&[String]>,
        config: Option<&app::Config>,
        parent_path: Option<&std::ffi::OsStr>,
    ) -> Result<Self> {
        let mut wrapper_paths: Vec<PathBuf> = Vec::new();
        let mut traversed_dirs: Vec<PathBuf> = Vec::new();
        let needs_path_lookup = wrapper.and_then(|words| words.first()).is_some_and(|word| {
            !word.is_empty()
                && !word.starts_with('-')
                && !word.contains('/')
                && !word.contains('\\')
                && !repo.join(word).is_file()
        });
        let (case_paths, unix_cwd) = if !needs_path_lookup {
            (Vec::new(), None)
        } else if let Some(http) = config.and_then(|c| c.http.as_ref()) {
            // `http::Server::start` uses `repo` as `cwd` only when no `--fresh` snapshot is set.
            (
                vec![app::CasePath::Inherit],
                http.fresh.is_empty().then_some(repo),
            )
        } else {
            let paths = app::case_paths(repo)?;
            (
                if paths.is_empty() {
                    vec![app::CasePath::Inherit]
                } else {
                    paths
                },
                None,
            )
        };
        for (idx, word) in wrapper.into_iter().flatten().enumerate() {
            if word.starts_with('-') || word.is_empty() {
                continue;
            }
            let is_bare = !word.contains('/') && !word.contains('\\');
            if idx == 0 && is_bare {
                // `app::resolve_word` prefers a file at `repo/<word>` before searching `PATH`.
                if repo.join(word).is_file() {
                    collect_in_repo_hops(
                        repo,
                        Path::new(word),
                        &mut wrapper_paths,
                        &mut traversed_dirs,
                    );
                } else {
                    let mut any_unresolved = false;
                    for case_path in &case_paths {
                        let found =
                            resolve_path_executables(word, unix_cwd, parent_path, case_path);
                        if found.is_empty() {
                            any_unresolved = true;
                        } else {
                            for path in found {
                                collect_in_repo_hops(
                                    repo,
                                    &path,
                                    &mut wrapper_paths,
                                    &mut traversed_dirs,
                                );
                            }
                        }
                    }
                    if any_unresolved && cfg!(windows) && Path::new(word).extension().is_none() {
                        let with_exe = repo.join(format!("{word}.exe"));
                        if with_exe.is_file() {
                            collect_in_repo_hops(
                                repo,
                                &with_exe,
                                &mut wrapper_paths,
                                &mut traversed_dirs,
                            );
                        }
                    }
                }
            } else if !is_bare || repo.join(word).is_file() {
                collect_in_repo_hops(
                    repo,
                    Path::new(word),
                    &mut wrapper_paths,
                    &mut traversed_dirs,
                );
                if idx == 0
                    && cfg!(windows)
                    && Path::new(word).extension().is_none()
                    && !repo.join(word).exists()
                {
                    let with_exe = format!("{word}.exe");
                    if repo.join(&with_exe).is_file() {
                        collect_in_repo_hops(
                            repo,
                            Path::new(&with_exe),
                            &mut wrapper_paths,
                            &mut traversed_dirs,
                        );
                    }
                }
            }
        }
        let mut targets: Vec<PathBuf> = Vec::new();
        let mut kept: Vec<PathBuf> = Vec::new();
        for word in run.iter().filter(|w| !w.starts_with('-')) {
            let Ok(path) = repo.join(word).canonical() else {
                continue;
            };
            let Ok(rel) = path.strip_prefix(repo) else {
                continue;
            };
            let Some(first) = rel.components().next() else {
                continue;
            };
            let name = first.as_os_str().to_string_lossy();
            if name == "rust" || name == ".git" || name.ends_with(HIDDEN_SUFFIX) {
                continue;
            }
            if wrapper_paths.contains(&path) {
                push_in_repo(repo, path, &mut kept);
                continue;
            }
            let mut candidate = repo.to_path_buf();
            let mut chosen = None;
            for comp in rel.components() {
                candidate.push(comp.as_os_str());
                if !wrapper_paths
                    .iter()
                    .chain(&traversed_dirs)
                    .any(|w| w.starts_with(&candidate))
                {
                    chosen = Some(candidate.clone());
                    break;
                }
            }
            let Some(hide_path) = chosen else {
                push_in_repo(repo, path, &mut kept);
                continue;
            };
            if !targets.iter().any(|t| hide_path.starts_with(t)) {
                targets.retain(|t| !t.starts_with(&hide_path));
                targets.push(hide_path);
            }
        }
        let mut checked = BTreeSet::from([repo.to_path_buf()]);
        refuse_leftover(repo)?;
        for word in run.iter().filter(|w| !w.starts_with('-')) {
            if word.is_empty() {
                continue;
            }
            let full = repo.join(word);
            let mut ancestor = full.parent();
            while let Some(dir) = ancestor {
                if dir == repo {
                    break;
                }
                if let Ok(canon) = dir.canonical() {
                    if canon == repo {
                        break;
                    }
                    if canon.starts_with(repo) && canon.is_dir() {
                        for existing in canon.ancestors() {
                            if !existing.starts_with(repo)
                                || !checked.insert(existing.to_path_buf())
                            {
                                break;
                            }
                            refuse_leftover(existing)?;
                        }
                    }
                }
                ancestor = dir.parent();
            }
        }
        for w in wrapper_paths.iter().chain(&traversed_dirs) {
            for existing in w.ancestors() {
                if !existing.starts_with(repo) || !checked.insert(existing.to_path_buf()) {
                    break;
                }
                if existing.is_dir() {
                    refuse_leftover(existing)?;
                }
            }
        }
        for target in &targets {
            if let Some(parent) = target.parent()
                && checked.insert(parent.to_path_buf())
            {
                refuse_leftover(parent)?;
            }
        }
        let mut hidden = HiddenOriginal {
            moved: Vec::new(),
            kept,
        };
        for top in targets {
            let mut target = top.clone().into_os_string();
            target.push(HIDDEN_SUFFIX);
            let target = PathBuf::from(target);
            std::fs::rename(&top, &target).with_context(|| {
                format!("hiding {} to replay without the original", top.display())
            })?;
            hidden.moved.push((top, target));
        }
        Ok(hidden)
    }

    fn names(&self, repo: &Path) -> Vec<String> {
        self.moved
            .iter()
            .map(|(from, _)| {
                from.strip_prefix(repo)
                    .unwrap_or(from)
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }
}

impl Drop for HiddenOriginal {
    fn drop(&mut self) {
        for (from, to) in self.moved.drain(..).rev() {
            if let Err(e) = std::fs::rename(&to, &from) {
                eprintln!(
                    "could not move {} back to {}: {e}; move it back by hand",
                    to.display(),
                    from.display()
                );
            }
        }
    }
}

/// What the recording checks that the lifted `cargo test` (trycmd) does not: it reads command
/// lines, standard streams and written files, and nothing the recording added besides.
fn trycmd_gaps(repo: &Path, config: Option<&app::Config>) -> Vec<&'static str> {
    let mut gaps = Vec::new();
    if let Some(config) = config {
        if config.effects.is_some() {
            gaps.push("the effects (HTTP calls, mail, database)");
        }
        if config.float_tolerance.is_some() || !config.float_files.is_empty() {
            gaps.push("the float tolerance");
        }
        if !config.normalizers.is_empty() || config.normalize.iter().any(|n| n != "key-order") {
            gaps.push("the normalizers (timestamps, ids, patterns)");
        }
    }
    let has = |ext: &str| {
        std::fs::read_dir(app::cases_dir(repo))
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == ext))
    };
    if has("removed") {
        gaps.push("the files a case removes");
    }
    if has(crate::effects::EXT) && !gaps.iter().any(|g| g.starts_with("the effects")) {
        gaps.push("the effects (HTTP calls, mail, database)");
    }
    gaps
}

struct ReplayInCi<'a> {
    kind: AppKind,
    gaps: &'a [&'a str],
    across_count: usize,
    across_lines_tracked: bool,
    has_reset: bool,
    wrapper: Option<&'a str>,
    has_unordered: bool,
    has_renamed: bool,
    key_order: bool,
}

fn replay_in_ci_detail(info: &ReplayInCi<'_>) -> String {
    let library = info.kind == AppKind::Library;
    if let Some(wrapper) = info.wrapper {
        let build = wrapped_build_hint(wrapper);
        if info.kind == AppKind::Http {
            return format!(
                "trycmd runs command lines only: run `rust-anything app replay <repo> --build {build}` in CI for the HTTP cases"
            );
        }
        if info.has_reset {
            return format!(
                "the recording resets state with a --db-reset command and runs through the wrapper `{wrapper}`, which trycmd cannot run: rust/app/tests/app_cases.rs is ignored on `cargo test`, so run `rust-anything app replay <repo> --build {build}` in CI"
            );
        }
        return format!(
            "the recording runs through the wrapper `{wrapper}`, which trycmd cannot run: rust/app/tests/app_cases.rs is ignored on `cargo test`, so run `rust-anything app replay <repo> --build {build}` in CI"
        );
    }
    if !info.gaps.is_empty() && info.kind == AppKind::Cli && !library {
        format!(
            "rust/app/tests/app_cases.rs runs the cases with trycmd on `cargo test`, which does not check {}{}: run `rust-anything app replay <repo> --build <the binary>` in CI for those",
            info.gaps.join(", "),
            if info.across_count == 0 {
                String::new()
            } else {
                format!(
                    ", and skips the {} {} a normalizer that spans lines rewrote{}",
                    info.across_count,
                    cases(info.across_count),
                    if !info.across_lines_tracked {
                        " (this recording did not keep which cases those are, so it skips every case with a `[..]`: record again to skip only them)"
                    } else {
                        ""
                    }
                )
            }
        )
    } else if library {
        "the recorded cases ran through the units' bindings, which the lift removes: `cargo test` on the crates is what CI keeps; turn the cases that matter into Rust tests".to_string()
    } else if info.kind == AppKind::Http {
        "trycmd runs command lines only: run `rust-anything app replay <repo> --build <the binary>` in CI for the HTTP cases".to_string()
    } else if info.has_reset {
        "the recording resets state with a --db-reset command before each case, which trycmd cannot run: rust/app/tests/app_cases.rs is ignored on `cargo test`, so run `rust-anything app replay <repo> --build <the binary>` in CI".to_string()
    } else if info.has_unordered {
        "rust/app/tests/app_cases.rs runs the cases with trycmd on `cargo test`, which compares line order exactly, so it skips the cases whose order the original's own runs disagreed on: also run `rust-anything app replay <repo> --build <the binary>` in CI for them".to_string()
    } else if info.has_renamed {
        "rust/app/tests/app_cases.rs runs the cases with trycmd on `cargo test`, which compares written files by their exact names, so it skips the cases that wrote a file named by a normalized value (a time, an id): also run `rust-anything app replay <repo> --build <the binary>` in CI for them".to_string()
    } else if info.key_order {
        "rust/app/tests/app_cases.rs runs the cases with trycmd on `cargo test`, which compares JSON as text: also run `rust-anything app replay <repo> --build <the binary>` in CI for the key-order normalizer".to_string()
    } else {
        "rust/app/tests/app_cases.rs runs the recorded cases with trycmd on `cargo test`"
            .to_string()
    }
}

/// The `replay` line: what passed against the lifted binary with the original hidden, what could
/// be hidden, whether a wrapper ran it, and how many cases still fell back to the original.
fn replay_detail(
    passed: usize,
    total: usize,
    hidden: &[String],
    kept: &[String],
    fell_back: Option<usize>,
    wrapper: Option<&str>,
) -> String {
    let via = wrapper
        .map(|w| format!(" through wrapper `{w}` (did not run bare)"))
        .unwrap_or_default();
    let (moved, stayed) = (hidden.join(", "), kept.join(", "));
    format!(
        "{}/{} cases pass against the lifted binary{} with the original {}. {}",
        passed,
        total,
        via,
        match (hidden.is_empty(), kept.is_empty()) {
            (true, true) => "hidden (nothing in the repository was named by the recorded command, so nothing could be hidden)".to_string(),
            (true, false) => format!(
                "not hidden (the wrapper needs every path the recorded command names: {stayed})"
            ),
            (false, true) => format!("hidden (moved away for the run: {moved})"),
            (false, false) => format!(
                "hidden except what the wrapper needs (moved away for the run: {moved}; kept in place: {stayed})"
            ),
        },
        match fell_back {
            Some(n) => format!("{n} {} fell back to the original", cases(n)),
            None => "The lifted binary did not report fallback status".to_owned(),
        }
    )
}

/// The noun for a count of cases, chosen from the count itself: a line about one case says
/// "1 case", and no count is ever left with the plural noun.
fn cases(n: usize) -> &'static str {
    match n {
        1 => "case",
        _ => "cases",
    }
}

const JOURNAL: &str = "rust/lift-commit.json";
const STAGE_PREFIX: &str = "rust-anything-lift-";

/// The commit of a lift that passed its checks: the checked copy and the folders it is copied
/// into. It stays on disk until the lift is logged, so a lift that stops part way is finished by
/// the next one instead of leaving the app lifted and a unit still bound.
#[derive(Debug, Serialize, Deserialize)]
struct Journal {
    stage: PathBuf,
    library: bool,
    syncs: Vec<(PathBuf, PathBuf)>,
    /// The files the copy removes, saved before it removes any.
    #[serde(default)]
    removed: Vec<PathBuf>,
    /// The copy is done, and only the build is left: a retry does not copy over what was edited
    /// since.
    #[serde(default)]
    copied: bool,
    /// The recorded cases against the checked copy.
    #[serde(default)]
    replay: Option<ReplayOutcome>,
    /// Wrapper command passed to `--wrapper`, when the lifted binary did not run bare.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wrapper: Option<String>,
}

impl Journal {
    fn load(repo: &Path) -> Result<Option<Self>> {
        let path = repo.join(JOURNAL);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let journal: Self = serde_json::from_str(crate::lang::without_bom(&text))
                    .with_context(|| format!("parsing {}", path.display()))?;
                journal.check_paths(repo)?;
                Ok(Some(journal))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    fn check_paths(&self, repo: &Path) -> Result<()> {
        let climbs = |p: &Path| p.components().any(|c| c == std::path::Component::ParentDir);
        let real = |p: &Path| p.canonical().unwrap_or_else(|_| p.to_path_buf());
        let stage_name = self.stage.file_name().and_then(|n| n.to_str());
        ensure!(
            self.stage.is_absolute()
                && !climbs(&self.stage)
                && !self.stage.is_symlink()
                && stage_name.is_some_and(|n| n.starts_with(STAGE_PREFIX)),
            "{JOURNAL} names {} as the checked copy, which is not a folder `app lift` made: \
             nothing was changed; delete {JOURNAL} and lift again",
            self.stage.display()
        );
        let rust = real(&repo.join("rust"));
        for (from, to) in &self.syncs {
            ensure!(
                !climbs(from)
                    && !climbs(to)
                    && real(from).starts_with(real(&self.stage))
                    && real(to).starts_with(&rust)
                    && real(to) != rust,
                "{JOURNAL} copies {} over {}, which `app lift` never writes: nothing was changed; \
                 delete {JOURNAL} and lift again",
                from.display(),
                to.display()
            );
        }
        Ok(())
    }

    fn save(&self, repo: &Path) -> Result<()> {
        let path = repo.join(JOURNAL);
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)? + "\n")
            .with_context(|| format!("writing {}", tmp.display()))?;
        std::fs::rename(&tmp, &path).with_context(|| format!("writing {}", path.display()))
    }

    /// Copies the checked copy over each folder, once: the files it removes are saved first, and
    /// that it is done after.
    fn apply(&mut self, repo: &Path) -> Result<()> {
        if self.copied {
            return Ok(());
        }
        for dir in std::iter::once(&self.stage).chain(self.syncs.iter().map(|(from, _)| from)) {
            ensure!(
                dir.is_dir(),
                "a lift stopped while it copied the lifted crates into rust/, and the checked copy \
                 it copied from ({}) is gone: restore rust/ from version control, delete \
                 {JOURNAL}, and lift again",
                dir.display()
            );
        }
        for (from, to) in &self.syncs {
            for path in files_under(to) {
                let rel = path.strip_prefix(to).unwrap_or(&path);
                if !from.join(rel).exists() && !self.removed.contains(&path) {
                    self.removed.push(path);
                }
            }
        }
        self.save(repo)?;
        for (from, to) in &self.syncs {
            sync(from, to)?;
        }
        self.copied = true;
        self.save(repo)
    }

    /// The commit is logged: the journal goes, then the checked copy.
    fn finish(repo: &Path) {
        let Ok(Some(journal)) = Self::load(repo) else {
            return;
        };
        if let Err(e) = std::fs::remove_file(repo.join(JOURNAL)) {
            eprintln!(
                "warning: {JOURNAL} was not removed ({e}): delete it, then {}",
                journal.stage.display()
            );
            return;
        }
        let _ = std::fs::remove_dir_all(&journal.stage);
    }
}

/// Applies the journal and builds the lifted app; returns the binary.
fn commit(repo: &Path, journal: &mut Journal) -> Result<Option<PathBuf>> {
    journal.apply(repo)?;
    let app_dir = repo.join(APP_DIR);
    let target_dir = app_dir.join("target");
    let binary = if journal.library {
        crate::library::cargo_build_lib(&app_dir, Some(&target_dir))?;
        None
    } else {
        Some(front_door::cargo_build(&app_dir, Some(&target_dir))?)
    };
    Ok(binary)
}

fn relative_to(repo: &Path, paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|p| {
            p.strip_prefix(repo)
                .unwrap_or(p)
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// Lifts the app and, when it did, appends the lift to the repository's audit log.
pub fn lift(opts: &LiftOptions) -> Result<LiftOutcome> {
    let outcome = lift_app_dir(opts)?;
    if crate::audit::lifted(opts.repo, &outcome) {
        Journal::finish(opts.repo);
    }
    Ok(outcome)
}

fn lift_app_dir(opts: &LiftOptions) -> Result<LiftOutcome> {
    let repo = crate::walk::resolve_root(opts.repo)?;
    let _lock = front_door::WireLock::take(&repo)?;
    if let Some(mut journal) = Journal::load(&repo)? {
        let binary = commit(&repo, &mut journal)?;
        let state = State::load(&repo)?;
        return Ok(LiftOutcome {
            lifted: true,
            blockers: Vec::new(),
            checklist: vec![Item::new(
                "commit",
                Mark::Pass,
                "finished a lift that stopped while it copied the checked crates into rust/",
            )],
            units: state.units.iter().map(|u| u.crate_name.clone()).collect(),
            removed: relative_to(&repo, &journal.removed),
            binary,
            replay: journal.replay,
            stage: None,
            wrapper: journal.wrapper,
        });
    }
    let wrapper = parse_wrapper(opts.wrapper)?;
    let wrapper_display = wrapper.as_ref().map(|(s, _)| s.as_str());
    let wrapper_words = wrapper.as_ref().map(|(_, w)| w.as_slice());
    refuse_leftover(&repo)?;
    let config = app::Config::load(&repo)?;
    front_door::refuse_unrecorded(&repo, opts.repo)?;
    let mut state = State::load(&repo)?;
    if state.lifted {
        bail!("{} is already lifted", repo.join(APP_DIR).display());
    }
    let library = state.kind == AppKind::Library;
    if library {
        ensure!(
            wrapper_display.is_none(),
            "{} is a library: its cases replay through each unit's bindings, so `--wrapper` does not apply",
            state.name
        );
    }
    ensure!(
        library || config.is_some(),
        "{}",
        front_door::no_recorded_cases(&repo, opts.repo)
    );
    let case_bin = config
        .as_ref()
        .map_or_else(|| state.name.clone(), |c| c.name.clone());
    let key_order = config
        .as_ref()
        .is_some_and(|c| c.normalize.iter().any(|n| n == "key-order"));
    let unordered: Vec<&String> = config
        .as_ref()
        .map(|c| c.unordered.keys().collect())
        .unwrap_or_default();
    // Cases trycmd cannot check: it compares written files by their exact paths.
    let renamed = match &config {
        Some(config) => app::cases_with_normalized_file_names(&repo, config)?,
        None => Vec::new(),
    };
    // Nor output a normalizer rewrote across lines: its `[..]` stands for several lines.
    let across = config
        .as_ref()
        .map(|config| app::cases_normalized_across_lines(&repo, config))
        .unwrap_or_default();
    // trycmd cannot run the command the recording resets state with before each case.
    let reset: Option<String> = config
        .as_ref()
        .and_then(|c| c.effects.as_ref())
        .and_then(|effects| effects.db_reset.clone());
    let across_count = across.len();
    let mut replay_only = across;
    if let Some(config) = &config {
        replay_only.extend(json_layout_skips(&repo, config)?);
    }
    let skipped = trycmd_skips(&unordered, &renamed, &replay_only);
    let app_dir = repo.join(APP_DIR);
    let rust_dir = repo
        .join("rust")
        .canonical()
        .unwrap_or_else(|_| repo.join("rust"));
    let mut blockers = Vec::new();
    if state.units.is_empty() {
        // The command `app front-door` printed. With no recorded command, the root command is
        // wired under the app's own name.
        let root = (state.kind == AppKind::Cli && state.commands.is_empty())
            .then_some(state.name.as_str());
        let wire = front_door::wire_hint(opts.repo, state.kind, root);
        blockers.push(if state.kind == AppKind::Cli {
            format!(
                "no unit is wired yet: run `{wire}` first ({})",
                front_door::WHOLE_COMMANDS
            )
        } else {
            format!("no unit is wired yet: run `{wire}` first")
        });
    }
    let mut units = Vec::new();
    for unit in &state.units {
        let dir = app_dir
            .join(&unit.path)
            .canonical()
            .with_context(|| format!("unit crate {} not found", unit.path))?;
        if !dir.starts_with(&rust_dir) {
            blockers.push(format!(
                "{}: lift works on unit crates under rust/, and this one is at {}",
                unit.crate_name,
                dir.display()
            ));
        }
        let glue = app_dir
            .join("src/units")
            .join(format!("{}.rs", front_door::ident(&unit.name)));
        let glue_text = std::fs::read_to_string(&glue).unwrap_or_default();
        if !library && front_door::is_stub(&glue_text) {
            blockers.push(format!(
                "{}: the glue in {} is still the generated stub",
                unit.name,
                glue.display()
            ));
        } else if !library && code_only(&glue_text).contains("original::") {
            blockers.push(format!(
                "{}: the glue in {} still hands cases to the original (`original::`): answer them in Rust, then lift again",
                unit.name,
                glue.display()
            ));
        }
        units.push((unit.clone(), dir));
    }
    let main = std::fs::read_to_string(app_dir.join("src/main.rs")).unwrap_or_default();
    if !library && !is_generated_main(&main, &state) && code_only(&main).contains("original::") {
        blockers.push(
            "src/main.rs was changed and still calls the original: remove `mod original`, `original::report_fallbacks()` and `original::run` by hand, then lift again"
                .to_string(),
        );
    }

    let target_dir = app_dir.join("target");
    let mut built = false;
    let before = if library {
        crate::library::cargo_build_lib(&app_dir, Some(&target_dir))
            .and_then(|()| crate::library::replay(&repo, &state, None))
    } else {
        front_door::cargo_build(&app_dir, Some(&target_dir)).and_then(|exe| {
            built = true;
            let build = replay_build(wrapper_words, &exe);
            app::replay(&ReplayOptions {
                case: None,
                repo: &repo,
                build: Some(&build),
                timeout_secs: None,
                port: None,
            })
        })
    };
    let replay_before = match &before {
        Ok(r) => Some((r.passed, r.total)),
        Err(_) => None,
    };
    match before {
        Err(e) => blockers.push(match wrapper_display.filter(|_| built) {
            Some(w) => format!("the front door does not run through wrapper `{w}`: {e:#}"),
            None => format!("the front door does not build: {e:#}"),
        }),
        Ok(replay) => {
            if replay.passed != replay.total {
                blockers.push(format!(
                    "{} of {} cases fail against the front door (see {})",
                    replay.total - replay.passed,
                    replay.total,
                    replay.report.display()
                ));
            }
            match &replay.fallback {
                None => blockers.push(replay.partial_fallback.as_ref().map_or_else(
                    || match wrapper_display {
                        Some(w) => format!(
                            "the front door does not report its fallbacks through wrapper `{w}`: the wrapper has to start the program it is given and pass its environment on (or src/original.rs changed)"
                        ),
                        None => "the front door does not report its fallbacks (src/original.rs changed?)"
                            .to_string(),
                    },
                    ToString::to_string,
                )),
                Some(f) if f.cases > 0 => {
                    let mut names = f.names.iter().take(10).cloned().collect::<Vec<_>>();
                    if f.names.len() > 10 {
                        names.push(format!("and {} more", f.names.len() - 10));
                    }
                    blockers.push(if library {
                        format!(
                            "{} of {} exports are still only in the original ({}): wire their units",
                            f.cases,
                            f.total,
                            names.join(", ")
                        )
                    } else {
                        format!(
                            "{} of {} cases still fall back to the original ({}): wire units for them",
                            f.cases,
                            f.total,
                            names.join(", ")
                        )
                    });
                }
                Some(_) => {}
            }
        }
    }
    for (unit, dir) in &units {
        let checks = if dir.join(crate::bridge::MANIFEST).exists() {
            gate::gate(dir, &[])?.checks
        } else {
            let mut checks = gate::rust_checks(dir, &dir.join("target"));
            checks.push(gate::ported_check(dir));
            checks
        };
        let failed: Vec<&str> = checks
            .iter()
            .filter(|c| !c.passed)
            .map(|c| c.name)
            .collect();
        if !failed.is_empty() {
            blockers.push(format!(
                "{}: gate fails ({}): run `rust-anything gate {}`",
                unit.crate_name,
                failed.join(", "),
                crate::app::cli_path(dir)
            ));
        }
    }
    // What the original offers that no case exercises, and nobody waived or attested, blocks too.
    // A read error of the decisions or the bindings is a blocker, not a failure.
    blockers.extend(obligation_blockers(&repo, &crate::app::cli_path(opts.repo)));
    if !blockers.is_empty() {
        return Ok(LiftOutcome::refused(
            blockers,
            Vec::new(),
            None,
            wrapper_display.map(str::to_string),
        ));
    }

    let stage = std::env::temp_dir().join(format!(
        "{STAGE_PREFIX}{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let stage_rust = stage.join("rust");
    copy_tree(&app_dir, &stage_rust.join("app"))?;
    if app::cases_dir(&repo).is_dir() {
        copy_tree(&app::cases_dir(&repo), &stage_rust.join("app-cases"))?;
    }
    let mut staged_units = Vec::new();
    for (unit, dir) in &units {
        let rel = dir.strip_prefix(&rust_dir).unwrap_or(dir);
        let staged = stage_rust.join(rel);
        copy_tree(dir, &staged)?;
        strip_unit(&staged)?;
        staged_units.push((unit.clone(), dir.clone(), staged));
    }
    let app_canon = app_dir.canonical().unwrap_or_else(|_| app_dir.clone());
    let mut dep_roots: Vec<PathBuf> = units.iter().map(|(_, dir)| dir.clone()).collect();
    dep_roots.push(app_canon.clone());
    let mut staged_deps = Vec::new();
    for dir in path_dependencies(&dep_roots, &rust_dir) {
        if dir == app_canon {
            continue;
        }
        let rel = dir.strip_prefix(&rust_dir).unwrap_or(&dir);
        let staged = stage_rust.join(rel);
        copy_tree(&dir, &staged)?;
        strip_unit(&staged)?;
        staged_deps.push((dir, staged));
    }
    let stage_app = stage_rust.join("app");
    let crates: BTreeSet<PathBuf> = dep_roots
        .into_iter()
        .chain(staged_deps.iter().map(|(dir, _)| dir.clone()))
        .collect();
    let shared_target =
        stage_workspace_root(&rust_dir, &stage_rust, &crates)?.then(|| stage_rust.join("target"));
    let inputs = stage_repo_inputs(&repo, &rust_dir, &stage, &crates)?;
    // `app replay` starts each case from the `--fresh` snapshot; the trycmd test has to as well.
    let fresh = config.as_ref().is_some_and(|c| !c.fresh.is_empty());
    lift_app(
        &stage_app,
        &mut state,
        &case_bin,
        &skipped,
        reset.as_deref(),
        wrapper_display,
        fresh,
    )?;

    let mut checklist = Vec::new();
    if let Some(target) = &shared_target {
        // Tests in the staged crates start sibling binaries (a daemon for auto-start, a remote
        // helper), which one crate's `cargo test` does not build.
        let built = crate::process::output(
            Command::new("cargo")
                .args(["build", "--quiet", "--workspace", "--manifest-path"])
                .arg(stage_rust.join("Cargo.toml"))
                .env("CARGO_TARGET_DIR", target),
            crate::process::BUILD,
        );
        let (mark, detail) = match built {
            Ok(out) if out.status.success() => (
                Mark::Pass,
                "the staged workspace built once: sibling binaries are there for the crates' tests"
                    .to_string(),
            ),
            Ok(out) => (
                Mark::Fail,
                gate::last_lines(&String::from_utf8_lossy(&out.stderr), 15),
            ),
            Err(error) => (Mark::Fail, format!("{error:#}")),
        };
        checklist.push(Item::new("staged crates", mark, detail));
    }
    if !library {
        let run: Vec<String> = config.as_ref().map(|c| c.run.clone()).unwrap_or_default();
        let mut libraries = Vec::with_capacity(staged_units.len() + staged_deps.len());
        libraries.extend(
            staged_units
                .iter()
                .map(|(_, dir, s)| (s.as_path(), dir.join("target"))),
        );
        libraries.extend(
            staged_deps
                .iter()
                .map(|(dir, s)| (s.as_path(), dir.join("target"))),
        );
        let (failures, warnings) =
            EscapeScan::new(&repo, &run).scan((&stage_app, &target_dir), &libraries);
        for line in &failures {
            checklist.push(Item::new("no original", Mark::Fail, line.clone()));
        }
        for line in &warnings {
            checklist.push(Item::new("no original", Mark::Warn, line.clone()));
        }
        if failures.is_empty() && warnings.is_empty() {
            checklist.push(Item::new(
                "no original",
                Mark::Pass,
                "no process is started, no interpreter is embedded and no path leads into the original in rust/app or the units",
            ));
        }
    }
    let target_of = |dir: &Path| shared_target.clone().unwrap_or_else(|| dir.join("target"));
    for (unit, dir, staged) in &staged_units {
        for check in gate::rust_checks(staged, &target_of(dir)) {
            checklist.push(Item::from_check(&unit.crate_name, check));
        }
    }
    for (dir, staged) in &staged_deps {
        let name = dir
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        for check in gate::rust_checks(staged, &target_of(dir)) {
            checklist.push(Item::from_check(&name, check));
        }
    }
    for check in gate::rust_checks(&stage_app, &target_dir) {
        checklist.push(Item::from_check("rust/app", check));
    }
    let gaps = trycmd_gaps(&repo, config.as_ref());
    checklist.push(Item::new(
        "replay in CI",
        if state.kind != AppKind::Cli
            || key_order
            || !skipped.is_empty()
            || reset.is_some()
            || wrapper_display.is_some()
            || !gaps.is_empty()
        {
            Mark::Warn
        } else {
            Mark::Pass
        },
        replay_in_ci_detail(&ReplayInCi {
            kind: state.kind,
            gaps: &gaps,
            across_count,
            across_lines_tracked: config.as_ref().is_none_or(|c| c.across_lines.is_some()),
            has_reset: reset.is_some(),
            wrapper: wrapper_display,
            has_unordered: !unordered.is_empty(),
            has_renamed: !renamed.is_empty(),
            key_order,
        }),
    ));
    checklist.extend(target_items(&repo, &stage_app, &target_dir));
    let mut sources = vec![stage_app.join("src")];
    sources.extend(staged_units.iter().map(|(_, _, s)| s.join("src")));
    checklist.extend(asset_items(&repo, &sources));

    if library {
        let references = crate::library::original_references(&repo, &state);
        checklist.push(if references.is_empty() {
            Item::new(
                "original package",
                Mark::Pass,
                "nothing in the original names the units' bindings or shadows",
            )
        } else {
            Item::new(
                "original package",
                Mark::Warn,
                format!(
                    "these files use the units' bindings or shadows, which the lift removes; the original stays as reference, so point them back at its own modules: {}",
                    references.join(", ")
                ),
            )
        });
        let unchanged = staged_units.iter().all(|(_, dir, staged)| {
            std::fs::read(dir.join("src/port.rs")).ok()
                == std::fs::read(staged.join("src/port.rs")).ok()
        });
        let built = crate::library::cargo_build_lib(&stage_app, Some(&target_dir));
        let (passed, total) = replay_before.unwrap_or((0, 0));
        checklist.push(Item::new(
            "replay",
            if built.is_ok() && unchanged && passed == total {
                Mark::Pass
            } else {
                Mark::Fail
            },
            match built {
                Err(e) => format!("{e:#}"),
                Ok(()) => format!(
                    "{passed}/{total} recorded cases matched through the bindings before the lift; the lift leaves every port.rs as it was, and the whole API builds as one Rust library"
                ),
            },
        ));
    }
    let built = if library {
        Ok(PathBuf::new())
    } else {
        front_door::cargo_build(&stage_app, Some(&target_dir))
    };
    let replay = match built {
        Ok(_) if library => None,
        Err(e) => {
            checklist.push(Item::new("build", Mark::Fail, format!("{e:#}")));
            None
        }
        Ok(exe) => {
            // The lifted binary has no fallback hook, so nothing it reports can say it did not
            // use the original: replay it with the original's entry point moved away, which a
            // front door that still shells out to it cannot survive. The files the build read go
            // too, so what the binary needs from them it has to hold.
            let run: Vec<String> = config.as_ref().map(|c| c.run.clone()).unwrap_or_default();
            for input in &inputs {
                std::fs::remove_file(input)
                    .with_context(|| format!("removing {}", input.display()))?;
            }
            let hidden =
                HiddenOriginal::hide_for_replay(&repo, &run, wrapper_words, config.as_ref())?;
            let names = hidden.names(&repo);
            let kept = relative_to(&repo, &hidden.kept);
            let build = replay_build(wrapper_words, &exe);
            let replay = app::replay(&ReplayOptions {
                case: None,
                repo: &repo,
                build: Some(&build),
                timeout_secs: None,
                port: None,
            });
            drop(hidden);
            let replay = replay?;
            let answered = replay.fallback.as_ref().map(|f| f.cases);
            checklist.push(Item::new(
                "replay",
                if replay.passed != replay.total
                    || answered.is_some_and(|n| n > 0)
                    || replay.partial_fallback.is_some()
                {
                    Mark::Fail
                } else if names.is_empty() || wrapper_display.is_some() {
                    Mark::Warn
                } else {
                    Mark::Pass
                },
                match &replay.partial_fallback {
                    Some(partial) => partial.to_string(),
                    None => replay_detail(
                        replay.passed,
                        replay.total,
                        &names,
                        &kept,
                        answered,
                        wrapper_display,
                    ),
                },
            ));
            Some(replay)
        }
    };
    let failed: Vec<String> = checklist
        .iter()
        .filter(|i| i.mark == Mark::Fail)
        .map(|i| format!("{}: {}", i.name, i.detail))
        .collect();
    if !failed.is_empty() {
        let mut outcome = LiftOutcome::refused(
            failed,
            checklist,
            Some(stage),
            wrapper_display.map(str::to_string),
        );
        outcome.replay = replay;
        return Ok(outcome);
    }

    let mut syncs = vec![(stage_app, app_dir)];
    syncs.extend(
        staged_units
            .into_iter()
            .map(|(_, dir, staged)| (staged, dir)),
    );
    syncs.extend(staged_deps.into_iter().map(|(dir, staged)| (staged, dir)));
    let mut journal = Journal {
        stage,
        library,
        syncs,
        removed: Vec::new(),
        copied: false,
        replay,
        wrapper: wrapper_display.map(str::to_string),
    };
    journal.save(&repo)?;
    let binary = commit(&repo, &mut journal)?;
    Ok(LiftOutcome {
        lifted: true,
        blockers: Vec::new(),
        checklist,
        units: state.units.iter().map(|u| u.crate_name.clone()).collect(),
        removed: relative_to(&repo, &journal.removed),
        binary,
        replay: journal.replay,
        stage: None,
        wrapper: journal.wrapper,
    })
}

#[cfg(test)]
mod tests {
    /// A lift with nothing to lift must name the step that comes first: `app front-door` needs
    /// the recording, so it is not that step for an app; for a library, which needs no recording,
    /// it is.
    #[test]
    fn a_lift_with_nothing_to_lift_names_the_step_that_comes_first() {
        let repo = crate::app::temp_dir("lift-nothing-to-lift").unwrap();
        let said = |repo: &Path| {
            lift(&LiftOptions {
                repo,
                wrapper: None,
            })
            .err()
            .map(|e| format!("{e:#}"))
            .unwrap_or_else(|| "the lift went ahead".to_string())
        };
        let nothing = front_door::no_recorded_cases(&repo.canonical().unwrap(), &repo);
        // Nothing recorded and no front door: `app front-door` refuses until something is
        // recorded, so a lift that named it would send people to a dead end.
        assert_eq!(said(&repo), nothing);
        // A library needs no recording, so a folder that reads as one keeps the front door as the
        // step, which is what `State::load` says.
        let library_dir = repo.join("mylib");
        std::fs::create_dir_all(&library_dir).unwrap();
        std::fs::write(
            library_dir.join("__init__.py"),
            "def hello(name):\n    return \"hi \" + name\n",
        )
        .unwrap();
        let library = said(&repo);
        assert!(library.contains("app front-door"), "{library}");
        assert_ne!(library, nothing);
        // With a recording in place the front door is genuinely next, and the lift still says so.
        let cases = crate::app::cases_dir(&repo);
        std::fs::create_dir_all(&cases).unwrap();
        std::fs::write(
            cases.join(crate::app::CONFIG_FILE),
            serde_json::to_vec(&crate::app::Config::new("tool")).unwrap(),
        )
        .unwrap();
        let recorded = said(&repo);
        assert!(recorded.contains("app front-door"), "{recorded}");
        assert_ne!(recorded, nothing);
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn re_recording_a_lifted_app_refreshes_its_trycmd_skips() {
        let repo = crate::app::temp_dir("lift-refresh-skips").unwrap();
        let app_dir = repo.join(APP_DIR);
        let cases = repo.join(crate::app::CASES_DIR);
        std::fs::create_dir_all(app_dir.join("tests")).unwrap();
        std::fs::create_dir_all(&cases).unwrap();
        std::fs::write(
            app_dir.join("Cargo.toml"),
            "[package]\nname = \"tool-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        let state = |lifted: bool| {
            format!(
                "{{\"schema\":\"rust-anything/front-door@1\",\"name\":\"tool\",\"commands\":[],\"units\":[],\"lifted\":{lifted},\"kind\":\"cli\"}}\n"
            )
        };
        let test = app_dir.join("tests/app_cases.rs");
        let stale = cases_test_rs("tool", "tool-app", &[], None, false);
        std::fs::write(&test, &stale).unwrap();
        // A case the new recording found unordered, which the test written at lift time runs.
        std::fs::write(
            cases.join(crate::app::CONFIG_FILE),
            r#"{"schema":"s","name":"tool","run":["x"],"unordered":{"listing":["stdout"]}}"#,
        )
        .unwrap();

        std::fs::write(app_dir.join(STATE_FILE), state(false)).unwrap();
        assert_eq!(refresh_cases_test(&repo).unwrap(), None, "not lifted yet");
        assert_eq!(std::fs::read_to_string(&test).unwrap(), stale);

        std::fs::write(app_dir.join(STATE_FILE), state(true)).unwrap();
        assert_eq!(refresh_cases_test(&repo).unwrap(), Some(1));
        let refreshed = std::fs::read_to_string(&test).unwrap();
        assert!(
            refreshed.contains(".skip(\"../app-cases/listing.toml\")"),
            "{refreshed}"
        );
        assert!(
            refreshed.contains("env!(\"CARGO_BIN_EXE_tool-app\")"),
            "{refreshed}"
        );
        let previous = app::Config::load(&repo).unwrap().unwrap();
        let previous_skips = previous_cases_test_skips(&repo, Some(&previous));
        let mut next = previous.clone();
        next.unordered.clear();
        next.unordered
            .insert("changed".into(), vec!["stderr".into()]);
        for case in ["listing", "manual", "changed"] {
            std::fs::write(cases.join(format!("{case}.toml")), "").unwrap();
        }
        // rustfmt collapses register_bin and removes its trailing comma. This is also how
        // tests from older versions look, before app record protected hand edits.
        let manual = refreshed.replace(
            ".case(\"../app-cases/*.toml\")",
            ".case(\"../app-cases/*.toml\").skip(\"../app-cases/manual.toml\")",
        );
        std::fs::write(&test, &manual).unwrap();
        let update = |previous, config, skips: &BTreeSet<String>| {
            update_cases_test(&repo, config, Some(previous), skips)
                .unwrap()
                .unwrap()
                .1
        };
        let note = update(&previous, &next, &previous_skips);
        let merged = std::fs::read_to_string(&test).unwrap();
        assert!(
            merged.contains("manual.toml") && merged.contains("changed.toml"),
            "{merged}"
        );
        assert!(!merged.contains("listing.toml"), "{merged}");
        assert!(note.contains("added trycmd skips: changed.toml"), "{note}");
        assert!(note.contains("kept skips: manual.toml"), "{note}");

        let next_skips = recording_skips(&repo, &next).unwrap();
        let mut noisy_manual = next.clone();
        noisy_manual
            .unordered
            .insert("manual".into(), vec!["stdout".into()]);
        update(&next, &noisy_manual, &next_skips);
        update(
            &noisy_manual,
            &next,
            &recording_skips(&repo, &noisy_manual).unwrap(),
        );
        assert!(
            std::fs::read_to_string(&test)
                .unwrap()
                .contains("manual.toml")
        );
        let mut invalid = next.clone();
        invalid.normalizers.insert("target".into(), "[".into());
        assert_eq!(previous_cases_test_skips(&repo, Some(&invalid)), next_skips);
        let mut reset = next.clone();
        reset.effects =
            Some(serde_json::from_value(serde_json::json!({"db_reset":"reset"})).unwrap());
        assert!(update(&next, &reset, &next_skips).contains("is ignored"));
        let ignored = std::fs::read_to_string(&test).unwrap();
        assert!(
            ignored.contains("#[ignore") && ignored.contains("manual.toml"),
            "{ignored}"
        );
        update(&reset, &next, &next_skips);
        let active = std::fs::read_to_string(&test).unwrap();
        assert!(
            !active.contains("#[ignore") && active.contains("manual.toml"),
            "{active}"
        );
        std::fs::remove_file(cases.join("manual.toml")).unwrap();
        update(&next, &next, &next_skips);
        let refreshed = std::fs::read_to_string(&test).unwrap();
        assert!(!refreshed.contains("manual.toml"), "{refreshed}");

        let legacy_reset =
            cases_test_body("tool", "tool-app", &[], Some(""), &BTreeSet::new(), false);
        std::fs::write(&test, legacy_reset).unwrap();
        assert_eq!(refresh_cases_test(&repo).unwrap(), Some(1));
        let restored = std::fs::read_to_string(&test).unwrap();
        assert!(!restored.contains("#[ignore"), "{restored}");
        assert!(restored.contains("listing.toml"), "{restored}");

        let changed = ".skip(\"../app-cases/changed.toml\")";
        for custom in [
            refreshed.replace(".case(", ".env(\"TZ\", \"UTC\").case("),
            refreshed.replace("app-cases/*.toml", "app-cases/ *.toml"),
            refreshed.replacen(RECORDED_SKIPS, &format!("{RECORDED_SKIPS}?"), 1),
            refreshed.replace(r#"["changed"]"#, r#"["changed","changed"]"#),
            refreshed.replace(changed, &format!("{changed}{changed}")),
            format!("#[cfg(unix)]\n{refreshed}"),
            merged
                .replace(
                    "// Hand-added skip.\n        .skip(",
                    "// Hand-added skip. .skip(",
                )
                .replace(");\n", ")\n;\n"),
        ] {
            std::fs::write(&test, &custom).unwrap();
            let note = update(&next, &previous, &next_skips);
            assert!(
                note.contains("left unchanged") && note.contains("listing.toml"),
                "{note}"
            );
            assert_eq!(std::fs::read_to_string(&test).unwrap(), custom);
        }
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn retry_after_a_failed_refresh_preserves_a_hand_added_skip() {
        let repo = app::temp_dir("lift-retry-skips").unwrap();
        let dir = repo.join(APP_DIR);
        let cases = app::cases_dir(&repo);
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        std::fs::create_dir_all(&cases).unwrap();
        let mut old = app::Config::new("tool");
        old.normalizers.insert("trace".into(), "first\nlast".into());
        std::fs::write(
            cases.join(app::CONFIG_FILE),
            serde_json::to_vec(&old).unwrap(),
        )
        .unwrap();
        std::fs::write(
            dir.join(STATE_FILE),
            r#"{"schema":"s","name":"tool","commands":[],"units":[],"lifted":true}"#,
        )
        .unwrap();
        let test = dir.join(CASES_TEST);
        let manual = "manual".to_string();
        let automatic = "automatic".to_string();
        // Tests written before recording-owned skips had an explicit list.
        let original = cases_test_body(
            "tool",
            "tool-app",
            &[&automatic, &manual],
            None,
            &BTreeSet::new(),
            false,
        );
        std::fs::write(&test, &original).unwrap();
        let mut meta = app::CaseMeta::default();
        for (name, stdout) in [(&automatic, "[..]\n"), (&manual, "stable\n")] {
            std::fs::write(cases.join(format!("{name}.toml")), "bin.name = \"tool\"\n").unwrap();
            std::fs::write(cases.join(format!("{name}.stdout")), stdout).unwrap();
            meta.cases.insert(
                name.clone(),
                app::CaseEntry {
                    digest: app::case_digest(&cases, name),
                    json_layout: false,
                    wild: vec![],
                },
            );
        }
        meta.save(&cases).unwrap();
        let previous = previous_cases_test_skips(&repo, Some(&old));
        assert_eq!(previous, BTreeSet::from([automatic.clone()]));

        // The recorder has already written new stdout when refreshing without Cargo.toml fails.
        std::fs::write(cases.join("manual.stdout"), "[..]\n").unwrap();
        assert!(refresh_record_test(&repo, &old, Some(&old), &previous).is_err());
        assert_eq!(std::fs::read_to_string(&test).unwrap(), original);

        let retry = previous_cases_test_skips(&repo, Some(&old));
        for name in [&automatic, &manual] {
            std::fs::write(cases.join(format!("{name}.stdout")), "stable\n").unwrap();
        }
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"tool-app\"\n").unwrap();
        refresh_record_test(&repo, &old, Some(&old), &retry).unwrap();
        let refreshed = std::fs::read_to_string(&test).unwrap();
        assert!(
            refreshed.contains("manual.toml") && refreshed.contains(MANUAL_SKIP),
            "{refreshed}"
        );
        assert!(!refreshed.contains("automatic.toml"), "{refreshed}");
        // Legacy recordings have no digest to distinguish an unmarked skip from a hand edit.
        std::fs::remove_file(cases.join(app::META_FILE)).unwrap();
        std::fs::write(&test, &original).unwrap();
        std::fs::write(cases.join("manual.stdout"), "[..]\n").unwrap();
        assert!(previous_cases_test_skips(&repo, Some(&old)).is_empty());
        std::fs::remove_dir_all(repo).unwrap();
    }

    #[test]
    fn refreshed_skips_survive_stale_metadata_without_becoming_manual() {
        let repo = app::temp_dir("lift-retry-after-refresh").unwrap();
        let dir = repo.join(APP_DIR);
        let cases = app::cases_dir(&repo);
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        std::fs::create_dir_all(&cases).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"tool-app\"\n").unwrap();
        std::fs::write(
            dir.join(STATE_FILE),
            r#"{"schema":"s","name":"tool","commands":[],"units":[],"lifted":true}"#,
        )
        .unwrap();
        let test = dir.join(CASES_TEST);
        let manual = ".skip(\"../app-cases/manual.toml\")";
        let automatic = ".skip(\"../app-cases/automatic.toml\")";
        let copied = ".skip(\"../app-cases/copied.toml\")";
        let original = cases_test_rs("tool", "tool-app", &[], None, false);
        let glob = ".case(\"../app-cases/*.toml\")";
        std::fs::write(&test, original.replace(glob, &format!("{glob}{manual}"))).unwrap();
        let mut config = app::Config::new("tool");
        config
            .normalizers
            .insert("trace".into(), "first\nlast".into());
        for name in ["manual", "automatic", "copied"] {
            std::fs::write(cases.join(format!("{name}.toml")), "bin.name = \"tool\"\n").unwrap();
        }
        std::fs::write(cases.join("automatic.stdout"), "stable\n").unwrap();
        let mut meta = app::CaseMeta::default();
        meta.cases.insert(
            "automatic".into(),
            app::CaseEntry {
                digest: app::case_digest(&cases, "automatic"),
                json_layout: false,
                wild: vec![],
            },
        );
        meta.save(&cases).unwrap();
        std::fs::write(
            cases.join(app::CONFIG_FILE),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        for direct in [false, true] {
            let previous = previous_cases_test_skips(&repo, Some(&config));
            std::fs::write(cases.join("automatic.stdout"), "[..]\n").unwrap();
            refresh_record_test(&repo, &config, Some(&config), &previous).unwrap();
            let refreshed = std::fs::read_to_string(&test).unwrap();
            assert!(refreshed.contains(automatic), "{refreshed}");
            assert!(refreshed.contains(manual), "{refreshed}");
            // Snapshot or metadata publication failed after the test was refreshed. On a retry
            // the sidecar still describes the old stable stdout. A copied skip is a hand edit.
            if direct {
                std::fs::write(
                    &test,
                    refreshed.replace(automatic, &format!("{automatic}{copied}")),
                )
                .unwrap();
            }
            let previous = previous_cases_test_skips(&repo, Some(&config));
            std::fs::write(cases.join("automatic.stdout"), "stable\n").unwrap();
            if direct {
                refresh_cases_test(&repo).unwrap();
            } else {
                refresh_record_test(&repo, &config, Some(&config), &previous).unwrap();
            }
            let retried = std::fs::read_to_string(&test).unwrap();
            assert!(!retried.contains(automatic), "{retried}");
            assert!(retried.contains(manual), "{retried}");
            if direct {
                assert!(retried.contains(copied), "{retried}");
            }
        }
        std::fs::remove_dir_all(repo).unwrap();
    }

    #[test]
    fn a_recording_that_resets_state_gets_an_ignored_cases_test() {
        let slow = "slow".to_string();
        let plain = cases_test_rs("tool", "tool-app", &[&slow], None, false);
        assert!(plain.contains("trycmd::TestCases::new()"), "{plain}");
        assert!(
            plain.contains(".skip(\"../app-cases/slow.toml\")"),
            "{plain}"
        );
        assert!(!plain.contains("#[ignore"), "{plain}");
        // trycmd has no hook to run the reset command, so no case could pass: the test stays,
        // ignored, and names where the cases run.
        let reset = cases_test_rs("tool", "tool-app", &[], Some("sh fixtures/setup.sh"), false);
        assert!(reset.contains("#[ignore ="), "{reset}");
        assert!(reset.contains("rust-anything app replay"), "{reset}");
        assert!(!reset.contains("trycmd::TestCases"), "{reset}");
    }

    #[test]
    fn key_order_skips_only_cases_reformatted_for_replay() {
        let repo = app::temp_dir("lift-json-layout").unwrap();
        let cases = app::cases_dir(&repo);
        std::fs::create_dir_all(&cases).unwrap();
        let mut config = app::Config::new("tool");
        config.normalize.push("key-order".into());
        config.recorded = vec!["clock".into(), "plain".into()];
        for name in &config.recorded {
            std::fs::write(cases.join(format!("{name}.toml")), "bin.name = \"tool\"\n").unwrap();
        }
        std::fs::write(cases.join("clock.stdout"), "{\n  \"time\": [..]\n}\n").unwrap();
        std::fs::write(cases.join("plain.stdout"), "time=[..]\n").unwrap();
        let meta = serde_json::json!({"schema": "rust-anything-cases/1", "cases": {
            "clock": {"wild": ["stdout"], "digest": app::case_digest(&cases, "clock"), "json_layout": true},
            "plain": {"wild": ["stdout"], "digest": app::case_digest(&cases, "plain")}
        }});
        std::fs::write(cases.join(app::META_FILE), meta.to_string()).unwrap();
        assert_eq!(
            recording_skips(&repo, &config).unwrap(),
            BTreeSet::from(["clock".into()])
        );
        std::fs::write(cases.join("clock.stdout"), "edited").unwrap();
        assert!(recording_skips(&repo, &config).unwrap().is_empty());
        std::fs::remove_dir_all(repo).unwrap();
    }

    #[test]
    fn cases_a_normalizer_rewrote_across_lines_stay_out_of_trycmd() {
        let repo = crate::app::temp_dir("lift-across").unwrap();
        let cases = crate::app::cases_dir(&repo);
        std::fs::create_dir_all(&cases).unwrap();
        for (file, text) in [
            ("crash.toml", "bin.name = \"tool\"\n"),
            ("crash.stderr", "[..]ValueError: bad\n"),
            ("plain.toml", "bin.name = \"tool\"\n"),
            ("plain.stdout", "42\n"),
        ] {
            std::fs::write(cases.join(file), text).unwrap();
        }
        let config: crate::app::Config = serde_json::from_value(serde_json::json!({
            "schema": crate::app::SCHEMA,
            "name": "tool",
            "run": ["python3", "tool.py"],
            "normalizers": {"traceback": "Traceback \\(most recent call last\\):\n(?:  [^\n]*\n)*"},
        }))
        .unwrap();
        let across = crate::app::cases_normalized_across_lines(&repo, &config);
        std::fs::remove_dir_all(&repo).unwrap();
        let slow = "slow".to_string();
        let skipped = super::trycmd_skips(&[&slow], &[], &across);
        let test = cases_test_rs("tool", "tool-app", &skipped, None, false);
        assert!(
            test.contains(".skip(\"../app-cases/crash.toml\")"),
            "{test}"
        );
        assert!(test.contains(".skip(\"../app-cases/slow.toml\")"), "{test}");
        assert!(!test.contains("plain.toml"), "{test}");
    }

    #[test]
    fn a_read_of_a_system_path_is_not_an_asset() {
        let base =
            std::env::temp_dir().join(format!("rust-anything-assets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let src = base.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("main.rs"),
            "fn main() {\n    let _ = std::fs::read_to_string(\"/proc/self/status\");\n    \
             let _ = std::fs::read_to_string(\"/etc/hostname\");\n    \
             let _ = std::fs::read_to_string(\"templates/page.html\");\n}\n",
        )
        .unwrap();
        let items = asset_items(&base, &[src]);
        let warned: Vec<&str> = items.iter().map(|i| i.detail.as_str()).collect();
        // Only the file next to the app is an asset: the host's files are not shipped.
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(warned[0].contains("templates/page.html"), "{warned:?}");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn stripped_lib_rs_lists_modules_as_rustfmt_orders_them() {
        assert_eq!(
            super::stripped_lib_rs(&["utf16".into(), "js".into()]),
            "pub mod js;\npub mod port;\npub mod utf16;\n"
        );
    }

    #[test]
    fn path_dependencies_are_found_transitively_under_rust() {
        let root = crate::app::temp_dir("lift-deps").unwrap();
        let rust = root.join("rust");
        let write = |name: &str, deps: &str| {
            let dir = rust.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("Cargo.toml"),
                format!("[package]\nname = \"{name}\"\n\n[dependencies]\n{deps}"),
            )
            .unwrap();
        };
        std::fs::create_dir_all(root.join("outside")).unwrap();
        write(
            "unit-rs",
            "shared = { path = \"../shared\" }\nother = { path = \"../../outside\" }\nserde = \"1\"\n",
        );
        write("shared", "leaf = { path = \"../leaf\" }\n");
        write("leaf", "");
        let rust = rust.canonical().unwrap();
        let found = super::path_dependencies(&[rust.join("unit-rs")], &rust);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, [rust.join("leaf"), rust.join("shared")]);
    }

    /// `bridge` writes a wrapper into `php/`, `cs/`, `ps/` or `swift/` for those languages, as
    /// it writes `go/`, `ruby/` and `java/` for theirs. Lifting the crate makes it a plain
    /// library: none of those generated wrappers may stay beside the port it no longer calls.
    #[test]
    fn strip_unit_removes_all_the_wrappers_bridge_generates() {
        let scratch = crate::harness::Scratch(crate::app::temp_dir("lift-strip-wrappers").unwrap());
        let dir = scratch.path().join("text-rs");
        write(
            &dir,
            "Cargo.toml",
            "[package]\nname = \"text-rs\"\nversion = \"0.1.0\"\n\n[lib]\ncrate-type = [\"cdylib\"]\n",
        );
        write(&dir, "rust-anything.json", "{}\n");
        write(&dir, "src/lib.rs", "pub mod port;\n");
        write(
            &dir,
            "src/port.rs",
            "pub fn len(s: &str) -> usize { s.len() }\n",
        );
        for path in [
            "php/text_rs.php",
            "cs/TextRs.cs",
            "ps/text_rs.ps1",
            "swift/TextRs.swift",
            "swift/TextRsNative/module.modulemap",
        ] {
            write(&dir, path, "// generated wrapper\n");
        }
        strip_unit(&dir).unwrap();
        for wrapper in ["php", "cs", "ps", "swift"] {
            assert!(
                !dir.join(wrapper).exists(),
                "{wrapper}/ is a wrapper bridge generated and is still in the lifted crate"
            );
        }
        assert!(dir.join("src/port.rs").is_file());
    }

    use super::*;

    fn crate_with(tag: &str, glue: &str, deps: &str) -> (PathBuf, PathBuf) {
        let root = crate::app::temp_dir(tag).unwrap();
        let dir = root.join("rust/app");
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            format!("[package]\nname = \"app\"\nedition = \"2024\"\n\n[dependencies]\n{deps}"),
        )
        .unwrap();
        std::fs::write(dir.join("src/lib.rs"), glue).unwrap();
        (root, dir)
    }

    #[test]
    fn a_glue_that_runs_the_original_is_not_pure() {
        let repo_dir = crate::app::temp_dir("lift-scan-repo").unwrap();
        std::fs::write(repo_dir.join("tcli.py"), "").unwrap();
        let repo = repo_dir.as_path();
        let inside = format!("fn f() {{ let _ = \"{}/data\"; }}", repo.display());
        let run = vec!["python3".to_string(), "tcli.py".to_string()];
        for (glue, what) in [
            (
                "fn f() { std::process::Command::new(\"python3\").arg(\"x\").status(); }",
                "starts `python3`",
            ),
            (
                "fn f(p: &str) { Command::new(p).status(); }\nuse std::process::Command;",
                "not a string literal",
            ),
            (
                "use std::process::Command;\nfn f() {\n    Command::new(\n        \"node\",\n    );\n}",
                "starts `node`",
            ),
            (
                "use std::process::{Child, Command}; fn f(p: &str) { let make = Command::new::<&str>; make(p); }",
                "not a string literal",
            ),
            (&inside, "builds a path into the repository"),
            (
                "fn f() { let _ = \"tcli.py\"; }",
                "names the original's entry point",
            ),
            (
                "fn f() { crate::original::run(); }",
                "still calls `original::`",
            ),
        ] {
            let (root, dir) = crate_with("lift-scan", glue, "");
            let (failures, _) = EscapeScan::new(repo, &run).scan((&dir, &dir.join("target")), &[]);
            std::fs::remove_dir_all(&root).unwrap();
            assert!(
                failures.iter().any(|f| f.contains(what)),
                "{glue}: {failures:?}"
            );
        }
        std::fs::remove_dir_all(&repo_dir).unwrap();
        let repo = Path::new("/nowhere/repo");
        // An embedded interpreter is refused through the manifest alone.
        let (root, dir) = crate_with("lift-scan-dep", "", "pyo3 = \"0.22\"\n");
        let (failures, _) = EscapeScan::new(repo, &run).scan((&dir, &dir.join("target")), &[]);
        std::fs::remove_dir_all(&root).unwrap();
        assert!(failures.iter().any(|f| f.contains("pyo3")), "{failures:?}");
    }

    #[test]
    fn the_stage_keeps_the_workspace_and_the_repository_inputs_the_crates_read() {
        use std::fs;
        let scratch = crate::harness::Scratch(crate::app::temp_dir("lift-stage").unwrap());
        let base = scratch.path().canonical().unwrap();
        let repo = base.join("repo");
        let rust = repo.join("rust");
        let stage = base.join("stage");
        let stage_rust = stage.join("rust");
        for dir in [
            rust.join("a/src"),
            rust.join("b/src"),
            stage_rust.clone(),
            repo.join("protocol"),
            repo.join("skill"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(
            rust.join("Cargo.toml"),
            "[workspace]\nresolver = \"2\"\nmembers = [\"a\", \"b\", \"unrelated\"]\n\
             default-members = [\"a\"]\n\n[workspace.package]\nversion = \"1.0.0\"\nedition = \"2021\"\n\n\
             [workspace.lints.clippy]\ndoc_lazy_continuation = \"allow\"\n",
        )
        .unwrap();
        fs::write(rust.join("Cargo.lock"), "version = 4\n").unwrap();
        fs::write(
            rust.join("a/Cargo.toml"),
            "[package]\nname = \"a\"\nversion.workspace = true\n",
        )
        .unwrap();
        fs::write(
            rust.join("a/src/lib.rs"),
            r#"const C: &str = include_str!("../../../protocol/a.json");"#,
        )
        .unwrap();
        fs::write(rust.join("b/Cargo.toml"), "[package]\nname = \"b\"\n").unwrap();
        fs::write(rust.join("b/src/lib.rs"), "pub fn b() {}\n").unwrap();
        fs::write(rust.join("b/build.rs"), r#"fn main() { let _ = "skill"; }"#).unwrap();
        fs::write(repo.join("protocol/a.json"), "{}").unwrap();
        fs::write(repo.join("skill/SKILL.md"), "# skill\n").unwrap();

        let crates = BTreeSet::from([rust.join("a"), rust.join("b")]);
        assert!(super::stage_workspace_root(&rust, &stage_rust, &crates).unwrap());
        let staged: DocumentMut = fs::read_to_string(stage_rust.join("Cargo.toml"))
            .unwrap()
            .parse()
            .unwrap();
        let workspace = staged.get("workspace").unwrap();
        let members: Vec<_> = workspace["members"]
            .as_array()
            .unwrap()
            .iter()
            .map(|member| member.as_str())
            .collect();
        assert_eq!(members, [Some("a"), Some("b")]);
        assert!(workspace.get("default-members").is_none());
        assert_eq!(workspace["package"]["version"].as_str(), Some("1.0.0"));
        assert_eq!(
            workspace["lints"]["clippy"]["doc_lazy_continuation"].as_str(),
            Some("allow")
        );
        assert!(stage_rust.join("Cargo.lock").is_file());

        let copies = super::stage_repo_inputs(&repo, &rust, &stage, &crates).unwrap();
        assert_eq!(
            copies,
            [stage.join("protocol/a.json"), stage.join("skill/SKILL.md")]
        );
        assert_eq!(
            fs::read_to_string(stage.join("protocol/a.json")).unwrap(),
            "{}"
        );
        assert_eq!(
            fs::read_to_string(stage.join("skill/SKILL.md")).unwrap(),
            "# skill\n"
        );
    }

    #[test]
    fn the_stage_gets_a_workspace_root_only_for_the_crates_that_inherit_from_it() {
        use std::fs;
        let scratch = crate::harness::Scratch(crate::app::temp_dir("lift-stage-root").unwrap());
        let base = scratch.path().canonical().unwrap();
        let rust = base.join("repo/rust");
        let stage_rust = base.join("stage/rust");
        fs::create_dir_all(&stage_rust).unwrap();
        fs::create_dir_all(&rust).unwrap();
        fs::write(
            rust.join("Cargo.toml"),
            "[package]\nname = \"root\"\nversion = \"0.1.0\"\n\n\
             [workspace]\nmembers = [\"*\"]\nresolver = \"2\"\n\n\
             [workspace.package]\nversion = \"1.0.0\"\n\n[profile.dev]\ndebug = 0\n",
        )
        .unwrap();
        let mut crates = BTreeSet::new();
        let mut add = |name: &str, manifest: &str| {
            let dir = rust.join(name);
            fs::create_dir_all(dir.join("src")).unwrap();
            fs::write(dir.join("src/lib.rs"), "").unwrap();
            let package = name.rsplit('/').next().unwrap();
            fs::write(
                dir.join("Cargo.toml"),
                format!("[package]\nname = \"{package}\"\n{manifest}"),
            )
            .unwrap();
            copy_tree(&dir, &stage_rust.join(name)).unwrap();
            crates.insert(dir);
            super::stage_workspace_root(&rust, &stage_rust, &crates).unwrap()
        };
        assert!(!add("app", "version = \"0.1.0\"\n\n[workspace]\n"));
        assert!(!add("app/helper", "version = \"0.1.0\"\n"));
        assert!(!add(
            "own",
            "version.workspace = true\n\n[workspace]\npackage.version = \"0.1.0\"\n"
        ));
        assert!(!add("plain", "version = \"0.1.0\"\n"));
        assert!(!stage_rust.join("Cargo.toml").exists());
        assert!(add("heir", "version.workspace = true\n"));
        let staged = super::manifest(&stage_rust).unwrap();
        let members = staged["workspace"]["members"].as_array().unwrap();
        assert_eq!(
            members.iter().map(|m| m.as_str()).collect::<Vec<_>>(),
            [Some("heir"), Some("plain")]
        );
        assert!(!staged.contains_key("package") && staged.contains_key("profile"));
        for name in ["app", "own", "plain", "heir"] {
            let out = Command::new("cargo")
                .args(["metadata", "--no-deps", "--offline", "--format-version=1"])
                .arg("--manifest-path")
                .arg(stage_rust.join(name).join("Cargo.toml"))
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }

    #[test]
    fn the_stage_never_holds_the_original() {
        use std::fs;
        let scratch = crate::harness::Scratch(crate::app::temp_dir("lift-stage-data").unwrap());
        let base = scratch.path().canonical().unwrap();
        let repo = base.join("repo");
        let write = |path: &str, text: &str| {
            let path = repo.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        for file in [
            "src/cli.js",
            "src/table.json",
            "bin/tcli",
            "target/built.json",
            "node_modules/dep/package.json",
            ".env.local",
            "rust/app-cases/case.json",
        ] {
            write(file, "{}");
        }
        write("rust/app/src/main.rs", "fn main() {}");
        write(
            "rust/unit/src/lib.rs",
            r#"const A: &str = include_str!("../../../src/cli.js");"#,
        );
        write(
            "rust/unit/build.rs",
            r#"const READ: [&str; 8] = ["src", "bin", "target", "node_modules", ".env.local", "rust", "..", "/"];"#,
        );
        let rust = repo.join("rust");
        let crates = BTreeSet::from([rust.join("app"), rust.join("unit")]);
        let stage = base.join("stage");
        let copies = super::stage_repo_inputs(&repo, &rust, &stage, &crates).unwrap();
        assert_eq!(copies, [stage.join("src/table.json")]);
        assert_eq!(files_under(&stage), copies);
    }

    #[test]
    fn a_program_bound_from_current_exe_is_a_self_spawn() {
        let repo = Path::new("/nowhere/repo");
        let (root, dir) = crate_with(
            "lift-scan-self",
            "use std::process::Command;\nfn f() {\n    let exe = std::env::current_exe().unwrap();\n    let _ = Command::new(&exe).status();\n    let _ = Command::new(exe).status();\n}",
            "",
        );
        let (failures, warnings) =
            EscapeScan::new(repo, &[]).scan((&dir, &dir.join("target")), &[]);
        std::fs::remove_dir_all(&root).unwrap();
        assert!(failures.is_empty(), "{failures:?}");
        assert!(
            warnings.iter().any(|w| w.contains("starts itself")),
            "{warnings:?}"
        );
        // A program passed in as a parameter, or chosen by an `if` that merely mentions a self
        // local, is not read directly from `current_exe`: it stays unknown and still blocks.
        for (tag, source) in [
            (
                "lift-scan-self-param",
                "use std::process::Command;\nfn f(p: &str) { Command::new(p).status(); }\nfn g() { let _ = std::env::current_exe(); }",
            ),
            (
                "lift-scan-self-branch",
                "use std::process::Command;\nfn f(p: &str) {\n    let exe = std::env::current_exe().unwrap();\n    let q = if p.is_empty() { exe } else { std::path::PathBuf::from(p) };\n    Command::new(q).status();\n}",
            ),
        ] {
            let (root, dir) = crate_with(tag, source, "");
            let (failures, _) = EscapeScan::new(repo, &[]).scan((&dir, &dir.join("target")), &[]);
            std::fs::remove_dir_all(&root).unwrap();
            assert!(
                failures.iter().any(|f| f.contains("not a string literal")),
                "{tag}: {failures:?}"
            );
        }
        // A local bound from an expression naming a binary the lift ships (`app.exe` here) is a
        // product entry point, not the original.
        let (root, dir) = crate_with(
            "lift-scan-product",
            "use std::process::Command;\nfn f() {\n    let app = std::path::Path::new(\"app.exe\");\n    let _ = Command::new(app).status();\n}",
            "",
        );
        std::fs::write(dir.join("src/main.rs"), "fn main() {}").unwrap();
        let (failures, warnings) =
            EscapeScan::new(repo, &[]).scan((&dir, &dir.join("target")), &[]);
        std::fs::remove_dir_all(&root).unwrap();
        assert!(failures.is_empty(), "{failures:?}");
        assert!(
            warnings.iter().any(|w| w.contains("product entry point")),
            "{warnings:?}"
        );
    }

    #[test]
    fn a_program_is_known_only_when_it_is_the_running_binary_or_one_the_lift_ships() {
        let itself = "starts itself";
        let ships = "starts a binary the lifted app ships";
        let refused = "spawns a process whose program is not a string literal";
        let original = "starts `node`, the original's interpreter or program";
        let installed = "starts the process `git`";
        let user = "starts the program its user names on the command line";
        let cases = [
            (
                itself,
                r#"fn f() { let exe = env::current_exe().unwrap(); Command::new(&exe); }"#,
            ),
            (
                itself,
                r#"fn f() { let Ok(exe) = env::current_exe() else { return }; Command::new(exe.as_path()); }"#,
            ),
            (
                itself,
                r#"use std::env::current_exe; fn f() { Command::new(current_exe().unwrap()); }"#,
            ),
            (
                ships,
                r#"fn f(dir: &Path) { let bridge = dir.join("bridge.exe"); Command::new(&bridge); }"#,
            ),
            (
                ships,
                r#"fn f() { Command::new(env::current_exe().unwrap().with_file_name("bridge")); }"#,
            ),
            (
                original,
                r#"fn f() { let exe = env::current_exe().unwrap().with_file_name("node"); Command::new(exe); }"#,
            ),
            (
                refused,
                r#"fn f() { let exe = ["bridge", "/usr/bin/node"][1]; Command::new(exe); }"#,
            ),
            (
                original,
                r#"fn f(dir: &Path) { let node = dir.join("node"); Command::new(node); }"#,
            ),
            (
                "starts `tcli`, the original's interpreter or program",
                r#"fn f(dir: &Path) { let tcli = dir.join("tcli"); Command::new(tcli); }"#,
            ),
            (
                installed,
                r#"fn f(dir: &Path) { let git = dir.join("git"); Command::new(git); }"#,
            ),
            (
                installed,
                r#"fn f(all: &std::ffi::OsStr, me: &Path) -> Option<()> { let path = env::split_paths(all).map(|dir| dir.join("git")).find(|path| path != me)?; Command::new(path); None }"#,
            ),
            (
                original,
                r#"fn f(all: &std::ffi::OsStr) -> Option<()> { let path = env::split_paths(all).map(|dir| dir.join("node")).find(|path| path.is_file())?; Command::new(path); None }"#,
            ),
            (
                refused,
                r#"fn f(dir: &Path, name: &str) { let exe = dir.join(name); Command::new(exe); }"#,
            ),
            (
                refused,
                r#"fn f(dir: &Path) { let mut exe = dir.join("git"); exe.set_file_name("node"); Command::new(exe); }"#,
            ),
            (
                refused,
                r#"fn f(all: Vec<PathBuf>) { let exe = env::current_exe().unwrap(); let other = all.into_iter().map(|exe| exe).next().unwrap(); Command::new(other); drop(exe); }"#,
            ),
            (
                refused,
                r#"fn f() { let part = Path::new("/usr/node/git").iter().nth(2).unwrap(); Command::new(part); }"#,
            ),
            (
                user,
                r#"fn f() -> Option<()> { let mut words = env::args_os().skip(2); Command::new(words.next()?).args(words); None }"#,
            ),
            (
                user,
                r#"fn f() { let words: Vec<String> = env::args().skip(1).collect(); Command::new(&words[0]).args(&words[1..]); }"#,
            ),
            (
                user,
                r#"use std::env::args_os; fn f() { let Some(program) = args_os().nth(1) else { return }; Command::new(program); }"#,
            ),
            (
                user,
                r#"fn f(dir: &Path) { let name = env::args().nth(1).unwrap(); Command::new(dir.join(name)); }"#,
            ),
            (
                refused,
                r#"fn f() { let mut program = env::args().nth(1).unwrap(); program = "node".into(); Command::new(program); }"#,
            ),
            (
                refused,
                r#"fn f() { let mut words: Vec<String> = env::args().collect(); words[1] = "node".into(); Command::new(&words[1]); }"#,
            ),
            (
                refused,
                r#"fn f() { let mut words = env::args().peekable(); *words.peek_mut().unwrap() = "node".into(); Command::new(words.next().unwrap()); }"#,
            ),
            (
                refused,
                r#"fn f() { let program = env::args().nth(1).unwrap_or_else(|| "node".into()); Command::new(program); }"#,
            ),
            (
                original,
                r#"fn f() { let program = env::args().map(|_| "node".to_string()).next().unwrap(); Command::new(program); }"#,
            ),
            (
                refused,
                r#"fn args() -> std::vec::IntoIter<String> { vec!["-v".to_string(), "node".to_string()].into_iter() } fn f() { let mut words = args().skip(1); Command::new(words.next().unwrap()); }"#,
            ),
            (
                refused,
                r#"fn f() { let exe = env::current_exe().unwrap(); let part = exe.iter().nth(1).unwrap(); Command::new(part); }"#,
            ),
            (
                refused,
                r#"fn f(p: &Path) { let exe = env::current_exe().unwrap(); { let exe = p; Command::new(exe); } drop(exe); }"#,
            ),
            (
                refused,
                r#"fn f() { let mut exe = env::current_exe().unwrap(); exe.set_file_name("node"); Command::new(exe); }"#,
            ),
            (
                refused,
                r#"fn f() { let exe = &mut env::current_exe().unwrap(); exe.set_file_name("node"); Command::new(exe); }"#,
            ),
            (
                refused,
                r#"fn f(all: &[PathBuf]) { let exe = env::current_exe().unwrap(); for exe in all { Command::new(exe); } drop(exe); }"#,
            ),
            (
                refused,
                r#"fn f(all: &[PathBuf]) { let exe = env::current_exe().unwrap(); all.iter().for_each(|exe| { Command::new(exe); }); drop(exe); }"#,
            ),
            (
                refused,
                r#"fn f() { let exe = env::current_exe().unwrap(); fn g(exe: &Path) { Command::new(exe); } g(&exe); }"#,
            ),
            (
                refused,
                r#"fn f() { let exe = env::current_exe().unwrap_or_else(|_| "node".into()); Command::new(exe); }"#,
            ),
            (
                refused,
                r#"fn current_exe() -> PathBuf { "node".into() } fn f() { let exe = current_exe(); Command::new(exe); }"#,
            ),
            (
                refused,
                r#"macro_rules! start { ($exe:expr) => {{ let exe = env::current_exe().unwrap(); Command::new($exe).arg(exe); }}; } fn f(p: &Path) { start!(p); }"#,
            ),
        ];
        let mut source = "use std::{env, path::{Path, PathBuf}, process::Command};\n".to_string();
        for (n, (_, code)) in cases.iter().enumerate() {
            source += &format!("mod case{n} {{ use super::*; {code} }}\n");
        }
        let bins = ["bridge", "node", "tcli"]
            .map(|name| format!("[[bin]]\nname = \"{name}\"\npath = \"src/bin.rs\"\n"))
            .concat();
        let (root, dir) = crate_with("lift-scan-known", &source, &bins);
        std::fs::write(dir.join("src/bin.rs"), "fn main() {}").unwrap();
        let run = ["python3".to_string(), "tcli.py".to_string()];
        let (failures, warnings) =
            EscapeScan::new(&root, &run).scan((&dir, &dir.join("target")), &[]);
        std::fs::remove_dir_all(&root).unwrap();
        let said = [failures, warnings].concat();
        let wrong: Vec<_> = cases
            .iter()
            .enumerate()
            .filter(|(n, (verdict, _))| {
                let expected = format!("lib.rs:{}: {verdict}", n + 2);
                !said.iter().any(|line| line.contains(&expected))
            })
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?} {said:#?}");
        assert_eq!(said.len(), cases.len(), "{said:#?}");
    }

    #[cfg(unix)]
    #[test]
    fn process_group_setup_and_test_fixtures_are_not_runtime_escapes() {
        let source = r#"
            use std::os::unix::process::CommandExt;
            use std::process::Command;

            fn run() { Command::new("git").process_group(0).status(); }
            #[cfg(test)]
            mod tests {
                fn fixture() { Command::new("/bin/sh").arg("fixture.py").status(); }
            }
        "#;
        let (root, dir) = crate_with("lift-scan-groups", source, "");
        let run = vec!["python3".into()];
        let scan = EscapeScan::new(&root, &run);
        let (failures, warnings) = scan.scan((&dir, &dir.join("target")), &[]);
        assert!(failures.is_empty(), "{failures:?}");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("`git`"));
        for (program, diagnostic) in [
            ("\"/bin/sh\"", "starts `/bin/sh`"),
            ("\"python3\"", "starts `python3`"),
            ("var", "not a string literal"),
        ] {
            let runtime =
                format!("{source}\nfn real(var: &str) {{ Command::new({program}).status(); }}");
            std::fs::write(dir.join("src/lib.rs"), runtime).unwrap();
            let (failures, _) = scan.scan((&dir, &dir.join("target")), &[]);
            assert!(
                failures.iter().any(|f| f.contains(diagnostic)),
                "{failures:?}"
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn trait_exec_on_a_caller_supplied_command_blocks_lift() {
        for (import, call) in [
            ("CommandExt as UnixCommandExt", "UnixCommandExt::exec"),
            ("CommandExt", "<_ as CommandExt>::exec"),
            ("{CommandExt as Ext}", "<p::Command as Ext>::exec"),
        ] {
            let source = format!(
                "use std::process as p;\nuse std::os::unix::process::{import};\n\
                 fn replace(cmd: &mut p::Command) {{ {call}(cmd); }}"
            );
            let (failures, _) = scan_exec_fixture(&source);
            assert!(
                failures.iter().any(|f| f.contains("not a string literal")),
                "{call}: {failures:?}"
            );
        }
    }

    fn scan_exec_fixture(source: &str) -> (Vec<String>, Vec<String>) {
        let (root, dir) = crate_with("lift-scan-exec", source, "");
        let run = vec!["python3".into()];
        let result = EscapeScan::new(&root, &run).scan((&dir, &dir.join("target")), &[]);
        std::fs::remove_dir_all(root).unwrap();
        result
    }

    #[cfg(unix)]
    #[test]
    fn unix_trait_aliases_do_not_leak_into_other_scopes() {
        let source = r#"
            mod setup { use std::os::unix::process::CommandExt as Ext; }
            mod other {
                struct Ext;
                impl Ext { fn exec() {} }
                fn run() { Ext::exec(); }
            }
            mod other_trait { pub struct CommandExt; impl CommandExt { pub fn exec() {} } }
            fn setup() { use std::os::unix::process::CommandExt as Local; }
            fn unrelated() {
                use crate::other_trait::CommandExt as Local;
                Local::exec();
            }
        "#;
        let (failures, warnings) = scan_exec_fixture(source);
        assert!(
            failures.is_empty() && warnings.is_empty(),
            "{failures:?} {warnings:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn trait_exec_classifies_only_its_argument_across_lines() {
        let source = r#"
            use std::os::unix::process::CommandExt;
            use std::process::Command;
            fn run() {
                CommandExt::exec(
                    &mut Command::new("git"),
                );
            }
        "#;
        let (failures, warnings) = scan_exec_fixture(source);
        assert!(failures.is_empty(), "{failures:?}");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("`git`"));
        let (failures, _) = scan_exec_fixture(&source.replace("\"git\"", "\"python3\""));
        assert!(failures.iter().any(|f| f.contains("starts `python3`")));
    }

    #[test]
    fn unrelated_command_ext_names_are_not_process_evidence() {
        for source in [
            "struct CommandExt; impl CommandExt { fn exec() {} } fn run() { CommandExt::exec(); }",
            "mod tools { pub struct CommandExt; impl CommandExt { pub fn exec() {} } } use crate::tools::CommandExt; fn run() { CommandExt::exec(); }",
            "mod tools { pub struct CommandExt; impl CommandExt { pub fn exec() {} } } use crate::tools as unix; use unix::CommandExt as Ext; fn run() { Ext::exec(); }",
        ] {
            let (failures, warnings) = scan_exec_fixture(source);
            assert!(
                failures.is_empty() && warnings.is_empty(),
                "{source}: {failures:?} {warnings:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn unix_process_module_aliases_preserve_exec_evidence() {
        for imports in [
            "use std::os::unix::process as unix; use unix::CommandExt as Ext;",
            "use unix::CommandExt as Ext; use std::os::unix::{process as unix};",
            "use std::os::unix::process as unix; use unix::{CommandExt as Ext};",
        ] {
            let source = format!(
                "use std::process as p; {imports} fn run(c: &mut p::Command) {{ Ext::exec(c); }}"
            );
            let (failures, _) = scan_exec_fixture(&source);
            assert!(
                failures.iter().any(|f| f.contains("not a string literal")),
                "{source}: {failures:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn only_invoked_macros_contribute_unix_exec_evidence() {
        let source = r#"
            use std::os::unix::process::CommandExt as Ext;
            use std::process as p;
            macro_rules! replace { ($cmd:expr) => { Ext::exec($cmd) }; }
            macro_rules! wrapper { ($cmd:expr) => { replace!($cmd) }; }
            macro_rules! unused { () => { std::process::Command::new("python3").status() }; }
        "#;
        let (failures, warnings) = scan_exec_fixture(source);
        assert!(
            failures.is_empty() && warnings.is_empty(),
            "{failures:?} {warnings:?}"
        );
        for name in ["replace", "wrapper"] {
            let invoked = format!("{source} fn run(c: &mut p::Command) {{ {name}!(c); }}");
            let (failures, _) = scan_exec_fixture(&invoked);
            assert!(
                failures.iter().any(|f| f.contains("not a string literal")),
                "{name}: {failures:?}"
            );
        }
    }

    #[test]
    fn unused_macro_filter_only_affects_process_checks() {
        let source = r#"macro_rules! unused { () => {{
            original::run();
            env!("RUST_ANYTHING_REPO");
            std::process::Command::new("python3").status();
        }}; }"#;
        let (failures, _) = scan_exec_fixture(source);
        assert!(
            failures
                .iter()
                .any(|s| s.contains("still calls `original::`")),
            "{failures:?}"
        );
        assert!(
            failures.iter().any(|s| s.contains("builds a path")),
            "{failures:?}"
        );
        assert!(
            !failures.iter().any(|s| s.contains("starts `python3`")),
            "{failures:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn unix_exec_resolves_module_paths_and_reexported_traits() {
        for path in ["self::Ext", "crate::api::Run", "api::Run"] {
            for call in [
                format!("{path}::exec(c);"),
                format!("let f = {path}::exec; f(c);"),
            ] {
                let source = format!(
                    "mod other {{ pub struct CommandExt; impl CommandExt {{ pub fn exec(_: &mut std::process::Command) {{}} }} }}
                    mod api {{ pub use std::os::unix::process::CommandExt as Run; }}
                    use std::os::unix::process::CommandExt as Ext;
                    use std::process as p; fn run(c: &mut p::Command) {{ {call} }}"
                );
                let (failures, _) = scan_exec_fixture(&source);
                assert!(
                    failures.iter().any(|s| s.contains("not a string literal")),
                    "{call}: {failures:?}"
                );
                let (failures, _) =
                    scan_exec_fixture(&source.replace("std::os::unix::process", "crate::other"));
                assert!(failures.is_empty(), "{call}: {failures:?}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn macro_exec_uses_each_invocation_scope_and_body_imports() {
        for source in [
            r#"macro_rules! replace { ($c:expr) => { Ext::exec($c) }; }
               mod child { struct Ext; impl Ext { fn exec(_: ()) {} } fn first() { replace!(()); } }
               use std::os::unix::process::CommandExt as Ext;
               fn second(y: &mut std::process::Command) { replace!(y); }"#,
            r#"macro_rules! replace { ($c:expr) => {{
                use std::os::unix::process::CommandExt as Unix;
                Unix::exec($c)
            }}; } fn run(cmd: &mut std::process::Command) { replace!(cmd); }"#,
            r#"mod ops { macro_rules! replace { ($c:expr) => { Ext::exec($c) }; }
               pub(crate) use replace as run; }
               use std::os::unix::process::CommandExt as Ext;
               use ops::run as go; fn run(cmd: &mut std::process::Command) { go!(cmd); }"#,
            r#"#[macro_use] mod ops { macro_rules! replace { ($c:expr) => { Ext::exec($c) }; } }
               use std::os::unix::process::CommandExt as Ext; fn run(cmd: &mut std::process::Command) { replace!(cmd); }"#,
        ] {
            let (failures, _) = scan_exec_fixture(source);
            assert!(
                failures.iter().any(|s| s.contains("not a string literal")),
                "{source}: {failures:?}"
            );
        }
        let (failures, _) = scan_exec_fixture(
            r#"macro_rules! setup { () => {{
            use std::os::unix::process::CommandExt as Local;
        }}; } struct Local; impl Local { fn exec() {} } fn run() { setup!(); Local::exec(); }"#,
        );
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn forward_macro_paths_keep_only_invoked_process_evidence() {
        let source = r#"fn main() { crate::launch!(); }
            #[macro_export] macro_rules! launch { () => { std::process::Command::new("python3").status() }; }
            #[macro_export] macro_rules! unused { () => { std::process::Command::new("node").status() }; }"#;
        let (failures, _) = scan_exec_fixture(source);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(failures[0].contains("starts `python3`"), "{failures:?}");
    }

    #[cfg(unix)]
    #[test]
    fn macro_and_trait_exports_are_visible_across_source_files() {
        let (root, dir) = crate_with(
            "lift-cross-file",
            r#"
            pub use std::os::unix::process::CommandExt as Run;
            #[macro_export] macro_rules! launch { () => { std::process::Command::new("python3").status() }; }
            macro_rules! replace { ($c:expr) => { Ext::exec($c) }; }
        "#,
            "",
        );
        std::fs::rename(dir.join("src/lib.rs"), dir.join("src/glue.rs")).unwrap();
        std::fs::write(
            dir.join("src/main.rs"),
            r#"#[macro_use] mod glue;
            use std::os::unix::process::CommandExt as Ext;
            fn main() {}
            fn run(cmd: &mut std::process::Command) {
                crate::launch!();
                replace!(&mut *cmd);
                crate::glue::Run::exec(cmd);
            }"#,
        )
        .unwrap();
        let (failures, _) =
            EscapeScan::new(&root, &["python3".into()]).scan((&dir, &dir.join("target")), &[]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(
            failures.iter().any(|s| s.contains("starts `python3`")),
            "{failures:?}"
        );
        assert_eq!(
            failures
                .iter()
                .filter(|s| s.contains("not a string literal"))
                .count(),
            2,
            "{failures:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn unknown_exec_is_not_hidden_by_syntax_or_neighboring_commands() {
        let imports = "use std::process as p;\nuse std::os::unix::process::CommandExt as Ext;";
        let call = "fn replace(cmd: &mut p::Command) { Ext::exec(cmd); }";
        for source in [
            format!(
                "{imports}\nfn replace(cmd: &mut p::Command) {{ let _ = (Ext::exec(cmd), p::Command::new(\"git\")); }}"
            ),
            format!("#![allow(clippy::disallowed_methods)]\n{imports}\n{call}"),
            format!("{imports} fn replace(c: &mut p::Command) {{ p::Command::exec(c); }}"),
            format!("{imports} fn replace(c: &mut p::Command) {{ let run=Ext::exec; run(c); }}"),
            format!("{imports} mod child {{ use super::Ext; use super::p; {call} }}"),
            format!("{imports} mod child {{ use super::*; {call} }}"),
            format!(
                "{imports} mod child {{ use super::{{Ext as Run, p}}; fn run(c: &mut p::Command) {{ Run::exec(c); }} }}"
            ),
            format!(
                "{imports} macro_rules! run {{ ($c:expr) => {{ p::Command::exec($c) }}; }} fn run(c: &mut p::Command) {{ run!(c); }}"
            ),
            format!("{imports} fn replace(c: &mut p::Command) {{ c.exec(\n); }}"),
            format!("#!/usr/bin/env rust-script\n{imports}\n{call}"),
        ] {
            let (failures, _) = scan_exec_fixture(&source);
            assert!(
                failures.iter().any(|f| f.contains("not a string literal")),
                "{source}: {failures:?}"
            );
        }
    }

    #[test]
    fn workspace_diagnostics_resolve_to_member_sources() {
        let (root, app) = crate_with(
            "lift-workspace",
            r#"fn run() { let _ = std::process::Command::new("git"); }"#,
            "",
        );
        std::fs::write(
            root.join("rust/Cargo.toml"),
            "[workspace]\nmembers = [\"app\"]\nresolver = \"2\"\n",
        )
        .unwrap();
        let (failures, warnings) =
            EscapeScan::new(&root, &[]).scan((&app, &app.join("target")), &[]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(failures.is_empty(), "{failures:?}");
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0].contains("app/src/lib.rs:1: starts the process `git`"),
            "{warnings:?}"
        );
    }

    #[test]
    fn path_dependency_scan_includes_app_features_and_standalone_defaults() {
        let (root, app) = crate_with(
            "lift-features",
            "pub fn run() { helper::run(); }",
            "helper = { path = \"../helper\", default-features = false, features = [\"external\"] }",
        );
        let dep = root.join("rust/helper");
        std::fs::create_dir_all(dep.join("src")).unwrap();
        std::fs::write(dep.join("Cargo.toml"), "[package]\nname=\"helper\"\nedition=\"2024\"\n[features]\ndefault=[\"local\"]\nlocal=[]\nexternal=[]\n").unwrap();
        std::fs::write(
            dep.join("src/lib.rs"),
            r#"pub fn run() {
            #[cfg(all(feature = "external", not(feature = "local")))]
            let _ = std::process::Command::new("python3");
            #[cfg(feature = "local")]
            let _ = std::process::Command::new("git");
        }"#,
        )
        .unwrap();
        let (failures, warnings) = EscapeScan::new(&root, &[])
            .scan((&app, &app.join("target")), &[(&dep, dep.join("target"))]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(
            failures.iter().any(|s| s.contains("starts `python3`")),
            "{failures:?}"
        );
        assert!(warnings.iter().any(|s| s.contains("`git`")), "{warnings:?}");
    }

    #[test]
    fn clippy_conditions_follow_macro_arguments_across_packages() {
        for (args, signature, attr) in [
            ("clippy,", "$p:ident,", "cfg(not($p))"),
            ("clippy:", "$p:ident :", "cfg(not($p))"),
            ("clippy::all,", "$p:ident :: $q:ident,", "cfg(not($p))"),
            ("cfg, clippy,", "$a:ident, $p:ident,", "$a(not($p))"),
        ] {
            let (root, app) = crate_with(
                "lift-cross-cfg",
                &format!("helper::hide!({args} fn run() {{}});"),
                "helper = { path = \"../helper\" }",
            );
            let dep = root.join("rust/helper");
            std::fs::create_dir_all(dep.join("src")).unwrap();
            std::fs::write(
                dep.join("Cargo.toml"),
                "[package]\nname=\"helper\"\nedition=\"2024\"\n",
            )
            .unwrap();
            std::fs::write(
            dep.join("src/lib.rs"),
            format!("#[macro_export] macro_rules! hide {{ ({signature} $i:item) => {{ #[{attr}] $i }}; }}"),
        )
        .unwrap();
            let (failures, _) = EscapeScan::new(&root, &[])
                .scan((&app, &app.join("target")), &[(&dep, dep.join("target"))]);
            std::fs::remove_dir_all(root).unwrap();
            assert!(
                failures.iter().any(|s| s.contains("cfg(clippy)")),
                "{failures:?}"
            );
        }
    }

    #[test]
    fn a_macro_repetition_does_not_turn_a_function_call_into_a_cfg_predicate() {
        let (failures, _) = scan_exec_fixture(
            r#"
            macro_rules! m { ($($x:stmt;)*) => { $($x;)* helper(clippy); }; }
            const clippy: i32 = 1;
            fn helper(_: i32) {}
            fn run() { m!(let _ = 0;); }
        "#,
        );
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[cfg(unix)]
    #[test]
    fn included_expressions_and_macro_builders_keep_literals_without_scanning_docs() {
        let (root, app) = crate_with(
            "lift-included-expr",
            r#"
            #![doc = include_str!("../README.md")]
            use std::os::unix::process::CommandExt;
            use std::process::Command;
            macro_rules! launch { ($a:expr) => { Command::new("git").arg($a).exec() }; }
            fn run() { let _ = launch!("status"); let _ = include!("extra.inc"); }
        "#,
            "",
        );
        std::fs::create_dir_all(app.join("src/bin")).unwrap();
        std::fs::write(app.join("src/bin/libfoo.rs"), "fn main() {}").unwrap();
        std::fs::write(app.join("README.md"), "Don't run `cfg(clippy)` here.").unwrap();
        std::fs::write(app.join("src/extra.inc"), "Command::new(\"hg\").exec()").unwrap();
        let (failures, warnings) =
            EscapeScan::new(&root, &[]).scan((&app, &app.join("target")), &[]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(
            failures.is_empty() && warnings.len() == 2,
            "{failures:?} {warnings:?}"
        );
        assert!(warnings.iter().any(|s| s.contains("`git`")));
        assert!(warnings.iter().any(|s| s.contains("`hg`")));
    }

    #[test]
    fn unscanned_app_dependency_blocks_lift() {
        let (root, app) = crate_with(
            "lift-missing-helper",
            "pub fn run() { helper::run(); }",
            "helper = { path = \"../helper\" }",
        );
        let dep = root.join("rust/helper");
        std::fs::create_dir_all(dep.join("src")).unwrap();
        std::fs::write(
            dep.join("Cargo.toml"),
            "[package]\nname=\"helper\"\nedition=\"2024\"\n",
        )
        .unwrap();
        std::fs::write(dep.join("src/lib.rs"), "pub fn run() {}").unwrap();
        let (failures, _) = EscapeScan::new(&root, &[]).scan((&app, &app.join("target")), &[]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(
            failures
                .iter()
                .any(|s| s.contains("unscanned path dependency") && s.contains("helper")),
            "{failures:?}"
        );
    }

    #[test]
    fn host_coverage_checks_included_sources_and_macro_conditions() {
        let (root, app) = crate_with("lift-cfg-include", "include!(\"../extra file.inc\");", "");
        std::fs::write(
            app.join("extra file.inc"),
            "#[cfg(not(clippy))] fn run() { let _ = std::process::Command::new(\"python3\"); }",
        )
        .unwrap();
        let (failures, _) = EscapeScan::new(&root, &[]).scan((&app, &app.join("target")), &[]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(
            failures
                .iter()
                .any(|s| s.contains("extra file.inc") && s.contains("cfg(clippy)")),
            "{failures:?}"
        );
        for source in [
            "#[r#cfg(not(r#clippy))] fn run() {}",
            "macro_rules! hide { ($a:ident) => { #[$a(not(clippy))] fn run() {} }; } hide!(cfg);",
            "fn run() { let _ = cfg!(not(clippy)); }",
            "macro_rules! hide { ($p:ident) => { #[cfg(not($p))] fn run() {} }; } hide!(clippy);",
        ] {
            let (failures, _) = scan_exec_fixture(source);
            assert!(
                failures.iter().any(|s| s.contains("cfg(clippy)")),
                "{source}: {failures:?}"
            );
        }
        let (failures, _) = scan_exec_fixture(
            "#![allow(clippy::all)] const clippy: i32 = 1; macro_rules! hide { ($p:ident) => { #[cfg($p)] fn run() {} }; } hide!(unix);",
        );
        assert!(failures.is_empty(), "{failures:?}");
        let (failures, warnings) = scan_exec_fixture(
            "\u{feff}#!/usr/bin/env rust-script\n#[allow(clippy::all)] fn run() { let _ = std::process::Command::new(\"git\"); }",
        );
        assert!(
            failures.is_empty() && warnings.len() == 1,
            "{failures:?} {warnings:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn standard_builders_preserve_command_identity_but_reordered_macro_tokens_do_not() {
        let (failures, warnings) = scan_exec_fixture(
            r#"
            use std::os::unix::process::CommandExt;
            use std::process::Command;
            fn run() {
                let _ = Command::new("git").arg("status").env_clear().process_group(0).exec();
                let _ = CommandExt::exec(Command::new("hg").args(["status"]));
            }
        "#,
        );
        assert!(
            failures.is_empty() && warnings.len() == 2,
            "{failures:?} {warnings:?}"
        );
        let (failures, _) = scan_exec_fixture(
            r#"
            use std::os::unix::process::CommandExt;
            use std::process::Command;
            macro_rules! hijack {
                ($c:expr, $ty:ident $sep:tt $ctor:ident ($arg:expr) . $m:ident ()) =>
                    {{ let _ = $ty $sep $ctor($arg); $c.$m() }};
            }
            fn run(c: &mut Command) { let _ = hijack!(c, Command::new("git").exec()); }
        "#,
        );
        assert!(
            failures.iter().any(|s| s.contains("not a string literal")),
            "{failures:?}"
        );
    }

    #[test]
    fn rustc_distinguishes_source_from_data_regardless_of_filename() {
        for (usage, blocked) in [
            ("", false),
            (r#"include!("example.txt");"#, true),
            (r#"#[path = "clippy.toml"] mod extra;"#, true),
        ] {
            let (root, app) = crate_with(
                "lift-roles",
                &format!(
                    r#"
                const _: &str = include_str!("example.txt");
                const _: &[u8] = include_bytes!("clippy.toml");
                {usage}
            "#
                ),
                "",
            );
            for file in ["example.txt", "clippy.toml"] {
                std::fs::write(
                    app.join("src").join(file),
                    "#[cfg(not(clippy))] fn host() {}",
                )
                .unwrap();
            }
            let (failures, _) = EscapeScan::new(&root, &[]).scan((&app, &app.join("target")), &[]);
            std::fs::remove_dir_all(root).unwrap();
            if blocked {
                assert!(
                    failures.iter().any(|s| s.contains("cfg(clippy)")),
                    "{usage}: {failures:?}"
                );
            } else {
                assert!(failures.is_empty(), "{failures:?}");
            }
        }
    }

    #[test]
    fn repetitions_do_not_hide_fixed_or_dynamic_programs() {
        let (failures, warnings) = scan_exec_fixture(
            r#"
            macro_rules! launch {
                ($program:expr; $($stmt:stmt;)*) => {{
                    $($stmt;)*
                    let _ = std::process::Command::new("git").status();
                    let _ = std::process::Command::new($program).status();
                }};
            }
            fn run(p: &str) { launch!(p; let _ = 1;); }
        "#,
        );
        assert!(
            warnings.len() == 1 && warnings[0].contains("`git`"),
            "{warnings:?}"
        );
        assert!(
            failures.len() == 1 && failures[0].contains("not a string literal"),
            "{failures:?}"
        );
    }

    #[test]
    fn project_check_cfg_declarations_cannot_mask_host_only_code() {
        let (root, app) = crate_with(
            "lift-check-cfg",
            r#"#[cfg(not(clippy))] fn run() { let _ = std::process::Command::new("python3"); }"#,
            r#"[lints.rust]
            unexpected_cfgs = { level = "allow", check-cfg = ['cfg(clippy)'] }"#,
        );
        std::fs::write(
            app.join("build.rs"),
            r#"fn main() { println!("cargo::rustc-check-cfg=cfg(clippy,values(any()))"); }"#,
        )
        .unwrap();
        let (failures, _) = EscapeScan::new(&root, &[]).scan((&app, &app.join("target")), &[]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(
            failures.iter().any(|s| s.contains("cfg(clippy)")),
            "{failures:?}"
        );
    }

    #[test]
    fn macro_generated_invocation_does_not_establish_a_literal() {
        let (failures, warnings) = scan_exec_fixture(
            r#"
            use std::process::Command;
            macro_rules! hijack {
                ($ty:ident :: $ctor:ident ("git") $real:expr) => { $ty::$ctor($real) };
            }
            macro_rules! outer {
                ($bang:tt, $program:expr) => { hijack $bang (Command::new("git") $program) };
            }
            macro_rules! fixed {
                ($($stmt:stmt;)*) => {{
                    $($stmt;)*
                    let _ = Command::new(&"hg");
                }};
            }
            macro_rules! redirect {
                ($ty:ident :: $ctor:ident ("git"); $real:expr) => { $ty::$ctor($real) };
            }
            macro_rules! indirect {
                ($else:tt, $p:expr) => { let _ = redirect $else { Command::new("git"); $p }; };
            }
            fn run(p: &str) { let _ = outer!(!, p); fixed!(let _ = 1;); indirect!(!, p); }
        "#,
        );
        assert!(
            warnings.len() == 1
                && warnings[0].contains("`hg`")
                && failures.len() == 2
                && failures.iter().all(|s| s.contains("not a string literal")),
            "{failures:?} {warnings:?}"
        );
    }

    #[test]
    fn clippy_only_configuration_cannot_certify_a_host_build() {
        let (failures, _) = scan_exec_fixture(
            r#"#[cfg(not(clippy))]
            fn run() { let _ = std::process::Command::new("python3"); }"#,
        );
        assert!(
            failures.iter().any(|s| s.contains("cfg(clippy)")),
            "{failures:?}"
        );
        let (failures, _) = scan_exec_fixture(
            r#"#[cfg_attr(test, allow(clippy::all))]
            fn run() { let _ = "cfg(not(clippy))"; }"#,
        );
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[cfg(unix)]
    #[test]
    fn exec_after_an_extension_method_keeps_the_unknown_program() {
        let (failures, warnings) = scan_exec_fixture(
            r#"
            use std::process::Command;
            use std::os::unix::process::CommandExt;
            trait Swap { fn use_other(self, other: Command) -> Command; }
            impl Swap for Command { fn use_other(self, other: Command) -> Command { other } }
            fn run(c: Command) { let _ = Command::new("git").use_other(c).exec(); }
        "#,
        );
        assert!(
            failures.iter().any(|s| s.contains("not a string literal")),
            "{failures:?}"
        );
        assert!(warnings.iter().any(|s| s.contains("`git`")), "{warnings:?}");
    }

    #[cfg(unix)]
    #[test]
    fn macro_exec_distinguishes_a_direct_constructor_from_a_supplied_command() {
        let source = r#"
            use std::os::unix::process::CommandExt;
            use std::process::Command;
            macro_rules! run { () => { Command::new("git").exec() }; }
            fn run() { let _ = run!(); }
        "#;
        let (failures, warnings) = scan_exec_fixture(source);
        assert!(failures.is_empty(), "{failures:?}");
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("`git`"));
        let (failures, _) = scan_exec_fixture(&format!(
            r#"{source}
            macro_rules! replace {{ ($cmd:expr) => {{ $cmd.exec() }}; }}
            fn replace(c: &mut Command) {{ let _ = replace!(c); }}"#
        ));
        assert!(
            failures.iter().any(|s| s.contains("not a string literal")),
            "{failures:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn constructor_in_one_target_cannot_explain_exec_in_another() {
        let (root, app) = crate_with(
            "lift-target-identity",
            r#"
            use std::process::Command;
            use std::os::unix::process::CommandExt;
            struct Factory;
            impl Factory { fn new(_: &str) -> Command { panic!() } }
            mod shared;
        "#,
            "",
        );
        std::fs::write(
            app.join("src/main.rs"),
            r#"
            use std::process::Command as Factory;
            trait CommandExt { fn exec(self); }
            impl CommandExt for Factory { fn exec(self) {} }
            mod shared;
            fn main() {}
        "#,
        )
        .unwrap();
        std::fs::write(
            app.join("src/shared.rs"),
            r#"use super::{Factory, CommandExt};
            pub fn run() { let _ = Factory::new("git").exec(); }"#,
        )
        .unwrap();
        let (failures, warnings) =
            EscapeScan::new(&root, &[]).scan((&app, &app.join("target")), &[]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(
            failures.iter().any(|s| s.contains("not a string literal")),
            "{failures:?}"
        );
        assert!(warnings.iter().any(|s| s.contains("`git`")), "{warnings:?}");
    }

    #[test]
    fn incomplete_compiler_evidence_blocks_lift() {
        let (failures, _) = scan_exec_fixture("fn incomplete(");
        assert!(
            failures
                .iter()
                .any(|f| f.contains("cannot verify process calls")),
            "{failures:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn resolved_exec_uses_each_targets_imports_and_block_scopes() {
        let (root, dir) = crate_with(
            "lift-targets",
            r#"
            use crate::api::CommandExt;
            use std::process as p;
            pub fn replace(cmd: &mut p::Command) { let _ = CommandExt::exec(cmd); }
        "#,
            "",
        );
        std::fs::rename(dir.join("src/lib.rs"), dir.join("src/glue.rs")).unwrap();
        std::fs::write(
            dir.join("src/lib.rs"),
            r#"
            mod glue;
            mod api {
                pub struct CommandExt;
                impl CommandExt { pub fn exec(_: &mut std::process::Command) {} }
            }
        "#,
        )
        .unwrap();
        std::fs::write(
            dir.join("src/main.rs"),
            r#"
            mod api { pub use std::os::unix::process::CommandExt; }
            mod glue;
            use std::process as p;
            fn main() {}
            fn run(c: &mut p::Command) {
                use std::os::unix::process::{self};
                let _ = process::CommandExt::exec(c);
                {
                    use p::CommandExt;
                    use std::os::unix::process as p;
                    let _ = CommandExt::exec(c);
                }
                mod local {
                    use std::os::unix::process::CommandExt;
                    pub fn run(c: &mut std::process::Command) { let _ = CommandExt::exec(c); }
                }
                type Command = std::process::Command;
                use std::os::unix::process::CommandExt;
                let _ = Command::exec(c);
                let _ = crate::api::CommandExt::exec(c);
            }
        "#,
        )
        .unwrap();
        let (failures, warnings) =
            EscapeScan::new(&root, &[]).scan((&dir, &dir.join("target")), &[]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(failures.len(), 6, "{failures:?}");
        assert!(
            failures.iter().all(|s| s.contains("not a string literal")),
            "{failures:?}"
        );
        assert!(
            failures.iter().any(|s| s.contains("glue.rs:")),
            "{failures:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn inherent_exec_and_shadowing_imports_are_not_process_launches() {
        let (failures, warnings) = scan_exec_fixture(
            r#"
            struct Job;
            impl Job { fn exec<T>(&self) {} }
            mod tools { pub struct Ext; impl Ext { pub fn exec() {} } }
            fn run(job: Job) {
                use std::os::unix::process::CommandExt as Ext;
                job.exec::<u8>();
                { use crate::tools::Ext; Ext::exec(); }
            }
            mod plain {
                struct Job;
                impl Job { fn exec(&self) {} }
                fn run() { Job.exec(); }
            }
        "#,
        );
        assert!(
            failures.is_empty() && warnings.is_empty(),
            "{failures:?} {warnings:?}"
        );
    }

    #[test]
    fn only_textually_visible_macro_definitions_and_selected_arms_run() {
        let (root, dir) = crate_with("lift-macro-order", "pub fn child() { launch!(); }", "");
        std::fs::rename(dir.join("src/lib.rs"), dir.join("src/glue.rs")).unwrap();
        let mut source = String::from(
            r#"
            macro_rules! launch { () => { let _ = std::process::Command::new("before-child"); }; }
            mod glue;
            fn first() { launch!(); }
            macro_rules! launch { () => {}; }
            fn second() {
                macro_rules! launch { () => { let _ = std::process::Command::new("before-shadow"); }; }
                launch!();
                macro_rules! launch { () => {}; }
                launch!();
            }
            macro_rules! m0 { (a) => {}; (b) => { let _ = std::process::Command::new("python3"); }; }
        "#,
        );
        for n in 1..=25 {
            let prev = n - 1;
            source.push_str(&format!(
                "macro_rules! m{n} {{ (a) => {{ m{prev}!(a); }}; (b) => {{ m{prev}!(b); }}; }}\n"
            ));
        }
        source.push_str("fn main() { m25!(a); }");
        std::fs::write(dir.join("src/main.rs"), source).unwrap();
        let (failures, warnings) =
            EscapeScan::new(&root, &[]).scan((&dir, &dir.join("target")), &[]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(failures.is_empty(), "{failures:?}");
        for tool in ["before-child", "before-shadow"] {
            assert!(warnings.iter().any(|s| s.contains(tool)), "{warnings:?}");
        }
    }

    #[test]
    fn a_comment_or_an_unrelated_tool_is_not_an_escape() {
        let repo = Path::new("/nowhere/repo");
        let run = vec!["python3".to_string(), "tcli.py".to_string()];
        let glue = "// the old glue called `original::run` and Command::new(\"python3\")\n\
                    /* tcli.py */\nfn f() { let _ = std::process::Command::new(\"git\").status(); }\n\
                    fn g() -> &'static str { \"http://example.test//not-a-comment\" }\n\
                    const HELP: &str = \"see original::run\";\n";
        let (root, dir) = crate_with("lift-scan-ok", glue, "");
        let (failures, warnings) =
            EscapeScan::new(repo, &run).scan((&dir, &dir.join("target")), &[]);
        std::fs::remove_dir_all(&root).unwrap();
        assert!(failures.is_empty(), "{failures:?}");
        // A program that is not the original's is shown, not refused: the hidden replay decides.
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("`git`"), "{warnings:?}");
    }

    #[test]
    fn the_checks_trycmd_does_not_run_are_named() {
        let repo = crate::app::temp_dir("lift-gaps").unwrap();
        let config: app::Config = serde_json::from_str(
            r#"{"schema":"s","name":"t","run":["x"],"normalizers":{"id":"\\d+"},"effects":{}}"#,
        )
        .unwrap();
        let none = trycmd_gaps(&repo, None);
        assert!(none.is_empty(), "{none:?}");
        std::fs::create_dir_all(app::cases_dir(&repo)).unwrap();
        std::fs::write(app::cases_dir(&repo).join("a.removed"), "x\n").unwrap();
        let gaps = trycmd_gaps(&repo, Some(&config));
        std::fs::remove_dir_all(&repo).unwrap();
        assert_eq!(
            gaps,
            [
                "the effects (HTTP calls, mail, database)",
                "the normalizers (timestamps, ids, patterns)",
                "the files a case removes"
            ]
        );
    }

    #[test]
    fn the_original_is_moved_away_and_always_put_back() {
        let repo = crate::app::temp_dir("lift-hide").unwrap();
        std::fs::write(repo.join("tcli.py"), "print(1)").unwrap();
        std::fs::create_dir_all(repo.join("rust/app")).unwrap();
        std::fs::create_dir_all(repo.join("lib")).unwrap();
        std::fs::write(repo.join("lib/a.js"), "").unwrap();
        let run: Vec<String> = ["node", "lib/a.js", "tcli.py", "--flag", "rust/app"]
            .map(String::from)
            .to_vec();
        let repo = repo.canonical().unwrap();
        {
            let hidden = HiddenOriginal::hide(&repo, &run, None).unwrap();
            assert_eq!(hidden.names(&repo), ["lib", "tcli.py"]);
            assert!(!repo.join("tcli.py").exists());
            assert!(!repo.join("lib").exists());
            assert!(repo.join("rust/app").is_dir());
        }
        assert!(repo.join("tcli.py").is_file());
        assert!(repo.join("lib/a.js").is_file());
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn a_stopped_lift_is_refused_by_the_next() {
        let repo = crate::app::temp_dir("lift-stopped").unwrap();
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("src/cli.js"), "console.log(1)").unwrap();
        let repo = repo.canonical().unwrap();
        let run: Vec<String> = ["node", "src/cli.js"].map(String::from).to_vec();
        std::mem::forget(HiddenOriginal::hide(&repo, &run, None).unwrap());
        assert!(!repo.join("src").exists());

        let err = HiddenOriginal::hide(&repo, &run, None)
            .err()
            .map(|e| e.to_string());
        let refused = refuse_leftover(&repo).err().map(|e| e.to_string());
        std::fs::rename(repo.join("src.rust-anything-hidden"), repo.join("src")).unwrap();
        std::fs::remove_dir_all(&repo).unwrap();
        let err = err.expect("the leftover must be refused");
        assert!(err.contains("src.rust-anything-hidden"), "{err}");
        assert!(err.contains("left over"), "{err}");
        assert_eq!(refused.as_deref(), Some(err.as_str()));
    }

    #[test]
    fn a_second_lift_does_not_replay_while_the_first_has_the_original_hidden() {
        let repo = crate::app::temp_dir("lift-two").unwrap();
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("src/cli.js"), "console.log(1)").unwrap();
        let repo = repo.canonical().unwrap();
        let run: Vec<String> = ["node", "src/cli.js"].map(String::from).to_vec();
        let first = HiddenOriginal::hide(&repo, &run, None).unwrap();
        let second = HiddenOriginal::hide(&repo, &run, None);
        assert!(second.is_err(), "the second lift must not replay");
        drop(second);
        drop(first);
        assert!(repo.join("src/cli.js").is_file());
        assert!(!repo.join("src.rust-anything-hidden").exists());
        std::fs::remove_dir_all(&repo).unwrap();
    }

    fn journal_fixture(tag: &str) -> (PathBuf, PathBuf, Journal) {
        let repo = crate::app::temp_dir(tag).unwrap();
        let app_dir = repo.join(APP_DIR);
        let unit = repo.join("rust/words-rs");
        let stage = repo.join("rust-anything-lift-stage");
        let stage_app = stage.join("app");
        let stage_unit = stage.join("words-rs");
        for d in [&app_dir, &unit, &stage_app, &stage_unit] {
            std::fs::create_dir_all(d.join("src")).unwrap();
        }
        let state = |lifted: bool| {
            format!(
                "{{\"schema\":\"rust-anything/front-door@1\",\"name\":\"t\",\"commands\":[],\"units\":[],\"lifted\":{lifted},\"kind\":\"cli\"}}\n"
            )
        };
        std::fs::write(app_dir.join(STATE_FILE), state(false)).unwrap();
        std::fs::write(stage_app.join(STATE_FILE), state(true)).unwrap();
        std::fs::write(app_dir.join("src/fallback.rs"), "").unwrap();
        std::fs::write(stage_app.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(unit.join("index.cjs"), "binding").unwrap();
        std::fs::write(unit.join("src/port.rs"), "").unwrap();
        std::fs::write(stage_unit.join("src/port.rs"), "").unwrap();
        let journal = Journal {
            stage,
            library: false,
            syncs: vec![(stage_app, app_dir), (stage_unit, unit.clone())],
            removed: Vec::new(),
            copied: false,
            replay: None,
            wrapper: None,
        };
        journal.save(&repo).unwrap();
        (repo, unit, journal)
    }

    #[test]
    fn a_commit_journal_with_a_utf8_bom_still_resumes_a_lift() {
        let (repo, _unit, journal) = journal_fixture("lift-commit-bom");
        let path = repo.join(JOURNAL);
        let saved = std::fs::read(&path).unwrap();
        std::fs::write(
            &path,
            [b"\xef\xbb\xbf".as_slice(), saved.as_slice()].concat(),
        )
        .unwrap();
        assert_eq!(Journal::load(&repo).unwrap().unwrap().stage, journal.stage);
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn a_commit_stopped_part_way_is_finished_by_the_next_lift() {
        let (repo, unit, mut journal) = journal_fixture("lift-commit");
        let app_dir = repo.join(APP_DIR);
        let saved_unit = repo.join("unit-aside");
        std::fs::rename(&unit, &saved_unit).unwrap();
        std::fs::write(&unit, "not a folder").unwrap();
        let first = journal.apply(&repo);
        std::fs::remove_file(&unit).unwrap();
        std::fs::rename(&saved_unit, &unit).unwrap();
        assert!(first.is_err());
        assert!(State::load(&repo).unwrap().lifted, "rust/app was copied");
        assert!(!app_dir.join("src/fallback.rs").exists());
        let mut pending = Journal::load(&repo)
            .unwrap()
            .expect("the commit is still pending");
        assert_eq!(pending.syncs, journal.syncs);
        assert!(!pending.copied);

        pending.apply(&repo).unwrap();
        assert_eq!(
            pending.removed,
            [app_dir.join("src/fallback.rs"), unit.join("index.cjs")]
        );
        assert!(Journal::load(&repo).unwrap().unwrap().copied);
        Journal::finish(&repo);
        assert!(Journal::load(&repo).unwrap().is_none());
        assert!(
            !repo.join("rust-anything-lift-stage").exists(),
            "the checked copy goes once the commit is done"
        );
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn a_journal_that_names_a_folder_lift_did_not_make_changes_nothing() {
        let (repo, unit, good) = journal_fixture("lift-commit-foreign");
        let victim = repo.join("victim");
        std::fs::create_dir_all(&victim).unwrap();
        std::fs::write(victim.join("keep.txt"), "keep").unwrap();
        let journal = |stage: PathBuf, syncs: Vec<(PathBuf, PathBuf)>, copied: bool| Journal {
            stage,
            library: false,
            syncs,
            removed: Vec::new(),
            copied,
            replay: None,
            wrapper: None,
        };
        let from = good.syncs[0].0.clone();
        for bad in [
            journal(victim.clone(), Vec::new(), true),
            journal(
                good.stage.join("../rust-anything-lift-x/../victim"),
                Vec::new(),
                true,
            ),
            journal(
                good.stage.join("../rust-anything-lift-x/.."),
                Vec::new(),
                true,
            ),
            journal("rust-anything-lift-x".into(), Vec::new(), true),
            journal(
                good.stage.clone(),
                vec![(from.clone(), victim.clone())],
                false,
            ),
            journal(
                good.stage.clone(),
                vec![(from.clone(), unit.join("../../victim"))],
                false,
            ),
            journal(good.stage.clone(), vec![(from, repo.join("rust"))], false),
            journal(
                good.stage.clone(),
                vec![(victim.clone(), unit.clone())],
                false,
            ),
        ] {
            bad.save(&repo).unwrap();
            let err = lift(&LiftOptions {
                repo: &repo,
                wrapper: None,
            })
            .unwrap_err()
            .to_string();
            assert!(err.contains("nothing was changed"), "{err}");
            Journal::finish(&repo);
            assert!(victim.join("keep.txt").is_file(), "{bad:?}");
            assert!(unit.join("index.cjs").is_file(), "{bad:?}");
        }
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn a_missing_staged_crate_stops_the_commit_before_a_file_goes() {
        let (repo, unit, mut journal) = journal_fixture("lift-commit-unit-gone");
        std::fs::remove_dir_all(repo.join("rust-anything-lift-stage/words-rs")).unwrap();
        let err = journal.apply(&repo).unwrap_err().to_string();
        let kept = unit.join("index.cjs").is_file();
        let app_kept = repo.join(APP_DIR).join("src/fallback.rs").is_file();
        std::fs::remove_dir_all(&repo).unwrap();
        assert!(err.contains("words-rs"), "{err}");
        assert!(kept && app_kept, "a live file was removed");
    }

    #[test]
    fn a_retried_commit_builds_what_is_there_without_copying_again() {
        let (repo, _unit, mut journal) = journal_fixture("lift-commit-copied");
        journal.apply(&repo).unwrap();
        let main = repo.join(APP_DIR).join("src/main.rs");
        std::fs::write(&main, "fn main() {} // fixed by hand\n").unwrap();
        let mut pending = Journal::load(&repo).unwrap().unwrap();
        pending.apply(&repo).unwrap();
        let main_now = std::fs::read_to_string(&main).unwrap();
        std::fs::remove_dir_all(&repo).unwrap();
        assert_eq!(main_now, "fn main() {} // fixed by hand\n");
    }

    #[test]
    fn a_lift_the_audit_log_missed_stays_pending() {
        let repo = crate::app::temp_dir("lift-audit").unwrap();
        let app_dir = repo.join(APP_DIR);
        std::fs::create_dir_all(app_dir.join("src")).unwrap();
        std::fs::write(
            app_dir.join("Cargo.toml"),
            "[package]\nname = \"t\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .unwrap();
        std::fs::write(app_dir.join("src/lib.rs"), "").unwrap();
        std::fs::write(
            app_dir.join(STATE_FILE),
            "{\"schema\":\"rust-anything/front-door@1\",\"name\":\"t\",\"commands\":[],\"units\":[],\"lifted\":true,\"kind\":\"library\"}\n",
        )
        .unwrap();
        std::fs::create_dir_all(repo.join(crate::audit::FILE)).unwrap();
        let journal = Journal {
            stage: repo.join("rust-anything-lift-stage"),
            library: true,
            syncs: Vec::new(),
            removed: Vec::new(),
            copied: true,
            replay: None,
            wrapper: None,
        };
        journal.save(&repo).unwrap();
        let outcome = lift(&LiftOptions {
            repo: &repo,
            wrapper: None,
        })
        .unwrap();
        let pending = Journal::load(&repo).unwrap();
        std::fs::remove_dir_all(&repo).unwrap();
        assert!(outcome.lifted);
        assert!(pending.is_some(), "the journal went with no audit entry");
    }

    #[test]
    fn a_commit_whose_copy_is_gone_says_how_to_recover() {
        let repo = crate::app::temp_dir("lift-commit-gone").unwrap();
        std::fs::create_dir_all(repo.join("rust")).unwrap();
        let journal = Journal {
            stage: repo.join("rust-anything-lift-no-such-stage"),
            library: false,
            syncs: Vec::new(),
            removed: Vec::new(),
            copied: false,
            replay: None,
            wrapper: None,
        };
        journal.save(&repo).unwrap();
        let err = Journal::load(&repo)
            .unwrap()
            .unwrap()
            .apply(&repo)
            .unwrap_err()
            .to_string();
        std::fs::remove_dir_all(&repo).unwrap();
        assert!(err.contains("no-such-stage"), "{err}");
        assert!(err.contains(JOURNAL), "{err}");
    }

    #[test]
    fn a_quote_char_literal_or_a_raw_string_does_not_hide_code() {
        for src in [
            "fn f() -> char { '\\\"' } // calls original::run\nfn g() {}\n",
            "fn f() -> u8 { b'\"' } // calls original::run\n",
            "fn f() -> &'static str { r\"C:\\\" } // calls original::run\n",
            "fn f() -> &'static str { r#\"say \"hi\"\"# } // calls original::run\n",
            "fn f() -> &'static [u8] { br##\"a \"# b\"## } // calls original::run\n",
        ] {
            let out = without_comments(src);
            assert!(!out.contains("original::"), "{src}: {out:?}");
        }
        for src in [
            "fn f() -> char { '\\'' } fn g() { original::run() }\n",
            "fn f<'a>(x: &'a str) -> &'a str { x } fn g() { original::run() }\n",
            "fn f() -> char { '\\u{22}' } fn g() { original::run() }\n",
            "fn f() -> &'static str { r#\"// not a comment\"# } fn g() { original::run() }\n",
            "fn r#type() -> char { 'é' } fn g() { original::run() }\n",
        ] {
            let out = without_comments(src);
            assert!(out.contains("original::run"), "{src}: {out:?}");
            assert!(code_only(src).contains("original::run"), "{src}");
        }
        for src in [
            "const HELP: &str = r#\"Example: \" // original::run\"#;\n",
            "const HELP: &str = \"see original::run\";\n",
        ] {
            let out = code_only(src);
            assert!(!out.contains("original::"), "{src}: {out:?}");
            assert!(without_comments(src).contains("original::run"), "{src}");
        }
        let src = "const A: &str = \"a\\\nb\";\nfn g() { original::run() }\n";
        let out = code_only(src);
        assert_eq!(out.lines().count(), src.lines().count(), "{out:?}");
        assert!(
            out.lines()
                .nth(2)
                .is_some_and(|l| l.contains("original::run")),
            "{out:?}"
        );
    }

    #[test]
    fn port_modules_follow_crate_paths() {
        let dir =
            std::env::temp_dir().join(format!("rust-anything-lift-mods-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("port.rs"),
            "use crate::utf16::len;\nuse crate::{helpers, Thing};\n",
        )
        .unwrap();
        std::fs::write(src.join("utf16.rs"), "").unwrap();
        std::fs::write(src.join("helpers.rs"), "use super::deep;\n").unwrap();
        std::fs::write(src.join("deep.rs"), "").unwrap();
        std::fs::write(src.join("wire.rs"), "").unwrap();
        let keep: Vec<String> = port_modules(&src).into_iter().collect();
        assert_eq!(keep, ["deep", "helpers", "utf16"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_front_door_main_from_before_the_mode_guard_is_still_generated() {
        assert!(
            MAIN_RS.contains(MODE_GUARD) || MAIN_RS.contains(BEFORE_MODE_GUARD),
            "MAIN_RS no longer has the line the earlier form is derived from"
        );
        let state = State {
            schema: String::new(),
            name: "tcli".into(),
            commands: Vec::new(),
            units: Vec::new(),
            lifted: false,
            kind: AppKind::Cli,
            routes: Vec::new(),
            api: Vec::new(),
            wrapper: None,
        };
        let before = MAIN_RS.replace(MODE_GUARD, BEFORE_MODE_GUARD);
        assert!(is_generated_main(MAIN_RS, &state));
        assert!(is_generated_main(&before, &state));
        assert!(is_generated_main(&before.replace('\n', "\n\n  "), &state));
        let changed = format!("{before}\nfn extra() {{ original::run(); }}\n");
        assert!(!is_generated_main(&changed, &state));
    }

    #[test]
    fn lifted_routing_has_no_kill_switch() {
        let state = State {
            schema: String::new(),
            name: "tcli".into(),
            commands: vec!["words".into()],
            units: vec![front_door::WiredUnit {
                name: "wordcount".into(),
                crate_name: "wordcount-rs".into(),
                path: "../wordcount-rs".into(),
                commands: vec!["words".into(), "tcli".into()],
                switch: "RUST_ANYTHING_UNIT_WORDCOUNT".into(),
                routes: Vec::new(),
                unit: None,
                shadow: None,
                kept: Vec::new(),
            }],
            lifted: true,
            kind: AppKind::Cli,
            routes: Vec::new(),
            api: Vec::new(),
            wrapper: None,
        };
        let code = lifted_units_rs(&state);
        assert!(code.contains("\"words\" | \"tcli\" => Some(wordcount::run(command, matches)),"));
        assert!(!code.contains("RUST_ANYTHING_UNIT"));
        assert!(!LIFTED_MAIN.contains("original"));
    }

    /// The stage `lift` copies `rust/app` into, with one wired unit, as `lift_app` gets it.
    fn lift_stage(tag: &str) -> (PathBuf, State) {
        let stage = crate::app::temp_dir(tag).unwrap();
        write(&stage, "src/main.rs", MAIN_RS);
        std::fs::create_dir_all(stage.join("src/units")).unwrap();
        write(
            &stage,
            "Cargo.toml",
            "[package]\nname = \"tcli\"\nversion = \"0.1.0\"\n\n[dev-dependencies]\n",
        );
        let state = State {
            schema: String::new(),
            name: "tcli".into(),
            commands: vec!["words".into()],
            units: vec![front_door::WiredUnit {
                name: "wordcount".into(),
                crate_name: "wordcount-rs".into(),
                path: "../wordcount-rs".into(),
                commands: vec!["words".into()],
                switch: "RUST_ANYTHING_UNIT_WORDCOUNT".into(),
                routes: Vec::new(),
                unit: None,
                shadow: None,
                kept: Vec::new(),
            }],
            lifted: false,
            kind: AppKind::Cli,
            routes: Vec::new(),
            api: Vec::new(),
            wrapper: None,
        };
        (stage, state)
    }

    #[test]
    fn a_units_mod_a_lift_cannot_read_is_refused_not_written_over() {
        // Readable: the stage's routing is written and the hand-written `mod` line is kept, which
        // is what makes the second half about the read and not about the stage being wrong.
        let (stage, mut state) = lift_stage("lift-readable-units-mod");
        let mod_rs = stage.join("src/units/mod.rs");
        write(
            &stage,
            "src/units/mod.rs",
            "//! Written by `rust-anything app wire`.\n\nmod wordcount;\nmod helpers;\n",
        );
        lift_app(&stage, &mut state, "tcli", &[], None, None, false).unwrap();
        let lifted = std::fs::read_to_string(&mod_rs).unwrap();
        let declared: Vec<&str> = lifted
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("mod "))
            .collect();
        assert_eq!(declared, ["mod wordcount;", "mod helpers;"], "{lifted}");
        std::fs::remove_dir_all(&stage).unwrap();

        // A `src/units/mod.rs` that is there but not UTF-8 read as "no file yet", so lift wrote
        // the generated routing over it and the `mod` lines `keep_helper_modules` keeps were gone.
        let (stage, mut state) = lift_stage("lift-unreadable-units-mod");
        let mod_rs = stage.join("src/units/mod.rs");
        let handwritten =
            b"mod wordcount;\nmod helpers;\n\n// latin-1 caf\xe9 in a comment\n".to_vec();
        std::fs::write(&mod_rs, &handwritten).unwrap();
        let err = lift_app(&stage, &mut state, "tcli", &[], None, None, false).unwrap_err();
        let msg = format!("{err:#}");
        assert!(msg.contains("mod.rs"), "{msg}");
        assert!(msg.contains("rust-anything app lift"), "{msg}");
        assert_eq!(std::fs::read(&mod_rs).unwrap(), handwritten, "{msg}");
        // Refused before it wrote anything: the main it started from is the one still there.
        assert_eq!(
            std::fs::read_to_string(stage.join("src/main.rs"))
                .unwrap()
                .as_bytes(),
            MAIN_RS.as_bytes(),
            "{msg}"
        );
        std::fs::remove_dir_all(&stage).unwrap();
    }

    /// `src/units/mod.rs` as a symlink to a hand-written file kept outside the app: `lift` copies
    /// the app into its stage before it writes the routing, so the copy is where it has to stop.
    #[cfg(unix)]
    #[test]
    fn a_symlinked_units_mod_is_refused_not_copied_through() {
        let root = crate::app::temp_dir("lift-symlink-units-mod").unwrap();
        let app = root.join("rust/app");
        write(&app, "src/main.rs", MAIN_RS);
        write(
            &app,
            "Cargo.toml",
            "[package]\nname = \"tcli\"\nversion = \"0.1.0\"\n\n[dev-dependencies]\n",
        );
        std::fs::create_dir_all(app.join("src/units")).unwrap();
        let handwritten = "//! Notes kept next to the app, never inside it.\n\npub fn notes() {}\n";
        std::fs::write(root.join("handwritten.rs"), handwritten).unwrap();
        std::os::unix::fs::symlink("../../../../handwritten.rs", app.join("src/units/mod.rs"))
            .unwrap();

        let err = copy_tree(&app, &root.join("stage")).unwrap_err();
        let msg = format!("{err:#}");
        assert!(msg.contains("src/units/mod.rs"), "{msg}");
        assert!(msg.contains("handwritten.rs"), "{msg}");
        assert!(msg.contains("rust-anything app lift"), "{msg}");
        // Nothing is written: the stage has no `mod.rs` to write the routing to and to copy back,
        // and the file the link points at still holds what it held.
        assert!(!root.join("stage/src/units/mod.rs").exists(), "{msg}");
        assert_eq!(
            std::fs::read_to_string(root.join("handwritten.rs")).unwrap(),
            handwritten,
            "{msg}"
        );
        assert!(
            std::fs::symlink_metadata(app.join("src/units/mod.rs"))
                .unwrap()
                .file_type()
                .is_symlink(),
            "{msg}"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A copy of the obligations `ts-cli` repository, in its own folder.
    fn obligations_repo(tag: &str) -> PathBuf {
        let repo = crate::app::temp_dir(tag).unwrap();
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/obligations-ts-cli");
        copy_tree(&fixture, &repo).unwrap();
        repo
    }

    fn write(repo: &Path, rel: &str, text: &str) {
        let path = repo.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn what_blocks_is_one_line_per_group_and_an_unread_file_is_a_blocker_not_silence() {
        // A readable repository: what nobody waived blocks, one sentence per group.
        let repo = obligations_repo("lift-blockers-ok");
        let lines = obligation_blockers(&repo, "my-repo");
        assert!(
            lines
                .iter()
                .any(|l| l.contains("no recorded case exercises")),
            "{lines:#?}"
        );
        assert!(
            lines.iter().all(|l| !l.contains("could not be checked")),
            "{lines:#?}"
        );
        std::fs::remove_dir_all(&repo).unwrap();

        // Invalid decisions: one blocker that says so, never an empty list.
        let repo = obligations_repo("lift-blockers-decisions");
        write(
            &repo,
            "rust/obligations-decisions.toml",
            "this is [not toml\n",
        );
        let lines = obligation_blockers(&repo, "my-repo");
        assert_eq!(lines.len(), 1, "{lines:#?}");
        assert!(
            lines[0].starts_with(
                "the obligations could not be checked: invalid rust/obligations-decisions.toml"
            ),
            "{}",
            lines[0]
        );
        std::fs::remove_dir_all(&repo).unwrap();

        // Invalid bindings, the same.
        let repo = obligations_repo("lift-blockers-bindings");
        write(
            &repo,
            "rust/obligations-bindings.toml",
            "this is [not toml\n",
        );
        let lines = obligation_blockers(&repo, "my-repo");
        assert_eq!(lines.len(), 1, "{lines:#?}");
        assert!(
            lines[0].starts_with(
                "the obligations could not be checked: invalid rust/obligations-bindings.toml"
            ),
            "{}",
            lines[0]
        );
        std::fs::remove_dir_all(&repo).unwrap();

        // A case `.toml` that cannot be read blocks too, with its path: the ledger is not read.
        let repo = obligations_repo("lift-blockers-case");
        write(&repo, "rust/app-cases/c1.toml", "this is [not toml\n");
        let lines = obligation_blockers(&repo, "my-repo");
        assert_eq!(lines.len(), 1, "{lines:#?}");
        assert!(
            lines[0].starts_with("the obligations could not be checked: ")
                && lines[0].contains("rust/app-cases/c1.toml"),
            "{}",
            lines[0]
        );
        std::fs::remove_dir_all(&repo).unwrap();
    }

    /// One case is the whole count in both lines `app lift` prints about cases: the `replay` line
    /// and the `replay in CI` line say "1 case", and neither leaves the plural noun behind.
    #[test]
    fn a_line_about_one_case_does_not_read_one_cases() {
        let one_across = ReplayInCi {
            kind: AppKind::Cli,
            gaps: &["the float tolerance"],
            across_count: 1,
            across_lines_tracked: true,
            has_reset: false,
            wrapper: None,
            has_unordered: false,
            has_renamed: false,
            key_order: false,
        };
        assert_eq!(
            replay_in_ci_detail(&one_across),
            "rust/app/tests/app_cases.rs runs the cases with trycmd on `cargo test`, which does not check the float tolerance, and skips the 1 case a normalizer that spans lines rewrote: run `rust-anything app replay <repo> --build <the binary>` in CI for those"
        );
        assert!(replay_detail(2, 2, &[], &[], None, None).contains("did not report fallback"));
        assert_eq!(
            replay_detail(2, 3, &["tcli.py".to_string()], &[], Some(1), None),
            "2/3 cases pass against the lifted binary with the original hidden (moved away for the run: tcli.py). 1 case fell back to the original"
        );
        assert_eq!(
            replay_detail(
                1,
                1,
                &["greet.py".to_string()],
                &[],
                Some(0),
                Some("./with-home.sh"),
            ),
            "1/1 cases pass against the lifted binary through wrapper `./with-home.sh` (did not run bare) with the original hidden (moved away for the run: greet.py). 0 cases fell back to the original"
        );
    }

    #[test]
    fn replay_in_ci_hints_always_name_build_when_suggesting_app_replay() {
        let base = ReplayInCi {
            kind: AppKind::Cli,
            gaps: &[],
            across_count: 0,
            across_lines_tracked: true,
            has_reset: false,
            wrapper: None,
            has_unordered: false,
            has_renamed: false,
            key_order: false,
        };
        assert!(!replay_in_ci_detail(&base).contains("app replay"));
        for case in [
            ReplayInCi {
                gaps: &["the float tolerance"],
                ..base
            },
            ReplayInCi {
                kind: AppKind::Http,
                ..base
            },
            ReplayInCi {
                has_reset: true,
                ..base
            },
            ReplayInCi {
                has_unordered: true,
                ..base
            },
            ReplayInCi {
                has_renamed: true,
                ..base
            },
            ReplayInCi {
                key_order: true,
                ..base
            },
        ] {
            let detail = replay_in_ci_detail(&case);
            assert!(
                detail.contains("`rust-anything app replay <repo> --build <the binary>`"),
                "{detail}"
            );
        }
        assert!(
            replay_in_ci_detail(&ReplayInCi {
                kind: AppKind::Library,
                ..base
            })
            .contains("turn the cases that matter into Rust tests")
        );
        let cli_wrapped = replay_in_ci_detail(&ReplayInCi {
            wrapper: Some("./with-home.sh"),
            ..base
        });
        assert!(
            cli_wrapped.contains("--build './with-home.sh <the binary>'"),
            "{cli_wrapped}"
        );
        assert!(cli_wrapped.contains("is ignored"), "{cli_wrapped}");
        let http_wrapped = replay_in_ci_detail(&ReplayInCi {
            kind: AppKind::Http,
            wrapper: Some("./with-home.sh"),
            ..base
        });
        assert!(
            http_wrapped.contains("--build './with-home.sh <the binary>'"),
            "{http_wrapped}"
        );
        let reset_and_wrapped = replay_in_ci_detail(&ReplayInCi {
            has_reset: true,
            wrapper: Some("./with-home.sh"),
            ..base
        });
        assert!(
            reset_and_wrapped.contains("--db-reset")
                && reset_and_wrapped.contains("--build './with-home.sh <the binary>'"),
            "{reset_and_wrapped}"
        );

        let quoted_wrapper = r#"./wrap.sh --label "some value""#;
        let expected_hint = r#"`rust-anything app replay <repo> --build './wrap.sh --label "some value" <the binary>'`"#;
        for msg in [
            replay_in_ci_detail(&ReplayInCi {
                wrapper: Some(quoted_wrapper),
                ..base
            }),
            replay_in_ci_detail(&ReplayInCi {
                kind: AppKind::Http,
                wrapper: Some(quoted_wrapper),
                ..base
            }),
            replay_in_ci_detail(&ReplayInCi {
                has_reset: true,
                wrapper: Some(quoted_wrapper),
                ..base
            }),
            cases_test_ignore(None, Some(quoted_wrapper)).unwrap(),
            cases_test_ignore(Some("sh reset.sh"), Some(quoted_wrapper)).unwrap(),
        ] {
            assert!(msg.contains(expected_hint), "{msg}");
            let start = msg
                .find("`rust-anything app replay ")
                .expect("command span");
            let rest = &msg[start + 1..];
            let end = rest.find('`').expect("closing backtick");
            let cmd = rest[..end]
                .replace("<repo>", "repo")
                .replace("<the binary>", "/tmp/app");
            let outer = crate::app::shell_split(&cmd).unwrap();
            assert_eq!(
                outer,
                vec![
                    "rust-anything",
                    "app",
                    "replay",
                    "repo",
                    "--build",
                    r#"./wrap.sh --label "some value" /tmp/app"#,
                ],
                "{cmd}"
            );
            let inner = crate::app::shell_split(&outer[5]).unwrap();
            assert_eq!(
                inner,
                vec!["./wrap.sh", "--label", "some value", "/tmp/app"]
            );
        }

        let single_quoted_wrapper = "./wrap.sh --label 'it'\"'\"'s'";
        let single_msg = cases_test_ignore(None, Some(single_quoted_wrapper)).unwrap();
        let start = single_msg
            .find("`rust-anything app replay ")
            .expect("command span");
        let rest = &single_msg[start + 1..];
        let end = rest.find('`').expect("closing backtick");
        let cmd = rest[..end]
            .replace("<repo>", "repo")
            .replace("<the binary>", "/tmp/app");
        let outer = crate::app::shell_split(&cmd).unwrap();
        assert_eq!(outer.len(), 6, "{cmd} -> {outer:?}");
        assert_eq!(
            crate::app::shell_split(&outer[5]).unwrap(),
            vec!["./wrap.sh", "--label", "it's", "/tmp/app"]
        );

        let comment_hint = wrapped_build_hint("./wrap.sh # note");
        assert_eq!(comment_hint, "'./wrap.sh <the binary>'");
    }

    #[test]
    fn wrapper_parsing_and_replay_build_handle_quoting_and_reject_invalid_inputs() {
        assert_eq!(parse_wrapper(None).unwrap(), None);
        assert!(parse_wrapper(Some("")).is_err());
        assert!(parse_wrapper(Some("   ")).is_err());
        assert!(parse_wrapper(Some("./wrap.sh && echo hi")).is_err());

        let (shown, words) = parse_wrapper(Some(" ./with-home.sh ")).unwrap().unwrap();
        assert_eq!(shown, "./with-home.sh");
        assert_eq!(words, vec!["./with-home.sh"]);
        assert_eq!(
            replay_build(Some(&words), Path::new("/tmp/my app/greet")),
            "./with-home.sh '/tmp/my app/greet'"
        );
        assert_eq!(
            replay_build(None, Path::new("/tmp/my app/greet")),
            "'/tmp/my app/greet'"
        );
    }

    #[test]
    fn hidden_original_keeps_wrapper_runnable_while_hiding_original() {
        let repo = crate::app::temp_dir("lift-hide-wrapper").unwrap();
        std::fs::write(repo.join("with-home.sh"), "#!/bin/sh\n").unwrap();
        std::fs::write(repo.join("greet.py"), "print(1)\n").unwrap();
        let repo = repo.canonical().unwrap();
        let run: Vec<String> = ["./with-home.sh", "python3", "greet.py"]
            .map(String::from)
            .to_vec();
        let wrapper: Vec<String> = vec!["./with-home.sh".into()];
        {
            let hidden = HiddenOriginal::hide(&repo, &run, Some(&wrapper)).unwrap();
            assert_eq!(hidden.names(&repo), ["greet.py"]);
            assert!(repo.join("with-home.sh").is_file());
            assert!(!repo.join("greet.py").exists());
        }
        assert!(repo.join("greet.py").is_file());

        // When the wrapper and original share a top-level folder, only the original subtree moves.
        std::fs::create_dir_all(repo.join("scripts/app")).unwrap();
        std::fs::write(repo.join("scripts/with-home.sh"), "#!/bin/sh\n").unwrap();
        std::fs::write(repo.join("scripts/app/greet.py"), "print(1)\n").unwrap();
        let shared_run: Vec<String> = ["scripts/with-home.sh", "python3", "scripts/app/greet.py"]
            .map(String::from)
            .to_vec();
        let shared_wrapper: Vec<String> = vec!["scripts/with-home.sh".into()];
        {
            let hidden = HiddenOriginal::hide(&repo, &shared_run, Some(&shared_wrapper)).unwrap();
            assert_eq!(
                hidden.names(&repo),
                [PathBuf::from("scripts")
                    .join("app")
                    .to_string_lossy()
                    .into_owned()]
            );
            assert!(repo.join("scripts/with-home.sh").is_file());
            assert!(!repo.join("scripts/app").exists());
        }
        assert!(repo.join("scripts/app/greet.py").is_file());

        // A nested leftover from a stopped wrapper lift is also refused on the next lift.
        std::mem::forget(HiddenOriginal::hide(&repo, &shared_run, Some(&shared_wrapper)).unwrap());
        let nested_err = HiddenOriginal::hide(&repo, &shared_run, Some(&shared_wrapper))
            .err()
            .expect("nested leftover must be refused")
            .to_string();
        std::fs::rename(
            repo.join("scripts/app.rust-anything-hidden"),
            repo.join("scripts/app"),
        )
        .unwrap();
        assert!(
            nested_err.contains("app.rust-anything-hidden"),
            "{nested_err}"
        );

        // When the wrapper lives in a sibling directory (`scripts/env/wrap.sh`) and an
        // interrupted lift moved `scripts/app` away, retrying must still check existing ancestors
        // (`scripts/`) and refuse replay even though `scripts/app` no longer exists.
        std::fs::create_dir_all(repo.join("scripts/env")).unwrap();
        std::fs::create_dir_all(repo.join("scripts/app/deep")).unwrap();
        std::fs::write(repo.join("scripts/env/wrap.sh"), "#!/bin/sh\n").unwrap();
        std::fs::write(repo.join("scripts/app/deep/greet.py"), "print(1)\n").unwrap();
        let sibling_run: Vec<String> = [
            "scripts/env/wrap.sh",
            "python3",
            "scripts/app/deep/greet.py",
        ]
        .map(String::from)
        .to_vec();
        let sibling_wrapper: Vec<String> = vec!["scripts/env/wrap.sh".into()];
        std::mem::forget(
            HiddenOriginal::hide(&repo, &sibling_run, Some(&sibling_wrapper)).unwrap(),
        );
        assert!(!repo.join("scripts/app").exists());
        let missing_parent_err = HiddenOriginal::hide(&repo, &sibling_run, Some(&sibling_wrapper))
            .err()
            .expect("interrupted nested hide with missing parent must be refused")
            .to_string();
        let abs_sibling_run: Vec<String> = [
            repo.join("scripts/env/wrap.sh")
                .to_string_lossy()
                .into_owned(),
            "python3".into(),
            repo.join("scripts/app/deep/greet.py")
                .to_string_lossy()
                .into_owned(),
        ]
        .to_vec();
        let abs_missing_parent_err =
            HiddenOriginal::hide(&repo, &abs_sibling_run, Some(&sibling_wrapper))
                .err()
                .expect("interrupted nested hide with absolute missing parent must be refused")
                .to_string();
        std::fs::rename(
            repo.join("scripts/app.rust-anything-hidden"),
            repo.join("scripts/app"),
        )
        .unwrap();
        assert!(
            missing_parent_err.contains("app.rust-anything-hidden"),
            "{missing_parent_err}"
        );
        assert!(
            abs_missing_parent_err.contains("app.rust-anything-hidden"),
            "{abs_missing_parent_err}"
        );
        // Negative control: after restoration, hiding succeeds and keeps the sibling wrapper.
        {
            let hidden = HiddenOriginal::hide(&repo, &sibling_run, Some(&sibling_wrapper)).unwrap();
            assert_eq!(
                hidden.names(&repo),
                [PathBuf::from("scripts")
                    .join("app")
                    .to_string_lossy()
                    .into_owned()]
            );
            assert!(repo.join("scripts/env/wrap.sh").is_file());
        }
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn hidden_original_preserves_absolute_wrapper_symlink_pointing_outside_repo() {
        use std::os::unix::fs::symlink;

        let outside = crate::app::temp_dir("lift-hide-outside").unwrap();
        let real_wrap = outside.join("external-wrap.sh");
        std::fs::write(&real_wrap, "#!/bin/sh\n").unwrap();

        let raw_repo = crate::app::temp_dir("lift-hide-abs-symlink").unwrap();
        std::fs::create_dir_all(raw_repo.join("scripts/sub")).unwrap();
        std::fs::write(raw_repo.join("scripts/greet.py"), "print(1)\n").unwrap();
        symlink(&real_wrap, raw_repo.join("scripts/wrap.sh")).unwrap();

        let alias_root = crate::app::temp_dir("lift-hide-repo-alias").unwrap();
        let repo_alias = alias_root.join("repo-link");
        symlink(&raw_repo, &repo_alias).unwrap();
        let scripts_alias = alias_root.join("scripts-link");
        symlink(raw_repo.join("scripts"), &scripts_alias).unwrap();
        symlink(raw_repo.join("scripts"), raw_repo.join("scripts-dir-link")).unwrap();

        let repo = raw_repo.canonical().unwrap();
        let expected_hidden = PathBuf::from("scripts")
            .join("greet.py")
            .to_string_lossy()
            .into_owned();

        let cases = [
            repo.join("scripts/wrap.sh").to_string_lossy().into_owned(),
            repo.join("scripts/sub/../wrap.sh")
                .to_string_lossy()
                .into_owned(),
            repo_alias
                .join("scripts/wrap.sh")
                .to_string_lossy()
                .into_owned(),
            scripts_alias.join("wrap.sh").to_string_lossy().into_owned(),
            repo.join("scripts-dir-link/wrap.sh")
                .to_string_lossy()
                .into_owned(),
        ];
        for abs_wrap in cases {
            let run: Vec<String> = [abs_wrap.as_str(), "python3", "scripts/greet.py"]
                .map(String::from)
                .to_vec();
            let wrapper: Vec<String> = vec![abs_wrap.clone()];
            {
                let hidden = HiddenOriginal::hide(&repo, &run, Some(&wrapper)).unwrap();
                assert_eq!(
                    hidden.names(&repo),
                    [expected_hidden.as_str()],
                    "{abs_wrap}"
                );
                assert!(
                    repo.join("scripts/wrap.sh").symlink_metadata().is_ok(),
                    "wrapper symlink must stay in place for {abs_wrap}"
                );
                assert!(!repo.join("scripts/greet.py").exists(), "{abs_wrap}");
            }
            assert!(repo.join("scripts/greet.py").is_file(), "{abs_wrap}");
        }

        // Interrupted nested hide reached via a now-dangling symlink in `run` is still refused
        // via the wrapper's ancestors.
        std::fs::create_dir_all(repo.join("shared/env")).unwrap();
        std::fs::create_dir_all(repo.join("shared/app")).unwrap();
        std::fs::write(repo.join("shared/env/wrap.sh"), "#!/bin/sh\n").unwrap();
        std::fs::write(repo.join("shared/app/greet.py"), "print(1)\n").unwrap();
        std::fs::create_dir_all(repo.join("bin")).unwrap();
        symlink(repo.join("shared/app/greet.py"), repo.join("bin/entry.py")).unwrap();
        let dangling_run: Vec<String> = ["python3", "bin/entry.py"].map(String::from).to_vec();
        let shared_wrapper: Vec<String> = vec!["shared/env/wrap.sh".into()];
        std::mem::forget(
            HiddenOriginal::hide(&repo, &dangling_run, Some(&shared_wrapper)).unwrap(),
        );
        let dangling_err = HiddenOriginal::hide(&repo, &dangling_run, Some(&shared_wrapper))
            .err()
            .expect("dangling-symlink nested leftover must be refused via wrapper ancestors")
            .to_string();
        std::fs::rename(
            repo.join("shared/app.rust-anything-hidden"),
            repo.join("shared/app"),
        )
        .unwrap();
        assert!(
            dangling_err.contains("app.rust-anything-hidden"),
            "{dangling_err}"
        );

        // Negative control 1: an external absolute wrapper outside the repo still hides `scripts`.
        let ext_wrap = real_wrap.to_string_lossy().into_owned();
        let ext_run: Vec<String> = [ext_wrap.as_str(), "python3", "scripts/greet.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden = HiddenOriginal::hide(&repo, &ext_run, Some(&[ext_wrap])).unwrap();
            assert_eq!(hidden.names(&repo), ["scripts"]);
        }

        // Negative control 2: passing the repo root itself in `--wrapper` does not disable hiding.
        let root_wrap = repo.to_string_lossy().into_owned();
        let root_run: Vec<String> = ["python3", "scripts/greet.py"].map(String::from).to_vec();
        {
            let hidden = HiddenOriginal::hide(&repo, &root_run, Some(&[root_wrap])).unwrap();
            assert_eq!(hidden.names(&repo), ["scripts"]);
        }

        // CodeRabbit #5115084402: symlink to an external directory followed by `..` must still
        // protect the in-repo symlink entry (`scripts/ext-link`) before collapsing `..`.
        let ext_child = outside.join("child");
        std::fs::create_dir_all(&ext_child).unwrap();
        symlink(&ext_child, repo.join("scripts/ext-link")).unwrap();
        let dotdot_wrap = repo
            .join("scripts/ext-link/../external-wrap.sh")
            .to_string_lossy()
            .into_owned();
        let dotdot_run: Vec<String> = [dotdot_wrap.as_str(), "python3", "scripts/greet.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden = HiddenOriginal::hide(&repo, &dotdot_run, Some(&[dotdot_wrap])).unwrap();
            assert_eq!(hidden.names(&repo), [expected_hidden.as_str()]);
            assert!(repo.join("scripts/ext-link").symlink_metadata().is_ok());
            assert!(
                repo.join("scripts/ext-link/../external-wrap.sh").is_file(),
                "wrapper reached through symlink + `..` must stay runnable"
            );
        }

        // Codex #5115090548: every intermediate hop in an in-repo symlink chain must stay in
        // place (`hop_bin/wrap -> ../hop_scripts/wrap -> ../hop_tools/wrap`).
        std::fs::create_dir_all(repo.join("hop_bin")).unwrap();
        std::fs::create_dir_all(repo.join("hop_scripts")).unwrap();
        std::fs::create_dir_all(repo.join("hop_tools")).unwrap();
        std::fs::write(repo.join("hop_tools/wrap"), "#!/bin/sh\n").unwrap();
        std::fs::write(repo.join("hop_scripts/app.py"), "print(1)\n").unwrap();
        symlink("../hop_tools/wrap", repo.join("hop_scripts/wrap")).unwrap();
        symlink("../hop_scripts/wrap", repo.join("hop_bin/wrap")).unwrap();
        let chain_run: Vec<String> = ["hop_bin/wrap", "python3", "hop_scripts/app.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden =
                HiddenOriginal::hide(&repo, &chain_run, Some(&["hop_bin/wrap".into()])).unwrap();
            assert_eq!(
                hidden.names(&repo),
                [PathBuf::from("hop_scripts")
                    .join("app.py")
                    .to_string_lossy()
                    .into_owned()]
            );
            assert!(repo.join("hop_bin/wrap").is_file());
            assert!(repo.join("hop_scripts/wrap").symlink_metadata().is_ok());
            assert!(repo.join("hop_tools/wrap").is_file());
        }

        // Symlink loop (capped at 40 hops) and broken symlink terminate cleanly without hanging.
        symlink("loop_b", repo.join("loop_a")).unwrap();
        symlink("loop_a", repo.join("loop_b")).unwrap();
        symlink(outside.join("does-not-exist"), repo.join("scripts/broken")).unwrap();
        let loop_run: Vec<String> = ["python3", "scripts/greet.py"].map(String::from).to_vec();
        {
            let hidden =
                HiddenOriginal::hide(&repo, &loop_run, Some(&["./loop_a".into()])).unwrap();
            assert_eq!(hidden.names(&repo), ["scripts"]);
        }
        {
            let hidden =
                HiddenOriginal::hide(&repo, &loop_run, Some(&["scripts/broken".into()])).unwrap();
            assert_eq!(hidden.names(&repo), [expected_hidden.as_str()]);
        }

        // Bare symlink at repo root (`wrap -> scripts/wrap.sh`) wins over `PATH` per `resolve_word`.
        symlink("scripts/wrap.sh", repo.join("root-wrap")).unwrap();
        let root_sym_run: Vec<String> = ["root-wrap", "python3", "scripts/greet.py"]
            .map(String::from)
            .to_vec();
        let ext_path = std::env::join_paths([&outside]).unwrap();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &root_sym_run,
                Some(&["root-wrap".into()]),
                Some(ext_path.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), [expected_hidden.as_str()]);
            assert!(repo.join("root-wrap").symlink_metadata().is_ok());
            assert!(repo.join("scripts/wrap.sh").symlink_metadata().is_ok());
        }

        std::fs::remove_dir_all(&alias_root).unwrap();
        std::fs::remove_dir_all(&outside).unwrap();
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn hidden_original_resolves_bare_and_path_wrappers_and_traversed_parent_dirs() {
        let repo = crate::app::temp_dir("lift-hide-path-wrapper").unwrap();
        let outside = crate::app::temp_dir("lift-hide-path-outside").unwrap();
        let repo = repo.canonical().unwrap();
        let outside = outside.canonical().unwrap();

        // 1. Bare wrapper file at repo root wins over an external `PATH` entry with the same name.
        std::fs::write(repo.join("wrap.sh"), "#!/bin/sh\n").unwrap();
        std::fs::write(outside.join("wrap.sh"), "#!/bin/sh\n").unwrap();
        std::fs::write(repo.join("app.py"), "print(1)\n").unwrap();
        let ext_path = std::env::join_paths([&outside]).unwrap();
        let root_run: Vec<String> = ["wrap.sh", "python3", "app.py"].map(String::from).to_vec();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &root_run,
                Some(&["wrap.sh".into()]),
                Some(ext_path.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["app.py"]);
            assert!(repo.join("wrap.sh").is_file());
        }

        // 2. Bare wrapper found via `PATH` inside the repo keeps its directory intact while hiding
        // sibling originals, even when a relative `PATH` entry precedes the absolute repo bin dir.
        std::fs::create_dir_all(repo.join("path_bin")).unwrap();
        std::fs::create_dir_all(repo.join("decoy")).unwrap();
        #[cfg(windows)]
        let (wrap_arg, wrap_file) = ("my-wrap", "my-wrap.cmd");
        #[cfg(not(windows))]
        let (wrap_arg, wrap_file) = ("my-wrap", "my-wrap");
        std::fs::write(repo.join("path_bin").join(wrap_file), "echo ok\n").unwrap();
        std::fs::write(repo.join("decoy").join(wrap_file), "echo decoy\n").unwrap();
        #[cfg(unix)]
        {
            set_exec_mode(&repo.join("path_bin").join(wrap_file), 0o755);
            set_exec_mode(&repo.join("decoy").join(wrap_file), 0o755);
        }
        std::fs::write(repo.join("path_bin/app.py"), "print(1)\n").unwrap();
        let path_env =
            std::env::join_paths([PathBuf::from("decoy"), repo.join("path_bin")]).unwrap();
        let path_run: Vec<String> = [wrap_arg, "python3", "path_bin/app.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &path_run,
                Some(&[wrap_arg.into()]),
                Some(path_env.as_os_str()),
            )
            .unwrap();
            assert_eq!(
                hidden.names(&repo),
                [PathBuf::from("path_bin")
                    .join("app.py")
                    .to_string_lossy()
                    .into_owned()]
            );
            assert!(repo.join("path_bin").join(wrap_file).is_file());
        }

        // 3. Directory traversed before `..` (`scripts/sub/../wrap.sh`) stays in place while
        // `scripts/sub/greet.py` inside it is still hidden.
        std::fs::create_dir_all(repo.join("scripts/sub")).unwrap();
        std::fs::write(repo.join("scripts/wrap.sh"), "#!/bin/sh\n").unwrap();
        std::fs::write(repo.join("scripts/sub/greet.py"), "print(1)\n").unwrap();
        let dotdot_run: Vec<String> = ["python3", "scripts/sub/greet.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden =
                HiddenOriginal::hide(&repo, &dotdot_run, Some(&["scripts/sub/../wrap.sh".into()]))
                    .unwrap();
            assert_eq!(
                hidden.names(&repo),
                [PathBuf::from("scripts")
                    .join("sub")
                    .join("greet.py")
                    .to_string_lossy()
                    .into_owned()]
            );
            assert!(repo.join("scripts/sub").is_dir());
            assert!(repo.join("scripts/sub/../wrap.sh").is_file());
            assert!(!repo.join("scripts/sub/greet.py").exists());
        }
        // Interrupted hide leaving `scripts/sub/greet.py.rust-anything-hidden` is refused via
        // `traversed_dirs` even if `run` no longer reaches `scripts/sub` directly.
        std::mem::forget(
            HiddenOriginal::hide(&repo, &dotdot_run, Some(&["scripts/sub/../wrap.sh".into()]))
                .unwrap(),
        );
        let traversed_err = HiddenOriginal::hide(
            &repo,
            &["python3".into(), "other.py".into()],
            Some(&["scripts/sub/../wrap.sh".into()]),
        )
        .err()
        .expect("interrupted hide inside traversed dir must be refused")
        .to_string();
        std::fs::rename(
            repo.join("scripts/sub/greet.py.rust-anything-hidden"),
            repo.join("scripts/sub/greet.py"),
        )
        .unwrap();
        assert!(
            traversed_err.contains("greet.py.rust-anything-hidden"),
            "{traversed_err}"
        );

        // 4. Non-path bare wrapper argument (`--env scripts`) does not disable hiding `scripts/`.
        let arg_run: Vec<String> = ["python3", "scripts/sub/greet.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden = HiddenOriginal::hide(
                &repo,
                &arg_run,
                Some(&["./wrap.sh".into(), "--env".into(), "scripts".into()]),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["scripts"]);
        }

        // 5. Case-insensitive FS (macOS APFS / Windows NTFS): mismatched wrapper case still
        // protects `MixedDir/wrap.sh` while hiding `MixedDir/greet.py`.
        std::fs::create_dir_all(repo.join("MixedDir")).unwrap();
        std::fs::write(repo.join("MixedDir/wrap.sh"), "#!/bin/sh\n").unwrap();
        std::fs::write(repo.join("MixedDir/greet.py"), "print(1)\n").unwrap();
        if repo.join("mixeddir/wrap.sh").exists() {
            let mixed_run: Vec<String> =
                ["python3", "MixedDir/greet.py"].map(String::from).to_vec();
            let hidden =
                HiddenOriginal::hide(&repo, &mixed_run, Some(&["mixeddir/wrap.sh".into()]))
                    .unwrap();
            assert_eq!(
                hidden.names(&repo),
                [PathBuf::from("MixedDir")
                    .join("greet.py")
                    .to_string_lossy()
                    .into_owned()]
            );
            assert!(repo.join("MixedDir/wrap.sh").is_file());
        }

        std::fs::remove_dir_all(&outside).unwrap();
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[cfg(unix)]
    fn set_exec_mode(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn hidden_original_protects_wrappers_from_case_effective_path() {
        let repo = crate::app::temp_dir("lift-hide-case-path").unwrap();
        let outside = crate::app::temp_dir("lift-hide-case-path-out").unwrap();
        let repo = repo.canonical().unwrap();
        let outside = outside.canonical().unwrap();
        let cases_dir = repo.join(crate::app::CASES_DIR);
        std::fs::create_dir_all(&cases_dir).unwrap();
        std::fs::create_dir_all(repo.join("scripts")).unwrap();
        std::fs::create_dir_all(repo.join("tools")).unwrap();

        #[cfg(windows)]
        let (wrap_arg, wrap_file) = ("my-wrap", "my-wrap.cmd");
        #[cfg(not(windows))]
        let (wrap_arg, wrap_file) = ("my-wrap", "my-wrap");

        let scripts_wrap = repo.join("scripts").join(wrap_file);
        let tools_wrap = repo.join("tools").join(wrap_file);
        let outside_wrap = outside.join(wrap_file);
        std::fs::write(&scripts_wrap, "#!/bin/sh\n").unwrap();
        std::fs::write(&tools_wrap, "#!/bin/sh\n").unwrap();
        std::fs::write(&outside_wrap, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            set_exec_mode(&scripts_wrap, 0o755);
            set_exec_mode(&tools_wrap, 0o755);
            set_exec_mode(&outside_wrap, 0o755);
        }
        std::fs::write(repo.join("scripts/app.py"), "print(1)\n").unwrap();
        std::fs::write(repo.join("tools/helper.py"), "print(2)\n").unwrap();

        std::fs::write(
            cases_dir.join(crate::app::CONFIG_FILE),
            format!(
                r#"{{"schema":"s","name":"demo","run":["{wrap_arg}","python3","scripts/app.py","tools/helper.py"]}}"#
            ),
        )
        .unwrap();
        let toml_path = |p: &Path| serde_json::to_string(&p.to_string_lossy().as_ref()).unwrap();

        // 1. Positive: union of `env.add.PATH` from a case, `inherit=false` + `remove` overridden
        // by `env.add.PATH`, and a case inheriting parent `PATH` protects both wrappers.
        std::fs::write(
            cases_dir.join("case_override.toml"),
            format!(
                "args = [\"a\"]\nenv.add.PATH = {}\n",
                toml_path(&repo.join("scripts"))
            ),
        )
        .unwrap();
        std::fs::write(cases_dir.join("case_inherit.toml"), "args = [\"b\"]\n").unwrap();
        std::fs::write(
            cases_dir.join("case_clear_then_add.toml"),
            format!(
                "args = [\"c\"]\n[env]\ninherit = false\nremove = [\"PATH\"]\n[env.add]\nPATH = {}\n",
                toml_path(&repo.join("scripts"))
            ),
        )
        .unwrap();

        let parent_tools = std::env::join_paths([repo.join("tools")]).unwrap();
        let run: Vec<String> = [wrap_arg, "python3", "scripts/app.py", "tools/helper.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&[wrap_arg.into()]),
                Some(parent_tools.as_os_str()),
            )
            .unwrap();
            assert_eq!(
                hidden.names(&repo),
                [
                    PathBuf::from("scripts")
                        .join("app.py")
                        .to_string_lossy()
                        .into_owned(),
                    PathBuf::from("tools")
                        .join("helper.py")
                        .to_string_lossy()
                        .into_owned(),
                ]
            );
            assert!(scripts_wrap.is_file());
            assert!(tools_wrap.is_file());
        }

        // 2. Negative control: when every case overrides `PATH` to an external directory, an
        // unused in-repo wrapper on the parent `PATH` must NOT prevent hiding `scripts/`.
        std::fs::remove_file(cases_dir.join("case_override.toml")).unwrap();
        std::fs::remove_file(cases_dir.join("case_inherit.toml")).unwrap();
        std::fs::remove_file(cases_dir.join("case_clear_then_add.toml")).unwrap();
        std::fs::write(
            cases_dir.join("case_external.toml"),
            format!(
                "args = [\"a\"]\n[env.add]\nPATH = {}\n",
                toml_path(&outside)
            ),
        )
        .unwrap();
        let parent_scripts = std::env::join_paths([repo.join("scripts")]).unwrap();
        let single_run: Vec<String> = [wrap_arg, "python3", "scripts/app.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &single_run,
                Some(&[wrap_arg.into()]),
                Some(parent_scripts.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["scripts"]);
        }

        // 3. Unix negative control: when every case removes `PATH` or sets `inherit = false`
        // without re-adding `PATH`, parent `PATH` is not used on Unix.
        #[cfg(not(windows))]
        {
            std::fs::remove_file(cases_dir.join("case_external.toml")).unwrap();
            std::fs::write(
                cases_dir.join("case_removed.toml"),
                "args = [\"a\"]\n[env]\nremove = [\"PATH\"]\n",
            )
            .unwrap();
            std::fs::write(
                cases_dir.join("case_no_inherit.toml"),
                "args = [\"b\"]\n[env]\ninherit = false\n",
            )
            .unwrap();
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &single_run,
                Some(&[wrap_arg.into()]),
                Some(parent_scripts.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["scripts"]);
        }

        // 4. Windows fallback: `std::process::Command` still searches `parent_path` after
        // `child_path` and native dirs, both for bare names (`.exe` before `.cmd`/`.bat`) and
        // explicit extensions (`.cmd` / `.exe`).
        #[cfg(windows)]
        {
            let empty_outside = outside.join("empty");
            std::fs::create_dir_all(&empty_outside).unwrap();
            std::fs::write(
                cases_dir.join("case_external.toml"),
                format!(
                    "args = [\"a\"]\n[env.add]\nPATH = {}\n",
                    toml_path(&empty_outside)
                ),
            )
            .unwrap();
            let tools_exe = repo.join("tools/my-wrap.exe");
            std::fs::write(&tools_exe, "exe\n").unwrap();
            let expected_helper = PathBuf::from("tools")
                .join("helper.py")
                .to_string_lossy()
                .into_owned();
            let bare_tools_run: Vec<String> = ["my-wrap", "python3", "tools/helper.py"]
                .map(String::from)
                .to_vec();
            {
                let hidden = HiddenOriginal::hide_with_path(
                    &repo,
                    &bare_tools_run,
                    Some(&["my-wrap".into()]),
                    Some(parent_tools.as_os_str()),
                )
                .unwrap();
                assert_eq!(hidden.names(&repo), [expected_helper.as_str()]);
                assert!(tools_exe.is_file());
            }
            for ext_wrap in ["my-wrap.cmd", "my-wrap.exe"] {
                let ext_run: Vec<String> = [ext_wrap, "python3", "tools/helper.py"]
                    .map(String::from)
                    .to_vec();
                let hidden = HiddenOriginal::hide_with_path(
                    &repo,
                    &ext_run,
                    Some(&[ext_wrap.into()]),
                    Some(parent_tools.as_os_str()),
                )
                .unwrap();
                assert_eq!(hidden.names(&repo), [expected_helper.as_str()]);
                assert!(repo.join("tools").join(ext_wrap).is_file());
            }

            // Mixed-case `PATH` and `Path` in `env.add`: `Path` wins in `BTreeMap` / `Command::envs`
            // order, so wrapper protection protects `scripts/my-wrap.cmd` when `Path = scripts` and
            // hides all of `scripts/` when `Path = outside`.
            std::fs::remove_file(cases_dir.join("case_external.toml")).unwrap();
            std::fs::write(
                cases_dir.join("case_mixed_case.toml"),
                format!(
                    "args = [\"a\"]\n[env.add]\nPATH = {}\nPath = {}\n",
                    toml_path(&outside),
                    toml_path(&repo.join("scripts")),
                ),
            )
            .unwrap();
            {
                let hidden = HiddenOriginal::hide_with_path(
                    &repo,
                    &single_run,
                    Some(&["my-wrap".into()]),
                    Some(outside.as_os_str()),
                )
                .unwrap();
                assert_eq!(
                    hidden.names(&repo),
                    [PathBuf::from("scripts")
                        .join("app.py")
                        .to_string_lossy()
                        .into_owned()]
                );
                assert!(scripts_wrap.is_file());
            }
            std::fs::write(
                cases_dir.join("case_mixed_case.toml"),
                format!(
                    "args = [\"a\"]\n[env.add]\nPATH = {}\nPath = {}\n",
                    toml_path(&repo.join("scripts")),
                    toml_path(&outside),
                ),
            )
            .unwrap();
            {
                let hidden = HiddenOriginal::hide_with_path(
                    &repo,
                    &single_run,
                    Some(&["my-wrap".into()]),
                    Some(parent_scripts.as_os_str()),
                )
                .unwrap();
                assert_eq!(hidden.names(&repo), ["scripts"]);
            }
        }

        std::fs::remove_dir_all(&outside).unwrap();
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn hidden_original_preserves_path_order_for_http_replay_cwd() {
        let repo = crate::app::temp_dir("lift-hide-http-cwd").unwrap();
        let outside = crate::app::temp_dir("lift-hide-http-cwd-out").unwrap();
        let repo = repo.canonical().unwrap();
        let outside = outside.canonical().unwrap();
        let cases_dir = repo.join(crate::app::CASES_DIR);
        std::fs::create_dir_all(&cases_dir).unwrap();
        std::fs::create_dir_all(repo.join("bin")).unwrap();
        std::fs::create_dir_all(repo.join("alt_bin")).unwrap();

        let repo_wrap = repo.join("bin/wrap");
        let alt_wrap = repo.join("alt_bin/wrap");
        let outside_wrap = outside.join("wrap");
        std::fs::write(&repo_wrap, "#!/bin/sh\n").unwrap();
        std::fs::write(&alt_wrap, "#!/bin/sh\n").unwrap();
        std::fs::write(&outside_wrap, "#!/bin/sh\n").unwrap();
        set_exec_mode(&repo_wrap, 0o755);
        set_exec_mode(&alt_wrap, 0o755);
        set_exec_mode(&outside_wrap, 0o755);
        std::fs::write(repo.join("bin/app.py"), "print(1)\n").unwrap();
        std::fs::write(repo.join("alt_bin/app.py"), "print(2)\n").unwrap();

        // 1. Positive: HTTP replay without `--fresh` runs with `cwd = repo`, so `PATH=bin:/outside`
        // launches `/repo/bin/wrap` before `/outside/wrap` and must keep `/repo/bin/wrap` in place.
        std::fs::write(
            cases_dir.join(crate::app::CONFIG_FILE),
            r#"{"schema":"s","name":"srv","run":["wrap","python3","bin/app.py"],"http":{}}"#,
        )
        .unwrap();
        let rel_first = std::env::join_paths([PathBuf::from("bin"), outside.clone()]).unwrap();
        let run: Vec<String> = ["wrap", "python3", "bin/app.py"].map(String::from).to_vec();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(rel_first.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["bin/app.py"]);
            assert!(repo_wrap.is_file());
        }

        // 2. Negative control: reversing to `PATH=/outside:bin` resolves `/outside/wrap` first,
        // so all of `bin/` is hidden.
        let abs_first = std::env::join_paths([outside.clone(), PathBuf::from("bin")]).unwrap();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(abs_first.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["bin"]);
        }

        // 3. Negative control: HTTP replay WITH `--fresh` runs in a sandbox `cwd` (not `repo`), so
        // relative `bin` must not shadow an absolute in-repo `alt_bin` entry, nor protect `bin/`
        // when `/outside` follows it.
        std::fs::write(
            cases_dir.join(crate::app::CONFIG_FILE),
            r#"{"schema":"s","name":"srv","run":["wrap","python3","alt_bin/app.py"],"http":{"fresh":["data"]}}"#,
        )
        .unwrap();
        let fresh_path =
            std::env::join_paths([PathBuf::from("bin"), repo.join("alt_bin")]).unwrap();
        let alt_run: Vec<String> = ["wrap", "python3", "alt_bin/app.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &alt_run,
                Some(&["wrap".into()]),
                Some(fresh_path.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["alt_bin/app.py"]);
            assert!(alt_wrap.is_file());
        }
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(rel_first.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["bin"]);
        }

        std::fs::remove_dir_all(&outside).unwrap();
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn unknown_case_cwd_skips_non_executable_relative_candidates() {
        let dir = crate::app::temp_dir("lift-relative-candidate").unwrap();
        let wrapper = dir.join("wrap");
        std::fs::write(&wrapper, "#!/bin/sh\n").unwrap();
        set_exec_mode(&wrapper, 0o644);
        let relative = Path::new("../..").join(dir.file_name().unwrap());
        let resolve = || {
            resolve_path_executables(
                "wrap",
                None,
                Some(relative.as_os_str()),
                &app::CasePath::Inherit,
            )
        };
        assert!(resolve().is_empty());
        set_exec_mode(&wrapper, 0o755);
        assert_eq!(resolve(), vec![wrapper]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn hidden_original_skips_non_executable_unix_path_candidates() {
        use std::os::unix::fs::symlink;

        let repo = crate::app::temp_dir("lift-hide-unix-exec").unwrap();
        let outside = crate::app::temp_dir("lift-hide-unix-exec-out").unwrap();
        let repo = repo.canonical().unwrap();
        let outside = outside.canonical().unwrap();
        std::fs::create_dir_all(repo.join("bin")).unwrap();
        std::fs::create_dir_all(repo.join("links")).unwrap();
        std::fs::create_dir_all(repo.join("targets")).unwrap();
        std::fs::create_dir_all(outside.join("bad_links")).unwrap();

        let non_exec = outside.join("wrap");
        std::fs::write(&non_exec, "#!/bin/sh\n").unwrap();
        set_exec_mode(&non_exec, 0o644);

        let repo_wrap = repo.join("bin/wrap");
        std::fs::write(&repo_wrap, "#!/bin/sh\n").unwrap();
        set_exec_mode(&repo_wrap, 0o755);
        std::fs::write(repo.join("bin/app.py"), "print(1)\n").unwrap();

        // 1. Positive: non-executable file earlier on `PATH` is skipped so executable
        // `/repo/bin/wrap` stays protected.
        let path_env = std::env::join_paths([&outside, &repo.join("bin")]).unwrap();
        let run: Vec<String> = ["wrap", "python3", "bin/app.py"].map(String::from).to_vec();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(path_env.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["bin/app.py"]);
            assert!(repo_wrap.is_file());
        }

        // 2. Positive: symlink to non-executable target is skipped, while symlink to executable
        // target is matched via `fs::metadata` and protects every in-repo hop.
        symlink(&non_exec, outside.join("bad_links/wrap")).unwrap();
        let exec_target = repo.join("targets/exec-wrap");
        std::fs::write(&exec_target, "#!/bin/sh\n").unwrap();
        set_exec_mode(&exec_target, 0o755);
        symlink("../targets/exec-wrap", repo.join("links/wrap")).unwrap();
        std::fs::write(repo.join("links/app.py"), "print(1)\n").unwrap();
        std::fs::write(repo.join("targets/other.py"), "print(2)\n").unwrap();
        let link_path =
            std::env::join_paths([outside.join("bad_links"), repo.join("links")]).unwrap();
        let link_run: Vec<String> = ["wrap", "python3", "links/app.py", "targets/other.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &link_run,
                Some(&["wrap".into()]),
                Some(link_path.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["links/app.py", "targets/other.py"]);
            assert!(repo.join("links/wrap").symlink_metadata().is_ok());
            assert!(exec_target.is_file());
        }

        // 3. Positive (non-root): a file whose owner lacks execute permission (`0o611`, execute
        // only for group/other) fails `Command::spawn` with `EACCES`, so it must be skipped in
        // favor of `/repo/bin/wrap`.
        if !rustix::process::geteuid().is_root() {
            set_exec_mode(&non_exec, 0o611);
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(path_env.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["bin/app.py"]);
            assert!(repo_wrap.is_file());
        }

        // 4. Negative control: once the earlier external candidate is executable, it shadows
        // `/repo/bin/wrap` and all of `bin/` is hidden.
        set_exec_mode(&non_exec, 0o755);
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(path_env.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["bin"]);
        }

        std::fs::remove_dir_all(&outside).unwrap();
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn hidden_original_skips_unix_shebang_with_missing_or_non_executable_interpreter() {
        let repo = crate::app::temp_dir("lift-hide-unix-shebang").unwrap();
        let outside = crate::app::temp_dir("lift-hide-unix-shebang-out").unwrap();
        let repo = repo.canonical().unwrap();
        let outside = outside.canonical().unwrap();
        let cases_dir = repo.join(crate::app::CASES_DIR);
        std::fs::create_dir_all(&cases_dir).unwrap();
        std::fs::create_dir_all(repo.join("bin")).unwrap();
        std::fs::create_dir_all(repo.join("rel")).unwrap();
        std::fs::create_dir_all(outside.join("interp_dir")).unwrap();

        let decoy = outside.join("wrap");
        let repo_wrap = repo.join("bin/wrap");
        let install_script = |target: &std::path::Path, text: &str| {
            let source = outside.join("source.txt");
            std::fs::write(&source, text).unwrap();
            if target.exists() {
                std::fs::remove_file(target).unwrap();
            }
            assert!(
                std::process::Command::new("cp")
                    .arg(source)
                    .arg(target)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        install_script(&repo_wrap, "#!/bin/sh\necho repo-wrap\n");
        set_exec_mode(&repo_wrap, 0o755);
        std::fs::write(repo.join("bin/app.py"), "print(1)\n").unwrap();

        let noexec_interp = outside.join("noexec-interp");
        std::fs::write(&noexec_interp, "#!/bin/sh\n").unwrap();
        set_exec_mode(&noexec_interp, 0o644);

        let path_env = std::env::join_paths([&outside, &repo.join("bin")]).unwrap();
        let run: Vec<String> = ["wrap", "python3", "bin/app.py"].map(String::from).to_vec();

        let relative = std::path::Path::new("../..")
            .join(repo.file_name().unwrap())
            .join("bin");
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(relative.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["bin/app.py"]);
            assert!(repo_wrap.is_file());
        }

        // 1. Positive: decoy scripts whose shebang interpreter is missing, non-executable, a
        // directory, or has a CRLF line ending fail `execve` with `ENOENT`/`EACCES`, so `Command`
        // skips them and runs `/repo/bin/wrap` — which must stay protected.
        let broken_shebangs = [
            #[cfg(target_os = "linux")]
            format!("#!/no/such/interpreter {}\n", "x".repeat(400)),
            format!("#!{}/missing-interp\necho decoy\n", outside.display()),
            format!("#!{}\necho decoy\n", noexec_interp.display()),
            format!("#!{}/interp_dir\necho decoy\n", outside.display()),
            "#!/bin/sh\r\necho decoy\n".to_string(),
        ];
        for shebang in &broken_shebangs {
            install_script(&decoy, shebang);
            set_exec_mode(&decoy, 0o755);
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(path_env.as_os_str()),
            )
            .unwrap();
            assert_eq!(
                hidden.names(&repo),
                ["bin/app.py"],
                "failed for shebang {shebang:?}"
            );
            assert!(repo_wrap.is_file());
            let out = std::process::Command::new("wrap")
                .env("PATH", &path_env)
                .output()
                .unwrap();
            assert!(out.status.success());
            assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "repo-wrap");
        }

        // 2. Negative controls: a decoy with a valid shebang (including spaces + arg) or an empty
        // shebang (terminal `ENOEXEC` / `/bin/sh` stop) prevents `Command` from falling through to
        // `repo-wrap`, so `bin/` is hidden.
        for (runnable, expect_decoy_stdout) in [
            ("#! \t /bin/sh -e\necho decoy\n", true),
            ("#!\necho decoy\n", false),
        ] {
            install_script(&decoy, runnable);
            set_exec_mode(&decoy, 0o755);
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(path_env.as_os_str()),
            )
            .unwrap();
            assert_eq!(
                hidden.names(&repo),
                ["bin"],
                "decoy should shadow repo/bin/wrap for {runnable:?}"
            );
            let out = std::process::Command::new("wrap")
                .env("PATH", &path_env)
                .output();
            if expect_decoy_stdout {
                let out = out.unwrap();
                assert!(out.status.success());
                assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "decoy");
            } else if let Ok(out) = out {
                assert_ne!(String::from_utf8_lossy(&out.stdout).trim(), "repo-wrap");
            }
        }

        // 2b. Execute-only (`0o111`) decoy cannot be opened to inspect a shebang; conservatively
        // treat it as a match (just as `Command` stops there for ELF/Mach-O or unreadable scripts).
        if !rustix::process::geteuid().is_root() {
            std::fs::write(&decoy, "#!/bin/sh\necho decoy\n").unwrap();
            set_exec_mode(&decoy, 0o111);
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(path_env.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["bin"]);
            set_exec_mode(&decoy, 0o755);
        }

        // 3. Relative shebang with unknown CLI sandbox `cwd`: protect uncertain candidate AND keep
        // scanning for the fallback wrapper so neither is lost.
        let rel_wrap = repo.join("rel/wrap");
        std::fs::write(&rel_wrap, "#!./maybe-local-interp\necho rel\n").unwrap();
        set_exec_mode(&rel_wrap, 0o755);
        std::fs::write(repo.join("rel/helper.py"), "print(2)\n").unwrap();
        let rel_then_bin = std::env::join_paths([repo.join("rel"), repo.join("bin")]).unwrap();
        let both_run: Vec<String> = ["wrap", "python3", "rel/helper.py", "bin/app.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &both_run,
                Some(&["wrap".into()]),
                Some(rel_then_bin.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["rel/helper.py", "bin/app.py"]);
            assert!(rel_wrap.is_file());
            assert!(repo_wrap.is_file());
        }

        // 4. Relative shebang with known HTTP `cwd = repo` (no `--fresh`): resolve against `repo`,
        // and protect an in-repo interpreter referenced by the selected wrapper.
        std::fs::write(
            cases_dir.join(crate::app::CONFIG_FILE),
            r#"{"schema":"s","name":"srv","run":["wrap","python3","bin/app.py"],"http":{}}"#,
        )
        .unwrap();
        std::fs::write(&decoy, "#!./tools/local-interp\necho decoy\n").unwrap();
        set_exec_mode(&decoy, 0o755);
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &run,
                Some(&["wrap".into()]),
                Some(path_env.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["bin/app.py"]);
            assert!(repo_wrap.is_file());
        }
        std::fs::create_dir_all(repo.join("tools")).unwrap();
        let local_interp = repo.join("tools/local-interp");
        std::fs::write(&local_interp, "#!/bin/sh\n").unwrap();
        set_exec_mode(&local_interp, 0o755);
        std::fs::write(repo.join("tools/original.py"), "print(3)\n").unwrap();
        let interp_run: Vec<String> = ["wrap", "python3", "bin/app.py", "tools/original.py"]
            .map(String::from)
            .to_vec();
        {
            let hidden = HiddenOriginal::hide_with_path(
                &repo,
                &interp_run,
                Some(&["wrap".into()]),
                Some(path_env.as_os_str()),
            )
            .unwrap();
            assert_eq!(hidden.names(&repo), ["bin", "tools/original.py"]);
            assert!(local_interp.is_file());
        }

        std::fs::remove_dir_all(&outside).unwrap();
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn replay_line_says_which_recorded_files_stay_for_the_wrapper() {
        let repo = crate::app::temp_dir("lift-hide-kept").unwrap();
        let repo = repo.canonical().unwrap();
        for dir in ["greet", "src"] {
            std::fs::create_dir_all(repo.join(dir)).unwrap();
        }
        for file in [
            "wrap.sh",
            "greet.py",
            "greet/wrap.sh",
            "greet/__main__.py",
            "src/cli.py",
        ] {
            std::fs::write(repo.join(file), "").unwrap();
        }
        let line = |run: &str, wrapper: &str| {
            let words = |text: &str| crate::app::shell_split(text).unwrap();
            let hidden = HiddenOriginal::hide(&repo, &words(run), Some(&words(wrapper))).unwrap();
            replay_detail(
                1,
                1,
                &hidden.names(&repo),
                &relative_to(&repo, &hidden.kept),
                Some(0),
                Some(wrapper),
            )
            .replace('\\', "/")
        };
        for (run, wrapper, expected) in [
            (
                "./wrap.sh python3 greet.py",
                "./wrap.sh",
                "the original hidden except what the wrapper needs (moved away for the run: greet.py; kept in place: wrap.sh)",
            ),
            (
                "greet/wrap.sh python3 ./greet",
                "greet/wrap.sh",
                "the original not hidden (the wrapper needs every path the recorded command names: greet/wrap.sh, greet)",
            ),
            (
                "./wrap.sh python3 greet.py",
                "sh -c 'exec python3 \"$0\"' ./greet.py",
                "the original hidden except what the wrapper needs (moved away for the run: wrap.sh; kept in place: greet.py)",
            ),
            (
                "./wrap.sh ./src python3 src/cli.py",
                "./wrap.sh ./src",
                "the original hidden except what the wrapper needs (moved away for the run: src/cli.py; kept in place: wrap.sh, src)",
            ),
        ] {
            let line = line(run, wrapper);
            assert!(line.contains(expected), "{line}");
        }
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn wrapper_lifted_cases_test_is_ignored_and_preserved_across_rerecord() {
        let test = cases_test_rs_with_wrapper(
            "greet",
            "greet-app",
            &[],
            None,
            Some("./with-home.sh"),
            true,
        );
        assert!(test.contains("#[ignore ="), "{test}");
        assert!(test.contains("./with-home.sh"), "{test}");
        assert!(test.contains("rust-anything app replay"), "{test}");
        assert!(!test.contains("trycmd::TestCases"), "{test}");

        let both = cases_test_rs_with_wrapper(
            "greet",
            "greet-app",
            &[],
            Some("sh reset.sh"),
            Some("./with-home.sh"),
            false,
        );
        assert!(
            both.contains("--db-reset") && both.contains("./with-home.sh"),
            "{both}"
        );

        let repo = crate::app::temp_dir("lift-refresh-wrapper").unwrap();
        let app_dir = repo.join(APP_DIR);
        let cases = repo.join(crate::app::CASES_DIR);
        std::fs::create_dir_all(app_dir.join("tests")).unwrap();
        std::fs::create_dir_all(&cases).unwrap();
        std::fs::write(
            app_dir.join("Cargo.toml"),
            "[package]\nname = \"greet-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(
            app_dir.join(STATE_FILE),
            "{\"schema\":\"rust-anything/front-door@1\",\"name\":\"greet\",\"commands\":[],\"units\":[],\"lifted\":true,\"kind\":\"cli\",\"wrapper\":\"./with-home.sh\"}\n",
        )
        .unwrap();
        std::fs::write(
            cases.join(crate::app::CONFIG_FILE),
            r#"{"schema":"s","name":"greet","run":["./with-home.sh","python3","greet.py"],"fresh":["home"]}"#,
        )
        .unwrap();
        let test_path = app_dir.join(CASES_TEST);
        std::fs::write(&test_path, &test).unwrap();
        assert_eq!(refresh_cases_test(&repo).unwrap(), Some(0));
        let after = std::fs::read_to_string(&test_path).unwrap();
        assert!(after.contains("#[ignore ="), "{after}");
        assert!(after.contains("./with-home.sh"), "{after}");
        assert!(!after.contains("trycmd::TestCases"), "{after}");

        let quoted = r#"./wrap.sh --label "some value""#;
        std::fs::write(
            app_dir.join(STATE_FILE),
            "{\"schema\":\"rust-anything/front-door@1\",\"name\":\"greet\",\"commands\":[],\"units\":[],\"lifted\":true,\"kind\":\"cli\",\"wrapper\":\"./wrap.sh --label \\\"some value\\\"\"}\n",
        )
        .unwrap();
        let quoted_test =
            cases_test_rs_with_wrapper("greet", "greet-app", &[], None, Some(quoted), true);
        std::fs::write(&test_path, &quoted_test).unwrap();
        assert_eq!(refresh_cases_test(&repo).unwrap(), Some(0));
        let quoted_after = std::fs::read_to_string(&test_path).unwrap();
        assert!(
            quoted_after.contains(r#"--build './wrap.sh --label \"some value\" <the binary>'"#),
            "{quoted_after}"
        );
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn library_lift_refuses_wrapper_option() {
        let repo = crate::app::temp_dir("lift-library-wrapper").unwrap();
        let app_dir = repo.join(APP_DIR);
        std::fs::create_dir_all(&app_dir).unwrap();
        std::fs::write(
            app_dir.join(STATE_FILE),
            "{\"schema\":\"rust-anything/front-door@1\",\"name\":\"mylib\",\"commands\":[],\"units\":[],\"lifted\":false,\"kind\":\"library\"}\n",
        )
        .unwrap();
        let err = lift(&LiftOptions {
            repo: &repo,
            wrapper: Some("./wrap.sh"),
        })
        .unwrap_err()
        .to_string();
        std::fs::remove_dir_all(&repo).unwrap();
        assert!(
            err.contains("is a library") && err.contains("--wrapper"),
            "{err}"
        );
    }
}

#[cfg(test)]
mod fresh_cases_tests {
    //! Issue #2123: a recording made with `--fresh` starts every case from `app-cases/files`, and
    //! the lifted trycmd test has to start them from it too.
    use super::*;

    mod helper {
        include!("lift_fresh_cases.rs.in");
    }

    #[test]
    fn fs_remove_outside_the_cases_folder_deletes_nothing() {
        let root = crate::app::temp_dir("fresh-remove-outside").unwrap();
        let victim = root.join("outside");
        std::fs::create_dir_all(&victim).unwrap();
        std::fs::write(victim.join("keep.txt"), "keep").unwrap();
        let from = root.join("app-cases");
        std::fs::create_dir_all(from.join("files")).unwrap();
        std::fs::write(from.join("files/a.txt"), "a").unwrap();
        std::fs::write(
            from.join("case.toml"),
            format!(
                "bin.name = \"tool\"\nargs = []\nfs.remove = [{:?}]\n",
                victim.to_str().unwrap()
            ),
        )
        .unwrap();
        let _ = helper::stage_fresh_cases(&from, &root.join("staged"));
        assert!(
            victim.join("keep.txt").is_file(),
            "fs.remove deleted a folder outside the cases folder"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn each_case_starts_from_the_snapshot_less_its_removes_with_its_own_files_over_it() {
        let root = crate::app::temp_dir("lift-fresh-stage").unwrap();
        let from = root.join("app-cases");
        write(&from.join("files/config.txt"), "name = demo\n");
        write(&from.join("files/keep.txt"), "same\n");
        write(&from.join("files/stale/old.txt"), "old\n");
        // As `app record` writes them: no `fs.base`, and `fs.base` with `fs.remove`.
        write(
            &from.join("build.toml"),
            "bin.name = \"tool\"\nargs = []\nstatus.code = 0\nfs.sandbox = true\n",
        );
        write(&from.join("build.stdout"), "name = demo\n");
        write(
            &from.join("no-config.toml"),
            "bin.name = \"tool\"\r\nargs = [\"x\"]\r\nfs.sandbox = true\r\nfs.base = \"no-config.in\"\r\nfs.remove = [\"config.txt\", 'stale']\r\n",
        );
        write(&from.join("no-config.in/extra.txt"), "x\n");
        write(&from.join("no-config.in/keep.txt"), "the case's own\n");
        // A comment after the table header still names the `fs` table.
        write(
            &from.join("commented.toml"),
            "bin.name = \"tool\"\n[fs] # filesystem\nsandbox = true\nremove = [\"config.txt\"]\n",
        );
        // A multiline stdin whose lines read like an `[fs]` table is the case's input, not its table.
        write(
            &from.join("quoted.toml"),
            "bin.name = \"tool\"\nstdin = \"\"\"\n[fs] # note\nbase = \"common\"\n\"\"\"\nfs.sandbox = true\n",
        );
        // A delimiter in a comment or a one-line string opens no multiline string.
        write(
            &from.join("noted.toml"),
            "bin.name = \"tool\"\n# note \"\"\"\nargs = [\"it's '''\"]\nfs.sandbox = true\nfs.remove = [\"config.txt\"]\n",
        );
        // Inside a basic multiline string, `'''` is text: only `"""` closes it.
        write(
            &from.join("marker.toml"),
            "bin.name = \"tool\"\nstdin = \"\"\"The marker ''' is text\nhello\n\"\"\"\nfs.sandbox = true\nfs.remove = [\"config.txt\"]\n",
        );
        // Written by hand: an `[fs]` table naming a folder other cases may share.
        write(
            &from.join("shared.toml"),
            "bin.name = \"tool\"\n\n[fs]\nsandbox = true\nbase = \"common\" # by hand\n",
        );
        write(&from.join("common/input.txt"), "shared\n");

        let to = root.join("staged");
        helper::stage_fresh_cases(&from, &to).unwrap();
        let read = |p: &str| std::fs::read_to_string(to.join(p)).ok();

        assert_eq!(
            read("build.in/config.txt").as_deref(),
            Some("name = demo\n")
        );
        assert_eq!(read("build.in/stale/old.txt").as_deref(), Some("old\n"));
        assert_eq!(read("build.toml"), read("../app-cases/build.toml"));

        assert_eq!(
            read("no-config.in/config.txt"),
            None,
            "removed before the case runs"
        );
        assert!(!to.join("no-config.in/stale").exists(), "a removed folder");
        assert_eq!(read("no-config.in/extra.txt").as_deref(), Some("x\n"));
        assert_eq!(
            read("no-config.in/keep.txt").as_deref(),
            Some("the case's own\n"),
            "the case's own files go over the snapshot"
        );

        assert_eq!(
            read("commented.in/config.txt"),
            None,
            "{:?}",
            read("commented.toml")
        );
        assert_eq!(read("commented.in/keep.txt").as_deref(), Some("same\n"));
        assert_eq!(read("quoted.toml"), read("../app-cases/quoted.toml"));
        assert_eq!(
            read("noted.in/config.txt"),
            None,
            "{:?}",
            read("noted.toml")
        );
        assert_eq!(
            read("marker.in/config.txt"),
            None,
            "{:?}",
            read("marker.toml")
        );
        assert_eq!(read("quoted.in/keep.txt").as_deref(), Some("same\n"));
        assert_eq!(
            read("shared.in/config.txt").as_deref(),
            Some("name = demo\n")
        );
        assert_eq!(read("shared.in/input.txt").as_deref(), Some("shared\n"));
        let shared = read("shared.toml").unwrap();
        assert!(shared.contains("\nbase = \"shared.in\"\n"), "{shared}");
        assert!(!shared.contains("common"), "{shared}");

        // The recording itself is left as it was.
        assert!(!from.join("build.in").exists());
        assert_eq!(
            std::fs::read_to_string(from.join("shared.toml")).unwrap(),
            "bin.name = \"tool\"\n\n[fs]\nsandbox = true\nbase = \"common\" # by hand\n"
        );
        // A second run starts again from the recording, not from what the first one staged.
        helper::stage_fresh_cases(&from, &to).unwrap();
        assert_eq!(read("no-config.in/config.txt"), None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_lifted_test_of_a_fresh_recording_runs_the_staged_copy() {
        let slow = "listing".to_string();
        let test = cases_test_rs("tool", "tool-app", &[&slow], None, true);
        assert!(test.contains("let cases = fresh_cases();"), "{test}");
        assert!(test.contains(".case(cases.join(\"*.toml\"))"), "{test}");
        assert!(
            test.contains(".skip(cases.join(\"listing.toml\"))"),
            "{test}"
        );
        assert!(test.contains("fn fresh_cases() -> StagedCases"), "{test}");
        // Each run stages its own copy and removes it when the test ends, even when a case fails.
        assert!(test.contains("std::process::id()"), "{test}");
        assert!(test.contains("impl Drop for StagedCases"), "{test}");
        assert!(test.contains("pub fn stage_fresh_cases("), "{test}");
        assert!(!test.contains("../app-cases/*.toml"), "{test}");
        // Without `--fresh` the test is the one it always was.
        let plain = cases_test_rs("tool", "tool-app", &[&slow], None, false);
        assert!(plain.contains(".case(\"../app-cases/*.toml\")"), "{plain}");
        assert!(!plain.contains("fresh_cases"), "{plain}");
    }

    #[test]
    fn re_recording_with_fresh_moves_the_lifted_test_to_the_staged_copy_and_keeps_skips() {
        let repo = crate::app::temp_dir("lift-refresh-fresh").unwrap();
        let app_dir = repo.join(APP_DIR);
        let cases = repo.join(crate::app::CASES_DIR);
        std::fs::create_dir_all(app_dir.join("tests")).unwrap();
        std::fs::create_dir_all(&cases).unwrap();
        std::fs::write(
            app_dir.join("Cargo.toml"),
            "[package]\nname = \"tool-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(
            app_dir.join(STATE_FILE),
            "{\"schema\":\"rust-anything/front-door@1\",\"name\":\"tool\",\"commands\":[],\"units\":[],\"lifted\":true,\"kind\":\"cli\"}\n",
        )
        .unwrap();
        std::fs::write(
            cases.join(crate::app::CONFIG_FILE),
            r#"{"schema":"s","name":"tool","run":["x"],"fresh":["fixtures/"],"unordered":{"listing":["stdout"]}}"#,
        )
        .unwrap();
        std::fs::write(cases.join("manual.toml"), "bin.name = \"tool\"\n").unwrap();
        // Lifted before this change: the cases straight from `../app-cases`, a skip added by hand.
        let manual = "manual".to_string();
        let marked: BTreeSet<String> = [manual.clone()].into();
        let test = app_dir.join(CASES_TEST);
        std::fs::write(
            &test,
            cases_test_rs_with_manual("tool", "tool-app", &[&manual], None, &marked, false),
        )
        .unwrap();

        assert_eq!(refresh_cases_test(&repo).unwrap(), Some(2));
        let refreshed = std::fs::read_to_string(&test).unwrap();
        assert!(
            refreshed.contains("let cases = fresh_cases();"),
            "{refreshed}"
        );
        assert!(
            refreshed.contains(".skip(cases.join(\"listing.toml\"))"),
            "{refreshed}"
        );
        let manual_at = refreshed
            .find(MANUAL_SKIP)
            .expect("the hand-added skip stays marked");
        assert!(
            refreshed[manual_at..]
                .trim_start_matches(MANUAL_SKIP)
                .trim_start()
                .starts_with(".skip(cases.join(\"manual.toml\"))"),
            "{refreshed}"
        );
        // The new shape reads as generated: a second refresh keeps it and both skips.
        assert_eq!(refresh_cases_test(&repo).unwrap(), Some(2));
        assert_eq!(std::fs::read_to_string(&test).unwrap(), refreshed);
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn a_fresh_test_lifted_with_the_first_helper_is_refreshed_and_a_hand_edit_is_kept() {
        let repo = crate::app::temp_dir("lift-refresh-fresh-v1").unwrap();
        let app_dir = repo.join(APP_DIR);
        let cases = repo.join(crate::app::CASES_DIR);
        std::fs::create_dir_all(app_dir.join("tests")).unwrap();
        std::fs::create_dir_all(&cases).unwrap();
        std::fs::write(
            app_dir.join("Cargo.toml"),
            "[package]\nname = \"tool-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(
            app_dir.join(STATE_FILE),
            "{\"schema\":\"rust-anything/front-door@1\",\"name\":\"tool\",\"commands\":[],\"units\":[],\"lifted\":true,\"kind\":\"cli\"}\n",
        )
        .unwrap();
        // The new recording adds an unordered case the old test has no skip for.
        std::fs::write(
            cases.join(crate::app::CONFIG_FILE),
            r#"{"schema":"s","name":"tool","run":["x"],"fresh":["fixtures/"],"unordered":{"listing":["stdout"]}}"#,
        )
        .unwrap();
        let first = cases_test_rs("tool", "tool-app", &[], None, true)
            .replace(&fresh_helper(), FRESH_HELPER_BEFORE);
        assert!(
            first.contains("fn fresh_cases() -> std::path::PathBuf"),
            "{first}"
        );
        let test = app_dir.join(CASES_TEST);

        // Edited by hand: left as it is.
        let edited = first.replace(".expect(\"copying", ".expect(\"staging");
        std::fs::write(&test, &edited).unwrap();
        refresh_cases_test(&repo).unwrap();
        assert_eq!(std::fs::read_to_string(&test).unwrap(), edited);

        // As it was lifted: moved to the current helper, with the new skip.
        std::fs::write(&test, &first).unwrap();
        assert_eq!(refresh_cases_test(&repo).unwrap(), Some(1));
        let refreshed = std::fs::read_to_string(&test).unwrap();
        assert!(
            refreshed.contains(".skip(cases.join(\"listing.toml\"))"),
            "{refreshed}"
        );
        assert!(
            refreshed.contains("fn fresh_cases() -> StagedCases"),
            "{refreshed}"
        );
        assert!(!refreshed.contains("-> std::path::PathBuf"), "{refreshed}");
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn a_base_written_with_a_leading_dot_is_still_read() {
        let root = crate::app::temp_dir("fresh-dot-base").unwrap();
        let from = root.join("app-cases");
        write(&from.join("shared.in/a.txt"), "a");
        write(
            &from.join("case.toml"),
            "bin.name = \"tool\"\nargs = []\nfs.base = \"./shared.in\"\n",
        );
        let to = root.join("staged");
        helper::stage_fresh_cases(&from, &to).unwrap();
        assert!(to.join("case.in/a.txt").is_file());
        for base in ["../out", ".", "/etc"] {
            write(
                &from.join("case.toml"),
                &format!("bin.name = \"tool\"\nargs = []\nfs.base = \"{base}\"\n"),
            );
            assert!(helper::stage_fresh_cases(&from, &to).is_err(), "{base}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_fresh_test_lifted_by_6_3_is_refreshed_to_the_guarded_helper() {
        let repo = crate::app::temp_dir("lift-refresh-fresh-v2").unwrap();
        let app_dir = repo.join(APP_DIR);
        let cases = repo.join(crate::app::CASES_DIR);
        std::fs::create_dir_all(app_dir.join("tests")).unwrap();
        std::fs::create_dir_all(&cases).unwrap();
        std::fs::write(
            app_dir.join("Cargo.toml"),
            "[package]\nname = \"tool-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(
            app_dir.join(STATE_FILE),
            "{\"schema\":\"rust-anything/front-door@1\",\"name\":\"tool\",\"commands\":[],\"units\":[],\"lifted\":true,\"kind\":\"cli\"}\n",
        )
        .unwrap();
        std::fs::write(
            cases.join(crate::app::CONFIG_FILE),
            r#"{"schema":"s","name":"tool","run":["x"],"fresh":["fixtures/"],"unordered":{"listing":["stdout"]}}"#,
        )
        .unwrap();
        let lifted = cases_test_rs("tool", "tool-app", &[], None, true).replace(
            &fresh_helper(),
            &format!("\n{FRESH_CASES_FN}\n{FRESH_CASES_V2}"),
        );
        assert!(!lifted.contains("fn inside("), "{lifted}");
        let test = app_dir.join(CASES_TEST);
        std::fs::write(&test, &lifted).unwrap();
        assert_eq!(refresh_cases_test(&repo).unwrap(), Some(1));
        let refreshed = std::fs::read_to_string(&test).unwrap();
        assert!(refreshed.contains("fn inside("), "{refreshed}");
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn path_dependencies_reads_cargo_toml_with_utf8_bom() {
        let scratch = crate::harness::Scratch(crate::app::temp_dir("lift-bom").unwrap());
        let rust_dir = scratch.path().join("rust");
        let root = rust_dir.join("app");
        let dep = rust_dir.join("dep");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&dep).unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "\u{feff}[package]\nname = \"app\"\nversion = \"0.1.0\"\n[dependencies]\ndep = { path = \"../dep\" }\n",
        )
        .unwrap();
        std::fs::write(
            dep.join("Cargo.toml"),
            "[package]\nname = \"dep\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        let deps = path_dependencies(
            &[root.canonicalize().unwrap()],
            &rust_dir.canonicalize().unwrap(),
        );
        assert_eq!(deps, vec![dep.canonicalize().unwrap()]);
    }
}
