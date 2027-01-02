//! `analyze --whole-app`: what a whole-app port needs on top of the unit plan. The app's entry
//! points and shape, every external dependency (imported or declared) with its Rust crate, the
//! port order as pieces (units that import each other move together), and the decisions to put
//! to the user in the grilling round.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use toml_edit::DocumentMut;

use crate::analyze::{Report, Status, crate_for};
use crate::lang::Lang;
use crate::ts::deps::Fit;
use crate::ts::discover::Workspace;

#[derive(Debug, Serialize)]
pub struct WholeApp {
    /// `cli`, `server` or `library`: what the front door has to be.
    pub shape: &'static str,
    pub entry_points: Vec<EntryPoint>,
    /// Every external dependency, imported by a unit or only declared in a manifest.
    pub dependencies: Vec<Dependency>,
    /// The port order: one piece per unit, or one for units that import each other.
    pub pieces: Vec<Piece>,
    /// Questions for the user, numbered, each with a recommended answer.
    pub decisions: Vec<Decision>,
}

/// The whole-app section of the report when there is no whole app to port, in place of the
/// empty one. The heading stays, so the report keeps its shape, and one sentence says what is
/// missing instead of three empty ones: a table with no row, a "Pieces" heading with nothing
/// under it, and a shape decision whose "entered through {}" slot is empty.
pub const NOTHING_TO_PORT: &str = "\n## Whole app\n\nNothing to port: the plan found no entry \
point, no dependency and no unit to order, so there is no whole app to plan yet.\n";

impl WholeApp {
    /// Nothing to report: no entry point, no dependency and no piece. A package with no main
    /// and no server still names itself as the library's entry point, so this is the app the
    /// plan could not read any code of at all.
    pub fn nothing_to_report(&self) -> bool {
        self.entry_points.is_empty() && self.dependencies.is_empty() && self.pieces.is_empty()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EntryPoint {
    /// `cli`, `server` or `library`.
    pub kind: &'static str,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What gave it away: a manifest field, or the code at `path:line`.
    pub evidence: String,
}

#[derive(Debug, Serialize)]
pub struct Dependency {
    /// The manifest's spelling when the library is declared, else the one the code imports.
    pub name: String,
    /// Every spelling of the library, sorted: the names the code imports and the manifest
    /// declares that the crate table resolves to the same row (`yaml`, `pyyaml`).
    pub names: Vec<String>,
    /// Listed in a manifest (package.json, pyproject, go.mod, Gemfile, pom.xml, ...), under any
    /// of `names`.
    pub declared: bool,
    /// Units that import it.
    pub used_by: usize,
    pub crates: Option<&'static str>,
    /// `good`, `partial`, `none`, or `unknown` when no table knows it.
    pub fit: &'static str,
    pub note: &'static str,
    /// Test, build or lint tooling: with no unit importing it, the port asks nothing about it.
    #[serde(skip)]
    pub tooling: bool,
}

#[derive(Debug, Serialize)]
pub struct Piece {
    pub wave: usize,
    pub units: Vec<String>,
    pub loc: usize,
    /// The units import each other: port them together.
    pub tangled: bool,
}

#[derive(Debug, Serialize)]
pub struct Decision {
    pub id: String,
    pub topic: String,
    pub question: String,
    pub recommendation: String,
}

const SERVER: &str = r#"WebApplication\.Create(?:Slim)?Builder|\bHttpListener\(|\.UseKestrel\(|\$_SERVER\[\s*['"]REQUEST_(?:METHOD|URI)|\$_(?:GET|POST)\[|\.listen\(|createServer\(|ListenAndServe|HTTPServer\(|HttpServer\.create|uvicorn\.run|\bapp\.run\(|SpringApplication\.run|TCPServer\.new|WEBrick::HTTPServer|Sinatra::Base|FastAPI\(|Flask\(|\bexpress\(\)|new Hono\(|new Koa\(|new Elysia\(|\blisten\(\s*\w+\s*,\s*\w+\s*\)|\bserve\(\s*listener|\bembeddedServer\(|\brunApplication<|\b(?:Bun|Deno)\.serve\(|\bweb\.run_app\(|[=(,:]\s*get_[aw]sgi_application\(|\.(?:Run|Start|Listen)\(\s*"(?:localhost|\d+(?:\.\d+){3})?:\d+""#;

/// How an app of a web framework starts when it calls none of `SERVER`.
fn framework_pattern(lang: Lang) -> Option<&'static str> {
    Some(match lang {
        Lang::Ts => {
            r"\bNestFactory\.create(?:Microservice)?(?:<[^(]*>)?\(|(?:=>?|\breturn|\bdefault)\s*(?:await\s+)?[Ff]astify(?:<[^(]*>)?\(|\bHapi\.server\(|(?:=>?|\breturn|\bdefault)\s*polka\(|\bnew Polka\(|(?:=>?|\breturn|\bdefault)\s*(?:await\s+)?feathers\(|\bsails\.lift\(|\bnew ApolloServer(?:<[^(]*>)?\(|\bnew RestApplication\(|\bextends\s+(?:\w+\(\s*)*RestApplication\b"
        }
        Lang::Go => {
            r"\b(?:gin\.(?:Default|New)|echo\.New|fiber\.New|iris\.(?:Default|New)|grpc\.NewServer|chi\.New(?:Router|Mux)|mux\.NewRouter|rest\.MustNewServer|buffalo\.New|martini\.(?:Classic|New)|httprouter\.New|macaron\.(?:Classic|New)|kratos\.New)\("
        }
        Lang::Python => {
            r"\b(?:Starlette|Litestar|Quart|Sanic|falcon\.(?:asgi\.)?App|falcon\.API)\(|\bBottle\(\)|\bNinjaAPI\(|\bweb\.Application\(|\bcherrypy\.quickstart\(|\.make_wsgi_app\(|\bdash\.Dash\(|\bDash\(\s*__name__\b|@hug\.(?:get|post|put|patch|delete|get_post|http|call)\(|\bhug\.API\([^()]*\)\.http\b"
        }
        Lang::Ruby => {
            r#"(?m)^require\s+["']sinatra["']|Grape::API|^\s*class\s+[\w:]+\s*<\s*Roda\s*(?:$|[;#])|Hanami::Application|^\s*class\s+[\w:]+\s*<\s*Hanami::App\s*(?:$|[;#])"#
        }
        Lang::Java | Lang::Kotlin => {
            r"\b(?:Javalin\.create\(|Micronaut\.run\(|Quarkus\.(?:run\(\s*(?:\*?\w+\s*)?\)|waitForExit\()|Jooby\.runApp\(|\bextends Jooby\b|spark\.Spark\b|\bSpark\.(?:get|post|put|delete|port)\(|RatpackServer\.(?:start|of)\(|WebServer\.builder\(|Vertx\.vertx\(|Undertow\.builder\()"
        }
        Lang::Php => r"Swoole\\Http\\Server|\bAppFactory::create(?:FromContainer)?\(",
        _ => return None,
    })
}

fn main_pattern(lang: Lang) -> Option<&'static str> {
    Some(match lang {
        Lang::Ts => r"^#!.*\bnode\b",
        Lang::Python => return None,
        Lang::Go => r"^func\s+main\s*\(\s*\)",
        Lang::C => r"\bint\s+main\s*\(",
        Lang::Ruby => {
            r"^#!.*\bruby\b|\bARGV\b|__FILE__\s*==\s*\$(?:0|PROGRAM_NAME)\b|\$(?:0|PROGRAM_NAME)\s*==\s*__FILE__\b"
        }
        Lang::Java => {
            r"\b(?:public\s+(?:(?:final|synchronized|strictfp)\s+)*static|static\s+(?:(?:final|synchronized|strictfp)\s+)*public)\s+(?:(?:final|synchronized|strictfp)\s+)*void\s+main\s*\("
        }
        Lang::Kotlin => r"\bfun\s+main\s*\(",
        Lang::Php => r#"^#!.*\bphp\b|\$argv\b|PHP_SAPI\s*===?\s*['"]cli['"]"#,
        Lang::Csharp => r"\bstatic\s+(?:async\s+)?(?:void|int|Task(?:<int>)?)\s+Main\s*\(",
        Lang::Powershell => r"(?i)^#!.*\bpwsh\b|\$args\b|^\s*param\s*\(",
        Lang::Swift => r"(?m)^\s*@main\b|\bCommandLine\.arguments\b",
    })
}

fn fit_label(fit: Option<Fit>) -> &'static str {
    match fit {
        Some(Fit::Good) => "good",
        Some(Fit::Partial) => "partial",
        Some(Fit::None) => "none",
        None => "unknown",
    }
}

fn read(root: &Path, file: &str) -> String {
    let text = std::fs::read_to_string(root.join(file)).unwrap_or_default();
    crate::lang::without_bom(&text).to_string()
}

/// A source file's text as `analyze` decodes it (UTF-16 by byte-order mark, lossy otherwise): the
/// entry-point scan must see the same text as the report. Structured manifests keep the strict
/// UTF-8 `read` above (TOML/JSON manifest parsing does not accept UTF-16).
fn read_code(root: &Path, file: &str) -> String {
    let text = crate::analyze::read_source(&root.join(file))
        .map(|(text, _)| text)
        .unwrap_or_default();
    crate::lang::without_bom(&text).to_string()
}

/// Whether a .csproj (without its comments) sets `<OutputType>` to `Exe`, or to `WinExe` as WPF
/// and Windows Forms apps do; MSBuild reads the value without regard to case.
fn output_type_is_exe(csproj: &str) -> bool {
    Regex::new(
        r#"(?i)<OutputType(?:\s(?:[^>"']|"[^"]*"|'[^']*')*)?>\s*(?:Win)?Exe\s*</OutputType\s*>"#,
    )
    .is_ok_and(|re| re.is_match(csproj))
}

/// Whether a project file names the SDK `Microsoft.NET.Sdk.<name>`, and not a longer name that
/// starts with it: `Microsoft.NET.Sdk.WebAssembly` builds for the browser.
fn uses_sdk(csproj: &str, name: &str) -> bool {
    Regex::new(&format!(r"Microsoft\.NET\.Sdk\.{name}\b")).is_ok_and(|re| re.is_match(csproj))
}

/// Whether a folder's own Go files are a `main` package: `cmd/internal` holds helpers.
fn is_go_command(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "go"))
        .filter(|p| !p.to_string_lossy().ends_with("_test.go"))
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .any(|source| crate::lang::go::package_name(&source).as_deref() == Some("main"))
}

/// What a script entry of pyproject.toml runs: a string, or the `reference` (`callable` in older
/// Poetry) of a table.
pub(crate) fn script_target(item: &toml_edit::Item) -> &str {
    item.as_str()
        .or_else(|| {
            let table = item.as_table_like()?;
            table
                .get("reference")
                .or_else(|| table.get("callable"))?
                .as_str()
        })
        .unwrap_or_default()
}

const ASTRO_ADAPTERS: [&str; 5] = [
    "@astrojs/cloudflare",
    "@astrojs/netlify",
    "@astrojs/node",
    "@astrojs/vercel",
    "@deno/astro-adapter",
];

/// The script that starts an app whose framework brings the server, like `next start`.
fn framework_command(pkg: &Value) -> Option<String> {
    let starts = Regex::new(
        r"(?:^|[\s;&/])(?:((?:next|nuxt|astro)\s+(?:start|dev|preview))(?:\s*(?:$|[;&|])|\s+-)|((?:remix|react-router)-serve|(?:node\s+)?ace\s+serve|strapi\s+(?:start|develop)|gatsby\s+(?:develop|serve)|ember\s+serve)(?:$|[\s;&]))",
    )
    .expect("valid regex");
    let astro_serves = ["dependencies", "devDependencies"].iter().any(|group| {
        ASTRO_ADAPTERS
            .iter()
            .any(|adapter| pkg[*group].get(*adapter).is_some())
    });
    let ember_addon = pkg["keywords"]
        .as_array()
        .is_some_and(|words| words.iter().any(|word| word == "ember-addon"));
    pkg["scripts"]
        .as_object()?
        .values()
        .filter_map(Value::as_str)
        .filter(|script| !script.contains("cd "))
        .find_map(|script| {
            let found = starts.captures(script)?;
            let command = found.get(1).or(found.get(2))?.as_str();
            ((astro_serves || !command.starts_with("astro"))
                && !(ember_addon && command.starts_with("ember")))
            .then(|| command.to_string())
        })
}

/// Entry points named by the manifests.
fn manifest_entries(root: &Path, lang: Lang) -> Vec<EntryPoint> {
    let mut out = Vec::new();
    if let Ok(pkg) = serde_json::from_str::<Value>(&read(root, "package.json")) {
        let name = pkg["name"].as_str().unwrap_or("app");
        match &pkg["bin"] {
            Value::String(path) if !path.is_empty() => out.push(EntryPoint {
                kind: "cli",
                path: path.trim_start_matches("./").to_string(),
                name: Some(name.rsplit('/').next().unwrap_or(name).to_string()),
                evidence: "package.json `bin`".into(),
            }),
            Value::Object(bins) => {
                for (bin, path) in bins {
                    out.push(EntryPoint {
                        kind: "cli",
                        path: path
                            .as_str()
                            .unwrap_or_default()
                            .trim_start_matches("./")
                            .to_string(),
                        name: Some(bin.clone()),
                        evidence: "package.json `bin`".into(),
                    });
                }
            }
            _ => {}
        }
        if lang == Lang::Ts
            && let Some(command) = framework_command(&pkg)
        {
            out.push(EntryPoint {
                kind: "server",
                path: "package.json".into(),
                name: Some(name.to_string()),
                evidence: format!("package.json runs `{command}`"),
            });
        }
    }
    let pyproject = read(root, "pyproject.toml");
    if let Ok(doc) = crate::lang::without_bom(&pyproject).parse::<DocumentMut>() {
        let tables = [
            doc.get("project")
                .and_then(|p| p.get("scripts"))
                .map(|table| (table, "pyproject.toml scripts")),
            doc.get("tool")
                .and_then(|t| t.get("poetry"))
                .and_then(|p| p.get("scripts"))
                .map(|table| (table, "pyproject.toml scripts")),
            (lang == Lang::Python)
                .then(|| doc.get("project").and_then(|p| p.get("gui-scripts")))
                .flatten()
                .map(|table| (table, "pyproject.toml gui-scripts")),
        ];
        for (table, evidence) in tables.into_iter().flatten() {
            if let Some(t) = table.as_table_like() {
                for (name, target) in t.iter() {
                    out.push(EntryPoint {
                        kind: "cli",
                        path: script_target(target).to_string(),
                        name: Some(name.to_string()),
                        evidence: evidence.into(),
                    });
                }
            }
        }
    }
    if lang == Lang::Python {
        for (name, target, manifest) in crate::lang::python::setup_scripts(root) {
            out.push(EntryPoint {
                kind: "cli",
                path: target,
                name: Some(name),
                evidence: format!("{manifest} entry points"),
            });
        }
    }
    if lang == Lang::Ts
        && let Some((file, script)) = worker_script(root)
    {
        out.push(EntryPoint {
            kind: "server",
            path: script.trim_start_matches("./").to_string(),
            name: None,
            evidence: format!("`{file}` runs it as a Worker"),
        });
    }
    if lang == Lang::Go
        && let Ok(entries) = std::fs::read_dir(root.join("cmd"))
    {
        let mut dirs: Vec<String> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && is_go_command(&e.path()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        dirs.sort();
        for dir in dirs {
            out.push(EntryPoint {
                kind: "cli",
                path: format!("cmd/{dir}"),
                name: Some(dir),
                evidence: "a `cmd/` folder".into(),
            });
        }
    }
    if lang == Lang::Php {
        if let Ok(doc) = serde_json::from_str::<Value>(&read(root, "composer.json")) {
            // Composer takes one `bin` as a string or several as an array.
            let bins: Vec<&str> = match &doc["bin"] {
                Value::String(one) => vec![one.as_str()],
                Value::Array(many) => many.iter().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            };
            for bin in bins {
                out.push(EntryPoint {
                    kind: "cli",
                    path: bin.trim_start_matches("./").to_string(),
                    name: Some(bin.rsplit('/').next().unwrap_or(bin).to_string()),
                    evidence: "composer.json `bin`".into(),
                });
            }
        }
        for front in ["public/index.php", "web/index.php", "index.php"] {
            if root.join(front).is_file() {
                out.push(EntryPoint {
                    kind: "server",
                    path: front.to_string(),
                    name: None,
                    evidence: format!("`{front}`, a front controller: serve it with `php -S`"),
                });
                break;
            }
        }
    }
    if lang == Lang::Csharp {
        for project in csproj_files(root) {
            // A commented-out `<OutputType>` or SDK is not the project's.
            // A commented-out `<OutputType>` or SDK is not the project's.
            let text = crate::lang::syntax::without_xml_comments(&read(root, &project));
            let dir = project
                .rsplit_once('/')
                .map_or(".".to_string(), |(d, _)| d.to_string());
            let name = project
                .rsplit('/')
                .next()
                .unwrap_or(&project)
                .trim_end_matches(".csproj")
                .to_string();
            if uses_sdk(&text, "Web") {
                out.push(EntryPoint {
                    kind: "server",
                    path: dir,
                    name: Some(name),
                    evidence: format!("`{project}` uses the web SDK"),
                });
            } else if uses_sdk(&text, "Functions") {
                out.push(EntryPoint {
                    kind: "server",
                    path: dir,
                    name: Some(name),
                    evidence: format!("`{project}` uses the functions SDK"),
                });
            } else if uses_sdk(&text, "Worker") {
                // The SDK sets `OutputType` to `Exe`, so the project file does not say it.
                out.push(EntryPoint {
                    kind: "cli",
                    path: dir,
                    name: Some(name),
                    evidence: format!("`{project}` uses the worker SDK"),
                });
            } else if output_type_is_exe(&text) {
                out.push(EntryPoint {
                    kind: "cli",
                    path: dir,
                    name: Some(name),
                    evidence: format!("`{project}` builds an executable"),
                });
            }
        }
    }
    if lang == Lang::Ruby {
        let mut gemspecs: Vec<_> = std::fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "gemspec"))
            .filter(|p| p.metadata().is_ok_and(|m| m.is_file()))
            .collect();
        gemspecs.sort();
        if gemspecs.is_empty() && root.join("config.ru").is_file() {
            out.push(EntryPoint {
                kind: "server",
                path: "config.ru".into(),
                name: None,
                evidence: "`config.ru`, a Rack app: serve it with `rackup`".into(),
            });
        }
        for gemspec_path in gemspecs {
            let gemspec = std::fs::read_to_string(&gemspec_path).unwrap_or_default();
            let Some((bindir, commands)) = gemspec_commands(&gemspec) else {
                continue;
            };
            for name in commands {
                out.push(EntryPoint {
                    kind: "cli",
                    path: format!("{bindir}/{name}"),
                    name: Some(name),
                    evidence: "gemspec `executables`".into(),
                });
            }
        }
    }
    // Two gemspecs can name the same executable; keep one entry per distinct
    // (kind, path, name), so different command names sharing a file both survive.
    let mut seen = BTreeSet::new();
    out.retain(|entry| seen.insert((entry.kind, entry.path.clone(), entry.name.clone())));
    out
}

/// Decode path literals without evaluating Ruby. Reject unsupported escapes
/// rather than reporting their source spelling as a real executable path.
fn gemspec_path(raw: &str) -> Option<String> {
    let quote = *raw.as_bytes().first()?;
    if !matches!(quote, b'\'' | b'"') || raw.as_bytes().last() != Some(&quote) {
        return None;
    }
    let mut bytes = raw.get(1..raw.len() - 1)?.bytes().peekable();
    let mut path = Vec::new();
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            path.push(byte);
            continue;
        }
        let escaped = bytes.next()?;
        if quote == b'\'' && !matches!(escaped, b'\\' | b'\'') {
            path.push(b'\\');
            path.push(escaped);
            continue;
        }
        match escaped {
            b'\\' | b'\'' | b'"' | b'#' => path.push(escaped),
            b'x' => {
                let mut digit = char::from(bytes.next()?).to_digit(16)?;
                if bytes.peek().is_some_and(u8::is_ascii_hexdigit) {
                    digit = digit * 16 + char::from(bytes.next()?).to_digit(16)?;
                }
                path.push(u8::try_from(digit).ok()?);
            }
            _ => return None,
        }
    }
    String::from_utf8(path).ok()
}

/// Read static gemspec assignments from Ruby syntax. A description (including a
/// heredoc) may contain an entire example assignment on the very same line.
fn gemspec_commands(source: &str) -> Option<(String, Vec<String>)> {
    use crate::lang::syntax::{named_children, parse, text, walk};
    use tree_sitter::Node;

    fn unfrozen<'t>(node: Node<'t>, source: &str) -> Node<'t> {
        if node.kind() == "call"
            && node
                .child_by_field_name("method")
                .is_some_and(|m| text(m, source) == "freeze")
            && let Some(receiver) = node.child_by_field_name("receiver")
        {
            return receiver;
        }
        node
    }

    fn literal(node: Node<'_>, source: &str) -> Option<String> {
        let node = unfrozen(node, source);
        if named_children(node)
            .iter()
            .any(|n| n.kind() == "interpolation")
        {
            return None;
        }
        let raw = text(node, source);
        match node.kind() {
            "bare_string" if !raw.contains('\\') => Some(raw.to_owned()),
            "string" => gemspec_path(raw),
            _ => None,
        }
    }

    let mut bindir = Some("bin".to_owned());
    let mut commands = None;
    if let Some(tree) = parse(&tree_sitter_ruby::LANGUAGE.into(), source) {
        walk(tree.root_node(), |node| {
            if node.kind() != "assignment" {
                return;
            }
            let Some(method) = node
                .child_by_field_name("left")
                .and_then(|left| left.child_by_field_name("method"))
            else {
                return;
            };
            let Some(value) = node.child_by_field_name("right") else {
                return;
            };
            let value = unfrozen(value, source);
            match text(method, source) {
                "bindir" => {
                    bindir = literal(value, source).map(|dir| dir.trim_end_matches('/').to_owned());
                }
                // Keep the original first-list rule. Later assignments can be conditional.
                "executables"
                    if commands.is_none() && matches!(value.kind(), "array" | "string_array") =>
                {
                    commands = Some(
                        named_children(value)
                            .into_iter()
                            .filter_map(|name| literal(name, source))
                            .filter(|name| !name.is_empty())
                            .collect(),
                    );
                }
                _ => {}
            }
        });
    }
    Some((bindir?, commands?))
}

/// The first match that starts in real code, not inside a comment or string literal.
fn match_in_code<'a>(re: &Regex, text: &'a str, code: &str) -> Option<regex::Match<'a>> {
    re.find_iter(text).find(|m| {
        let matched = &text[m.start()..m.end()];
        let at = m.start() + matched.len() - matched.trim_start().len();
        code.as_bytes().get(at) == text.as_bytes().get(at) || (at == 0 && text.starts_with("#!"))
    })
}

fn python_guard_expression(mut node: tree_sitter::Node<'_>) -> Option<tree_sitter::Node<'_>> {
    while node.kind() == "parenthesized_expression" {
        let mut cursor = node.walk();
        node = node
            .named_children(&mut cursor)
            .find(|child| !child.is_extra())?;
    }
    Some(node)
}

fn python_main_condition(node: tree_sitter::Node<'_>, text: &str) -> bool {
    let Some(node) = python_guard_expression(node) else {
        return false;
    };
    if node.kind() == "boolean_operator" {
        return node
            .child_by_field_name("left")
            .is_some_and(|left| python_main_condition(left, text));
    }
    if node.kind() != "comparison_operator" {
        return false;
    }
    let mut cursor = node.walk();
    let parts: Vec<_> = node
        .children(&mut cursor)
        .filter(|child| !child.is_extra())
        .collect();
    let [left, operator, right] = parts.as_slice() else {
        return false;
    };
    if operator.kind() != "==" {
        return false;
    }
    let (Some(left), Some(right)) = (
        python_guard_expression(*left),
        python_guard_expression(*right),
    ) else {
        return false;
    };
    matches!(
        (&text[left.byte_range()], &text[right.byte_range()]),
        ("__name__", "\"__main__\"" | "'__main__'") | ("\"__main__\"" | "'__main__'", "__name__")
    )
}

fn python_main_in_node<'a>(node: tree_sitter::Node<'_>, text: &'a str) -> Option<(usize, &'a str)> {
    if node.kind() == "function_definition" {
        return None;
    }
    if matches!(node.kind(), "if_statement" | "elif_clause") {
        let condition = node.child_by_field_name("condition")?;
        if python_main_condition(condition, text) {
            return Some((
                node.start_byte(),
                &text[node.start_byte()..condition.end_byte()],
            ));
        }
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|child| !child.is_extra())
        .find_map(|child| python_main_in_node(child, text))
}

fn main_in_code<'a>(
    lang: Lang,
    re: Option<&Regex>,
    text: &'a str,
    code: &str,
) -> Option<(usize, &'a str)> {
    if lang == Lang::Python {
        let tree = crate::lang::python::parse(text)?;
        return python_main_in_node(tree.root_node(), text);
    }
    let found = match_in_code(re?, text, code)?;
    Some((found.start(), found.as_str()))
}

/// Files that run by their name alone: the top-level code of `main.swift` is the program, and
/// `python -m tool` runs `tool/__main__.py`.
fn runs_by_name(lang: Lang, file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    matches!(
        (lang, name),
        (Lang::Swift, "main.swift") | (Lang::Python, "__main__.py")
    )
}

/// Entry points found in the code: a `main`, or a server starting.
fn code_entries(root: &Path, report: &Report) -> Vec<EntryPoint> {
    let server = Regex::new(SERVER).expect("valid regex");
    let framework = framework_pattern(report.language).map(|p| Regex::new(p).expect("valid regex"));
    let main = main_pattern(report.language).map(|p| {
        regex::RegexBuilder::new(p)
            .multi_line(true)
            .build()
            .expect("valid regex")
    });
    let mut files: Vec<&String> = report.units.iter().flat_map(|u| &u.files).collect();
    files.sort();
    files.dedup();
    let mut out = Vec::new();
    for file in files {
        // Go requires UTF-8 (`analyze` reads Go sources strictly and warns "unable to read …
        // as UTF-8"); other languages are decoded the same way `analyze` decodes them.
        let text = if report.language == Lang::Go {
            read(root, file)
        } else {
            read_code(root, file)
        };
        // Blank comments and string contents while keeping byte offsets and line breaks, then
        // reject a regex match that starts in a blanked region. The raw text still supplies the
        // match, so patterns that name a string literal (`if __name__ == "__main__"`) still work.
        let code = crate::lang::effects::blank(report.language, &text);
        let line_of = |at: usize| text[..at].matches('\n').count() + 1;
        if report.language == Lang::Go && !code.contains("package main") {
            continue;
        }
        let kitex = if report.language == Lang::Go && code.contains("NewServer") {
            let bindings = crate::lang::go::kitex_bindings(&text);
            if bindings.is_empty() {
                None
            } else {
                // Generated service constructors take a handler. Thrift structs
                // named Server also get a NewServer(), but with no arguments.
                let alternatives = bindings
                    .iter()
                    .map(|(name, generated)| {
                        let handler = if *generated { r"\s*[^)\s]" } else { "" };
                        format!(r"\b{}\s*\.\s*NewServer\s*\({handler}", regex::escape(name))
                    })
                    .collect::<Vec<_>>()
                    .join("|");
                Regex::new(&alternatives).ok()
            }
        } else {
            None
        };
        let served = match_in_code(&server, &text, &code)
            .or_else(|| match_in_code(framework.as_ref()?, &text, &code))
            .or_else(|| kitex.as_ref()?.find(&code));
        if let Some(m) = served {
            out.push(EntryPoint {
                kind: "server",
                path: file.clone(),
                name: None,
                evidence: format!("`{}` at {file}:{}", m.as_str().trim(), line_of(m.start())),
            });
        } else if let Some((at, matched)) =
            main_in_code(report.language, main.as_ref(), &text, &code)
        {
            out.push(EntryPoint {
                kind: "cli",
                path: file.clone(),
                name: None,
                evidence: format!("`{}` at {file}:{}", matched.trim(), line_of(at)),
            });
        } else if runs_by_name(report.language, file) {
            out.push(EntryPoint {
                kind: "cli",
                path: file.clone(),
                name: None,
                evidence: format!("`{file}` runs as the program"),
            });
        }
    }
    out
}

/// The wrangler config of a Cloudflare Worker, and the script it names as `main`.
fn worker_script(root: &Path) -> Option<(&'static str, String)> {
    let toml = read(root, "wrangler.toml").parse::<DocumentMut>().ok();
    if let Some(main) = toml.as_ref().and_then(|doc| doc.get("main")?.as_str()) {
        return Some(("wrangler.toml", main.to_string()));
    }

    ["wrangler.json", "wrangler.jsonc"]
        .into_iter()
        .find_map(|file| {
            let config: Value = json5::from_str(&read(root, file)).ok()?;
            Some((file, config["main"].as_str()?.to_string()))
        })
}

/// Project files under `root`, relative to it, outside build output.
fn csproj_files(root: &Path) -> Vec<String> {
    crate::walk::filtered(root, |e| {
        !matches!(
            e.file_name().to_string_lossy().as_ref(),
            "bin" | "obj" | "node_modules"
        )
    })
    .build()
    .flatten()
    .filter(|e| e.path().extension().is_some_and(|x| x == "csproj"))
    .filter_map(|e| {
        e.path()
            .strip_prefix(root)
            .ok()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
    })
    .collect()
}

/// Dependencies the manifests declare (runtime ones, not dev or test), as each language's
/// `discover` reads them. A package's dependency on another package of the same workspace is
/// not an external one.
pub fn declared(root: &Path, lang: Lang) -> BTreeSet<String> {
    let ws = match lang {
        Lang::Ts => crate::ts::discover::discover(root),
        _ => crate::lang::discover(lang, root),
    };
    let Ok(ws) = ws else {
        return BTreeSet::new();
    };
    declared_in(&ws)
}

fn declared_in(ws: &Workspace) -> BTreeSet<String> {
    let packages = &ws.packages;
    packages
        .iter()
        .flat_map(|p| {
            p.deps.iter().filter(move |d| {
                !d.is_empty() && !packages.iter().any(|q| q.dir != p.dir && &q.name == *d)
            })
        })
        .cloned()
        .collect()
}

pub fn whole_app(root: &Path, report: &Report) -> WholeApp {
    plan(root, report, declared(root, report.language))
}

pub fn whole_app_in(root: &Path, report: &Report, workspace: &Workspace) -> WholeApp {
    plan(root, report, declared_in(workspace))
}

/// What `gem "rails"` installs, by the name that code requires.
const RAILS_PARTS: &[&str] = &[
    "action_cable",
    "action_controller",
    "action_dispatch",
    "action_mailbox",
    "action_mailer",
    "action_pack",
    "action_text",
    "action_view",
    "active_job",
    "active_model",
    "active_record",
    "active_storage",
    "active_support",
];

fn plan(root: &Path, report: &Report, declared: BTreeSet<String>) -> WholeApp {
    let lang = report.language;
    let mut entry_points = manifest_entries(root, lang);
    for found in code_entries(root, report) {
        let covered = entry_points.iter().any(|e| {
            e.kind == found.kind
                && (e.path == found.path
                    || e.path == "."
                    || found.path.starts_with(&format!("{}/", e.path)))
        });
        if !covered {
            entry_points.push(found);
        }
    }
    let shape = if entry_points.iter().any(|e| e.kind == "server") {
        "server"
    } else if entry_points.iter().any(|e| e.kind == "cli") {
        "cli"
    } else {
        "library"
    };
    if shape == "library" {
        for package in &report.packages {
            entry_points.push(EntryPoint {
                kind: "library",
                path: if package.dir.is_empty() {
                    ".".to_string()
                } else {
                    package.dir.clone()
                },
                name: Some(package.name.clone()),
                evidence: "no main and no server: the package's public API".into(),
            });
        }
    }

    let imported: BTreeSet<&String> = report.units.iter().flat_map(|u| &u.external_deps).collect();
    let key = |name: &str| match crate_for(lang, name) {
        Some(m) if !m.tooling => (Some(m.row), String::new()),
        _ => (None, name.to_string()),
    };
    let mut joined: BTreeMap<(Option<usize>, String), Dependency> = BTreeMap::new();
    for name in imported.into_iter().chain(&declared) {
        let found = crate_for(lang, name);
        let dep = joined.entry(key(name)).or_insert_with(|| Dependency {
            name: String::new(),
            names: Vec::new(),
            declared: false,
            used_by: 0,
            crates: found.map(|m| m.crates),
            fit: fit_label(found.map(|m| m.fit)),
            note: found.map_or("", |m| m.note),
            tooling: found.is_some_and(|m| m.tooling),
        });
        if !dep.names.contains(name) {
            dep.names.push(name.clone());
        }
        dep.declared |= declared.contains(name)
            || (lang == Lang::Ruby
                && declared.contains("rails")
                && RAILS_PARTS.contains(&name.split('/').next().unwrap_or(name)));
    }
    for unit in &report.units {
        let keys: BTreeSet<_> = unit.external_deps.iter().map(|n| key(n)).collect();
        for k in keys {
            if let Some(dep) = joined.get_mut(&k) {
                dep.used_by += 1;
            }
        }
    }
    let mut dependencies: Vec<Dependency> = joined
        .into_values()
        .map(|mut dep| {
            dep.names.sort();
            dep.name = dep
                .names
                .iter()
                .find(|n| declared.contains(*n))
                .unwrap_or(&dep.names[0])
                .clone();
            dep
        })
        .collect();
    let rank = |fit: &str| match fit {
        "none" => 0,
        "unknown" => 1,
        "partial" => 2,
        _ => 3,
    };
    dependencies.sort_by(|a, b| {
        rank(a.fit)
            .cmp(&rank(b.fit))
            .then(b.used_by.cmp(&a.used_by))
            .then(a.name.cmp(&b.name))
    });

    let movable: Vec<&crate::analyze::UnitReport> = report
        .units
        .iter()
        .filter(|u| u.status != Status::Keep)
        .collect();
    let index: BTreeMap<&str, usize> = movable
        .iter()
        .enumerate()
        .map(|(i, u)| (u.id.as_str(), i))
        .collect();
    let edges: Vec<Vec<usize>> = movable
        .iter()
        .map(|u| {
            u.internal_deps
                .iter()
                .filter_map(|d| index.get(d.as_str()).copied())
                .collect()
        })
        .collect();
    let (_, members) = crate::analyze::waves(&edges);
    let mut seen = BTreeSet::new();
    let mut pieces = Vec::new();
    for (i, unit) in movable.iter().enumerate() {
        let mut group = members[i].clone();
        if group.is_empty() {
            group.push(i);
        }
        group.sort_unstable();
        if !seen.insert(group.clone()) {
            continue;
        }
        let mut units: Vec<String> = group
            .iter()
            .flat_map(|&j| {
                std::iter::once(&movable[j].id)
                    .chain(&movable[j].merged)
                    .cloned()
            })
            .collect();
        units.sort();
        pieces.push(Piece {
            wave: unit.wave,
            tangled: units.len() > 1,
            units,
            loc: group.iter().map(|&j| movable[j].loc).sum(),
        });
    }
    pieces.sort_by(|a, b| a.wave.cmp(&b.wave).then(a.units.cmp(&b.units)));

    let mut decisions = Vec::new();
    let mut ask = |topic: String, question: String, recommendation: String| {
        decisions.push(Decision {
            id: format!("D{}", decisions.len() + 1),
            topic,
            question,
            recommendation,
        });
    };
    let entries: Vec<String> = entry_points
        .iter()
        .map(|e| match &e.name {
            Some(n) => format!("{n} ({})", e.path),
            None => e.path.clone(),
        })
        .collect();
    ask(
        "shape".into(),
        format!(
            "The app is a {shape}, entered through {}. Port every entry point, in that shape?",
            entries.join(", ")
        ),
        match shape {
            "server" => {
                "Yes: an axum front door (`app front-door`) takes the server over first".into()
            }
            "cli" => {
                "Yes: a clap front door (`app front-door`) takes every command over first".into()
            }
            _ => "Yes: the Rust crate's public API becomes the library's front door".into(),
        },
    );
    let error_text = match shape {
        "server" => Some(("error bodies", "--error-bodies status-only")),
        "cli" => Some(("standard error", "--stderr status-only")),
        _ => None,
    };
    if let Some((what, flag)) = error_text {
        ask(
            "error text".into(),
            format!(
                "`app replay` compares the original's error messages ({what}) byte for byte. Is their exact wording part of the contract (scripts or users match on it)?"
            ),
            format!(
                "Keep it exact (the default) when anything reads the messages; otherwise record with `{flag}`, so a case that fails with the original's exit code or status passes on other wording"
            ),
        );
    }
    let electron = lang == Lang::Ts
        && serde_json::from_str::<Value>(&read(root, "package.json")).is_ok_and(|pkg| {
            ["dependencies", "devDependencies"]
                .iter()
                .any(|f| pkg[f].get("electron").is_some())
        });
    if electron {
        ask(
            "desktop shell".into(),
            "This is an Electron app. Its main process is Node code that can move to Rust; its \
             windows are web pages. Port the main-process logic and keep the web UI?"
                .into(),
            "Yes: port the main process piece by piece and keep the renderer as it is. Whether \
             the UI later moves to Tauri (the same web UI on a Rust backend) is a separate \
             choice, made once the logic is Rust"
                .into(),
        );
    }
    if lang == Lang::Php && declared.contains("laravel/framework") {
        ask(
            "framework".into(),
            "This is a Laravel app. Laravel Rust (the `laravel-rust` crate, beta) keeps its \
             routes, middleware, models, validation, jobs and mail in Laravel's shape, on axum. \
             Port to Laravel Rust, or to a plain axum app?"
                .into(),
            "Laravel Rust, pinned to an exact 0.x version, since its API may change before 1.0. \
             Record every route of the PHP app first (`app record --http`), so each route the \
             Rust app serves is checked against the original"
                .into(),
        );
    }
    for unit in report.units.iter().filter(|u| u.status == Status::Keep) {
        ask(
            format!("keep {}", unit.id),
            format!(
                "{} stays in the source language ({}). What replaces it in the Rust app, or does it stay outside?",
                unit.id,
                unit.notes
                    .first()
                    .map_or("no Rust equivalent", |n| n.trim_end_matches('.'))
            ),
            "Keep it outside the Rust app, behind the front door, and decide its replacement once the rest is Rust".into(),
        );
    }
    for unit in report.units.iter().filter(|u| u.status == Status::Blocked) {
        ask(
            format!("blocked {}", unit.id),
            format!(
                "{} is blocked: {}. Rework that part in Rust, or keep the unit outside?",
                unit.id,
                unit.notes
                    .first()
                    .map_or("see its risks", |n| n.trim_end_matches('.'))
            ),
            "Research the blocker first; then port it with the piece that uses it".into(),
        );
    }
    for dep in dependencies
        .iter()
        .filter(|d| !(d.tooling && d.used_by == 0))
    {
        let users = match dep.used_by {
            0 => "declared, no unit imports it".to_string(),
            1 => "used by 1 unit".to_string(),
            n => format!("used by {n} units"),
        };
        let note = dep.note.trim_end_matches('.');
        match dep.fit {
            "none" => ask(
                format!("dependency {}", dep.name),
                format!(
                    "No crate does what {} does ({users}{}). Reimplement what the app uses, or drop the feature?",
                    dep.name,
                    if note.is_empty() {
                        String::new()
                    } else {
                        format!("; {note}")
                    }
                ),
                "Reimplement only the part the app uses, proved by its recorded cases".into(),
            ),
            "unknown" => ask(
                format!("dependency {}", dep.name),
                format!("Which crate replaces {} ({users})?", dep.name),
                format!(
                    "Research it against primary sources into rust/research/{}.md before porting what uses it",
                    dep.name.replace(['/', ':'], "-")
                ),
            ),
            "partial" => ask(
                format!("dependency {}", dep.name),
                format!(
                    "{} maps to {} only in part ({users}{}). Use it?",
                    dep.name,
                    dep.crates.unwrap_or("?"),
                    if note.is_empty() {
                        String::new()
                    } else {
                        format!("; {note}")
                    }
                ),
                format!(
                    "Use {}, and record cases for the behavior it does not cover",
                    dep.crates.unwrap_or("it")
                ),
            ),
            _ => {}
        }
    }
    for piece in pieces.iter().filter(|p| p.tangled) {
        ask(
            "tangled units".into(),
            format!(
                "{} import each other ({} lines). Port them as one piece?",
                piece.units.join(", "),
                piece.loc
            ),
            format!(
                "Yes: one piece in wave {}, no glue between its parts",
                piece.wave
            ),
        );
    }

    WholeApp {
        shape,
        entry_points,
        dependencies,
        pieces,
        decisions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_main_guards_classify_scripts_without_literal_decoys() {
        for (tail, shape) in [
            ("if __name__ == (\"__main__\"):\n    main()\n", "cli"),
            ("if ('__main__') == __name__:\n    main()\n", "cli"),
            ("if ((__name__)) == (('__main__')):\n    main()\n", "cli"),
            ("if (('__main__') == (__name__)):\n    main()\n", "cli"),
            ("if __name__ == '__main__':\n    main()\n", "cli"),
            ("if __name__ == '(__main__)':\n    main()\n", "library"),
            ("if __name__ == ('(__main__)'):\n    main()\n", "library"),
            ("if __name__ == b'__main__':\n    main()\n", "library"),
            ("if __name__ == 42:\n    main()\n", "library"),
            (
                "if __name__ == '__main__' + suffix:\n    main()\n",
                "library",
            ),
            (
                "if '__main__' == __name__.upper():\n    main()\n",
                "library",
            ),
            (
                "if (__name__ == '__main__') == False:\n    main()\n",
                "library",
            ),
            (
                "if __name__ == ('__main__' and other):\n    main()\n",
                "library",
            ),
            (
                "if '__main__' == (__name__ and other):\n    main()\n",
                "library",
            ),
            (
                "note = \"if __name__ == ('__main__'): main()\"\n",
                "library",
            ),
            ("# if __name__ == ('__main__'): main()\n", "library"),
            ("if __name__ != ('__main__'):\n    main()\n", "library"),
            ("app.run()\n", "server"),
        ] {
            let source = format!("def main() -> int:\n    return 0\n{tail}");
            let dir = repo(&[("app.py", &source)]);
            let report = crate::analyze::analyze(&dir).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{tail}");
        }
    }

    #[test]
    fn python_main_guards_in_class_bodies_execute_at_import() {
        for (tail, shape) in [
            (
                "class Runner:\n    if __name__ == '__main__':\n        main()\n",
                "cli",
            ),
            (
                "@decorate\nclass Runner:\n    if __name__ == '__main__':\n        main()\n",
                "cli",
            ),
            (
                "class Runner:\n    if ((__name__)) == (('__main__')):\n        main()\n",
                "cli",
            ),
            (
                "@decorate\nclass Runner:\n    if (('__main__') == (__name__)):\n        main()\n",
                "cli",
            ),
            (
                "def helper():\n    if __name__ == '__main__':\n        main()\n",
                "library",
            ),
            (
                "@decorate\ndef helper():\n    if (__name__ == ('__main__')):\n        main()\n",
                "library",
            ),
            (
                "class Runner:\n    def run(self):\n        if __name__ == '__main__':\n            main()\n",
                "library",
            ),
            (
                "@decorate\nclass Runner:\n    @decorate\n    def run(self):\n        if ('__main__') == (__name__):\n            main()\n",
                "library",
            ),
        ] {
            let source = format!(
                "def main() -> int:\n    return 0\ndef decorate(value):\n    return value\n{tail}"
            );
            let tree = crate::lang::python::parse(&source).unwrap();
            assert!(!tree.root_node().has_error(), "{tail}");
            let dir = repo(&[("app.py", &source)]);
            let report = crate::analyze::analyze(&dir).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{tail}");
        }
    }

    #[test]
    fn python_main_guards_in_module_blocks_and_conjunctions_are_cli() {
        for tail in [
            "try:\n    if __name__ == \"__main__\":\n        main()\nexcept KeyboardInterrupt:\n    pass\n",
            "if __name__ == \"__main__\" and len(sys.argv) > 1:\n    main()\n",
            "if ((__name__ == ('__main__')) and len(sys.argv) > 1):\n    main()\n",
            "if __name__ == '__main__' or ready:\n    main()\n",
        ] {
            let source = format!("import sys\ndef main() -> int:\n    return 0\n{tail}");
            let dir = repo(&[("app.py", &source)]);
            let report = crate::analyze::analyze(&dir).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, "cli", "{tail}");
        }
    }

    #[test]
    fn python_main_guards_handle_elif_and_parenthesized_comments() {
        for (tail, shape) in [
            (
                "if False:\n    pass\nelif __name__ == \"__main__\":\n    main()\n",
                "cli",
            ),
            (
                "if ready:\n    pass\nelif False:\n    pass\nelif ('__main__') == (__name__):\n    main()\n",
                "cli",
            ),
            (
                "if ready:\n    if False:\n        pass\n    elif __name__ == '__main__':\n        main()\n",
                "cli",
            ),
            (
                "if (  # script entry\n    __name__ == \"__main__\"\n):\n    main()\n",
                "cli",
            ),
            (
                "if (  # outer\n    (  # name\n        __name__\n    ) == (  # literal\n        '__main__'\n    )\n):\n    main()\n",
                "cli",
            ),
            (
                "if (  # reversed\n    (  # literal\n        '__main__'\n    ) == (  # name\n        __name__\n    )\n):\n    main()\n",
                "cli",
            ),
            (
                "if (__name__  # left\n    ==  # operator\n    '__main__'  # right\n):\n    main()\n",
                "cli",
            ),
            ("if __name__ \\\n    == '__main__':\n    main()\n", "cli"),
            (
                "if (  # conjunction\n    (  # guard\n        __name__ == '__main__'\n    ) and ready\n):\n    main()\n",
                "cli",
            ),
            (
                "if False:\n    pass\nelif (  # disjunction\n    '__main__' == __name__ or ready\n):\n    main()\n",
                "cli",
            ),
            (
                "try:\n    if False:\n        pass\n    elif (  # script entry\n        __name__ == '__main__'\n    ):\n        main()\nexcept KeyboardInterrupt:\n    pass\n",
                "cli",
            ),
            (
                "if (  # literal decoy\n    __name__ == ('(__main__)')\n):\n    main()\n",
                "library",
            ),
            (
                "if False:\n    pass\nelif (  # inequality\n    __name__ != '__main__'\n):\n    main()\n",
                "library",
            ),
            (
                "if (__name__  # chained comparison\n    == '__main__' == other\n):\n    main()\n",
                "library",
            ),
            (
                "if (  # __name__ == '__main__'\n    ready\n):\n    main()\n",
                "library",
            ),
            (
                "def helper():\n    if False:\n        pass\n    elif (  # nested function\n        __name__ == '__main__'\n    ):\n        main()\n",
                "library",
            ),
        ] {
            let source = format!("def main() -> int:\n    return 0\n{tail}");
            let tree = crate::lang::python::parse(&source).unwrap();
            assert!(!tree.root_node().has_error(), "{tail}");
            let dir = repo(&[("app.py", &source)]);
            let report = crate::analyze::analyze(&dir).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{tail}");
        }
    }

    fn repo(files: &[(&str, &str)]) -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "rust-anything-whole-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in files {
            let p = dir.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        dir
    }

    #[test]
    fn a_composer_bin_may_be_a_string_or_an_array() {
        let entries = |bin: &str| {
            let dir = repo(&[(
                "composer.json",
                &format!(r#"{{"name":"acme/demo","bin":{bin}}}"#),
            )]);
            let found = manifest_entries(&dir, Lang::Php);
            let _ = std::fs::remove_dir_all(&dir);
            found
                .into_iter()
                .map(|e| (e.kind, e.path, e.name))
                .collect::<Vec<_>>()
        };
        let one = entries(r#""bin/demo""#);
        assert_eq!(
            one,
            [("cli", "bin/demo".to_string(), Some("demo".to_string()))]
        );
        assert_eq!(entries(r#"["bin/demo"]"#), one);
        assert_eq!(entries(r#"["./bin/a","bin/b"]"#).len(), 2);
        assert!(entries("null").is_empty());
    }

    #[test]
    fn setup_files_name_the_console_scripts() {
        let entries = |file: &str, text: &str| {
            let dir = repo(&[(file, text)]);
            let found = manifest_entries(&dir, Lang::Python);
            std::fs::remove_dir_all(&dir).unwrap();
            found
                .into_iter()
                .map(|e| format!("{} {}", e.name.unwrap_or_default(), e.path))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            entries(
                "setup.py",
                "setup(\n    name='demo',\n    entry_points={\n        'console_scripts': ['demo=demo.cli:main', 'demo-x = demo.x:run [fast]'],\n        'demo.plugins': ['a = demo.a'],\n    },\n)\n",
            ),
            ["demo demo.cli:main", "demo-x demo.x:run"]
        );
        assert_eq!(
            entries(
                "setup.py",
                "setup(entry_points={'console_scripts': '''\n    demo = demo.cli:main\n    # old = demo.old:run\n    demo-x = demo.x:run\n'''})\n",
            ),
            ["demo demo.cli:main", "demo-x demo.x:run"]
        );
        assert_eq!(
            entries(
                "setup.cfg",
                "[options]\npackages = find:\n\n[options.entry_points]\nconsole_scripts =\n    demo = demo.cli:main\n    # demo-old = demo.old:main\ndemo.plugins =\n    a = demo.a\n",
            ),
            ["demo demo.cli:main"]
        );
    }

    #[test]
    fn python_gui_scripts_are_included_in_whole_app_analysis() {
        let dir = repo(&[
            (
                "pyproject.toml",
                "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n\
                 [project.scripts]\ndemo-cli = \"demo.cli:main\"\n\
                 [project.gui-scripts]\ndemo-gui = \"demo.gui:main\"\n",
            ),
            ("demo/__init__.py", ""),
            ("demo/cli.py", "def main():\n    return 0\n"),
            ("demo/gui.py", "def main():\n    return 0\n"),
        ]);
        let report = crate::analyze::analyze(&dir).unwrap();
        let plan = whole_app(&dir, &report);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(plan.shape, "cli");
        assert!(
            plan.entry_points.iter().any(|entry| {
                entry.kind == "cli"
                    && entry.path == "demo.gui:main"
                    && entry.name.as_deref() == Some("demo-gui")
                    && entry.evidence == "pyproject.toml gui-scripts"
            }),
            "{:?}",
            plan.entry_points
        );
        assert!(
            plan.entry_points.iter().any(|entry| {
                entry.path == "demo.cli:main" && entry.name.as_deref() == Some("demo-cli")
            }),
            "{:?}",
            plan.entry_points
        );
    }

    #[test]
    fn a_manifest_with_a_byte_order_mark_still_names_its_entry_points() {
        let dir = repo(&[(
            "package.json",
            "\u{feff}{\"name\":\"demo\",\"bin\":{\"demo\":\"./cli.js\"}}",
        )]);
        let entries = manifest_entries(&dir, Lang::Ts);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "cli.js");
        assert_eq!(entries[0].name.as_deref(), Some("demo"));
    }

    #[test]
    fn a_csproj_output_type_is_read_without_case_and_without_comments() {
        let kinds = |project: &str| {
            let dir = repo(&[("Tool/Tool.csproj", project)]);
            let found = manifest_entries(&dir, Lang::Csharp);
            let _ = std::fs::remove_dir_all(&dir);
            found.into_iter().map(|e| e.kind).collect::<Vec<_>>()
        };
        let project = |body: &str| {
            format!(
                r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup>{body}</PropertyGroup></Project>"#
            )
        };
        assert_eq!(kinds(&project("<OutputType>Exe</OutputType>")), ["cli"]);
        assert_eq!(kinds(&project("<OutputType>exe</OutputType>")), ["cli"]);
        assert_eq!(kinds(&project("<OutputType> EXE </OutputType>")), ["cli"]);
        assert_eq!(kinds(&project("<OutputType>WinExe</OutputType>")), ["cli"]);
        assert!(kinds(&project("<OutputType>WinMDObj</OutputType>")).is_empty());
        // Only in a comment: a library.
        assert!(kinds(&project("<!-- <OutputType>Exe</OutputType> -->")).is_empty());
        assert!(kinds(&project("<OutputType>Library</OutputType>")).is_empty());
        // The web SDK named only in a comment is not a server either.
        let commented_web =
            r#"<Project Sdk="Microsoft.NET.Sdk"><!-- Microsoft.NET.Sdk.Web --></Project>"#;
        assert!(kinds(commented_web).is_empty());
        let web = r#"<Project Sdk="Microsoft.NET.Sdk.Web"></Project>"#;
        assert_eq!(kinds(web), ["server"]);
    }

    #[test]
    fn manifests_declare_dependencies_in_every_language() {
        type Case<'a> = (Lang, &'a [(&'a str, &'a str)], &'a [&'a str]);
        let cases: [Case; 6] = [
            (
                Lang::Ts,
                &[(
                    "package.json",
                    r#"{"dependencies":{"express":"^4"},"devDependencies":{"vitest":"1"}}"#,
                )],
                &["express"],
            ),
            (
                Lang::Python,
                &[
                    (
                        "pyproject.toml",
                        "[project]\nname = \"x\"\ndependencies = [\"Requests>=2\", \"PyYAML\"]\n",
                    ),
                    ("requirements.txt", "# pinned\nclick==8.1\n-r other.txt\n"),
                ],
                &["click", "pyyaml", "requests"],
            ),
            (
                Lang::Go,
                &[(
                    "go.mod",
                    "module x\n\nrequire (\n\tgithub.com/spf13/cobra v1.8.0\n\tgolang.org/x/sys v0.1.0 // indirect\n)\nrequire github.com/google/uuid v1.6.0\n",
                )],
                &["github.com/google/uuid", "github.com/spf13/cobra"],
            ),
            (
                Lang::Ruby,
                &[
                    (
                        "Gemfile",
                        "source 'x'\ngem \"sinatra\"\ngroup :test do\n  gem 'rspec'\nend\n",
                    ),
                    ("x.gemspec", "s.add_dependency 'thor', '~> 1'\n"),
                ],
                &["sinatra", "thor"],
            ),
            (
                Lang::Java,
                &[(
                    "pom.xml",
                    "<dependencies><dependency><groupId>com.google.code.gson</groupId><artifactId>gson</artifactId></dependency><dependency><groupId>org.junit</groupId><artifactId>junit</artifactId><scope>test</scope></dependency></dependencies>",
                )],
                &["com.google.code.gson:gson"],
            ),
            (
                Lang::Kotlin,
                &[(
                    "build.gradle.kts",
                    "dependencies {\n  implementation(\"com.google.code.gson:gson:2.11.0\")\n  testImplementation(\"junit:junit:4.13.2\")\n}\n",
                )],
                &["com.google.code.gson:gson"],
            ),
        ];
        for (lang, files, expected) in cases {
            let dir = repo(files);
            let found: Vec<String> = declared(&dir, lang).into_iter().collect();
            assert_eq!(found, expected, "{lang:?}");
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn web_frameworks_make_the_app_a_server() {
        for (lang, file, text) in [
            (
                Lang::Kotlin,
                "src/main/kotlin/App.kt",
                "fun main() {\n    embeddedServer(Netty, port = 8080) {}.start(wait = true)\n}\n",
            ),
            (
                Lang::Kotlin,
                "src/main/kotlin/App.kt",
                "fun main(args: Array<String>) {\n    runApplication<App>(*args)\n}\n",
            ),
            (
                Lang::Ts,
                "server.ts",
                "Bun.serve({ fetch: () => new Response('') });\n",
            ),
            (
                Lang::Ts,
                "server.ts",
                "Deno.serve(() => new Response(''));\n",
            ),
            (
                Lang::Go,
                "main.go",
                "package main\n\nfunc main() {\n\tr := gin.Default()\n\tr.Run(\":8080\")\n}\n",
            ),
            (
                Lang::Python,
                "shop/wsgi.py",
                "from django.core.wsgi import get_wsgi_application\n\napplication = get_wsgi_application()\n",
            ),
            (
                Lang::Python,
                "shop/asgi.py",
                "from django.core.asgi import get_asgi_application\n\napplication = get_asgi_application()\n",
            ),
        ] {
            let dir = repo(&[(file, text)]);
            let report = crate::analyze::analyze_lang(&dir, lang).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, "server", "{text}: {:?}", plan.entry_points);
        }
        let dir = repo(&[(
            "main.go",
            "package main\n\nfunc main() {\n\tcmd.Run(\"a: b\")\n\tcmd.Run()\n\tjob.Start(\"10:30\")\n\tbox.Run(\"redis:7\")\n}\n",
        )]);
        let report = crate::analyze::analyze_lang(&dir, Lang::Go).unwrap();
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(plan.shape, "cli", "{:?}", plan.entry_points);
    }

    #[test]
    fn manifests_name_entry_points() {
        let dir = repo(&[
            (
                "package.json",
                r#"{"name":"@me/tool","bin":{"tool":"./bin/tool.js"}}"#,
            ),
            (
                "pyproject.toml",
                "[project.scripts]\nmytool = \"mytool.cli:main\"\n",
            ),
        ]);
        let found: Vec<(String, String)> = manifest_entries(&dir, Lang::Ts)
            .into_iter()
            .map(|e| (e.name.unwrap_or_default(), e.path))
            .collect();
        assert_eq!(
            found,
            [
                ("tool".to_string(), "bin/tool.js".to_string()),
                ("mytool".to_string(), "mytool.cli:main".to_string())
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_app_with_no_code_has_nothing_to_report() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/python-reqs");
        let report = crate::analyze::analyze(&root).unwrap();
        let plan = whole_app(&root, &report);
        assert!(plan.nothing_to_report(), "{plan:?}");
        // One sentence stands in for the whole section: no table header, no heading with
        // nothing under it.
        assert!(
            NOTHING_TO_PORT.contains("## Whole app"),
            "{NOTHING_TO_PORT}"
        );
        assert!(!NOTHING_TO_PORT.contains("| ---"), "{NOTHING_TO_PORT}");

        // Any part with something in it keeps the section: `ruby-gems` declares a dependency
        // and no entry point, and `python` has all three.
        for dir in ["ruby-gems", "python"] {
            let root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(dir);
            let report = crate::analyze::analyze(&root).unwrap();
            assert!(!whole_app(&root, &report).nothing_to_report(), "{dir}");
        }
    }

    #[test]
    fn a_glob_in_a_gradle_string_does_not_open_a_comment() {
        let dir = repo(&[(
            "build.gradle.kts",
            "android {\n    packaging { resources { excludes += \"META-INF/*\" } }\n}\n\
             dependencies {\n    implementation(\"com.google.code.gson:gson:2.11.0\")\n}\n\
             /* implementation(\"com.example:legacy:1.0\") */\n",
        )]);
        let found: Vec<String> = declared(&dir, Lang::Kotlin).into_iter().collect();
        assert_eq!(found, ["com.google.code.gson:gson"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_runs_by_its_name_is_an_entry_point() {
        for (lang, file, text) in [
            (Lang::Swift, "Sources/tool/main.swift", "print(\"hi\")\n"),
            (
                Lang::Python,
                "src/tool/__main__.py",
                "from tool.core import run\n\nrun()\n",
            ),
        ] {
            let dir = repo(&[(file, text)]);
            let report = crate::analyze::analyze_lang(&dir, lang).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, "cli", "{file}");
            assert_eq!(plan.entry_points[0].path, file);
        }
        assert!(!runs_by_name(Lang::Swift, "Sources/tool/domain.swift"));
        assert!(!runs_by_name(Lang::Ts, "src/main.swift"));
    }

    #[test]
    fn words_in_comments_and_strings_are_not_entry_points() {
        let dir = repo(&[
            ("package.json", r#"{"name":"demo"}"#),
            (
                "src/index.ts",
                "// app.listen(3000)\nexport const note = \"http.createServer(() => {})\"\nexport const value = 1\n",
            ),
        ]);
        let report = crate::analyze::analyze(&dir).unwrap();
        let plan = whole_app(&dir, &report);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(plan.shape, "library", "{:?}", plan.entry_points);
        assert!(
            plan.entry_points
                .iter()
                .all(|e| e.kind != "server" && e.kind != "cli"),
            "{:?}",
            plan.entry_points
        );
    }

    #[test]
    fn a_root_csproj_covers_root_csharp_entry_point() {
        let exe_dir = repo(&[
            (
                "App.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup></Project>\n",
            ),
            (
                "Program.cs",
                "public class Program { public static void Main(string[] args) {} }\n",
            ),
        ]);
        let report = crate::analyze::analyze(&exe_dir).unwrap();
        let plan = whole_app(&exe_dir, &report);
        let paths: Vec<&str> = plan.entry_points.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["."], "unexpected duplicate entry points: {paths:?}");
        std::fs::remove_dir_all(&exe_dir).unwrap();

        let web_dir = repo(&[
            (
                "WebApp.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk.Web\"></Project>\n",
            ),
            (
                "Program.cs",
                "var app = app.MapGet(\"/\", () => \"ok\");\napp.Run();\n",
            ),
        ]);
        let report = crate::analyze::analyze(&web_dir).unwrap();
        let plan = whole_app(&web_dir, &report);
        let paths: Vec<&str> = plan.entry_points.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["."], "unexpected duplicate entry points: {paths:?}");
        std::fs::remove_dir_all(&web_dir).unwrap();
    }

    #[test]
    fn a_cmd_folder_without_a_main_package_is_not_an_entry_point() {
        let dir = repo(&[
            ("go.mod", "module example.com/m\n"),
            (
                "cmd/tool/main.go",
                "// The tool.\npackage main\n\nfunc main() {}\n",
            ),
            ("cmd/internal/flags.go", "package internal\n"),
            ("cmd/docs/notes.md", "package main\n"),
        ]);
        let found: Vec<String> = manifest_entries(&dir, Lang::Go)
            .into_iter()
            .map(|e| e.path)
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, ["cmd/tool"]);
    }

    #[test]
    fn pyproject_scripts_work_with_utf8_bom() {
        let dir = repo(&[
            (
                "pyproject.toml",
                "\u{feff}[project]\nname = \"app\"\n[project.scripts]\nrun = \"app.cli:main\"\n",
            ),
            ("app/__init__.py", ""),
            ("app/cli.py", "def main():\n    return 1\n"),
        ]);
        let report = crate::analyze::analyze(&dir).unwrap();
        let plan = whole_app(&dir, &report);
        assert!(
            plan.entry_points
                .iter()
                .any(|e| e.name.as_deref() == Some("run")),
            "{:?}",
            plan.entry_points
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_next_app_is_a_server() {
        for (scripts, shape) in [
            (
                r#"{"dev": "next dev --turbo", "build": "next build"}"#,
                "server",
            ),
            (r#"{"start": "NODE_ENV=production nuxt start"}"#, "server"),
            (r#"{"start": "remix-serve build/index.js"}"#, "server"),
            (
                r#"{"dev": "vite", "build": "next-sitemap start"}"#,
                "library",
            ),
            (r#"{"dev": "nuxt dev playground"}"#, "library"),
            (r#"{"docs": "cd docs && next dev"}"#, "library"),
        ] {
            let dir = repo(&[
                (
                    "package.json",
                    &format!(r#"{{"name": "shop", "scripts": {scripts}}}"#),
                ),
                ("lib/price.ts", "export const total = (a: number) => a;\n"),
            ]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{scripts}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_next_app_keeps_the_server_in_its_code() {
        let dir = repo(&[
            (
                "package.json",
                r#"{"name": "shop", "scripts": {"dev": "next dev"}}"#,
            ),
            ("server/index.ts", "createServer(handle).listen(4000);\n"),
        ]);
        let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        let paths: Vec<&str> = plan.entry_points.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["package.json", "server/index.ts"]);
    }

    #[test]
    fn a_java_main_takes_its_modifiers_in_any_order() {
        let main = Regex::new(main_pattern(Lang::Java).unwrap()).unwrap();
        for source in [
            "public static void main(String[] args)",
            "static public void main(String... args)",
            "public static final void main(String[] args)",
            "final public synchronized static void main(String[] args)",
        ] {
            assert!(main.is_match(source), "{source}");
        }
        for source in [
            "static void main(String[] args)",
            "public void main(String[] args)",
            "public static int main(String[] args)",
        ] {
            assert!(!main.is_match(source), "{source}");
        }
    }

    #[test]
    fn a_poetry_script_table_names_its_target() {
        let dir = repo(&[(
            "pyproject.toml",
            r#"[tool.poetry.scripts]
plain = "demo.cli:main"
file = { reference = "bin/run.sh", type = "file" }
extra = { callable = "demo.extra:main", extras = ["x"] }
"#,
        )]);
        let found: Vec<String> = manifest_entries(&dir, Lang::Python)
            .into_iter()
            .map(|e| e.path)
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, ["demo.cli:main", "bin/run.sh", "demo.extra:main"]);
    }

    #[test]
    fn a_cloudflare_worker_is_a_server() {
        for (file, text, shape) in [
            (
                "wrangler.toml",
                "name = \"shop\"\nmain = \"./src/index.ts\"\n",
                "server",
            ),
            (
                "wrangler.jsonc",
                "{\n  // the script\n  \"main\": \"src/index.ts\",\n}\n",
                "server",
            ),
            (
                "wrangler.toml",
                "name = \"docs\"\n[assets]\ndirectory = \"dist\"\n",
                "library",
            ),
        ] {
            let dir = repo(&[
                (file, text),
                (
                    "src/index.ts",
                    "export default { fetch: () => new Response('') };\n",
                ),
            ]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
            if shape == "server" {
                assert_eq!(plan.entry_points[0].path, "src/index.ts");
            }
        }
    }

    #[test]
    fn an_astro_app_with_a_server_adapter_is_a_server() {
        for (scripts, packages, shape) in [
            (
                r#"{"dev": "astro dev"}"#,
                r#"{"astro": "^5.0.0", "@astrojs/node": "^9.0.0"}"#,
                "server",
            ),
            (
                r#"{"preview": "astro preview --host"}"#,
                r#"{"astro": "^5.0.0", "@astrojs/cloudflare": "^12.0.0"}"#,
                "server",
            ),
            (
                r#"{"dev": "astro dev", "preview": "astro preview"}"#,
                r#"{"astro": "^5.0.0", "@astrojs/rss": "^4.0.0"}"#,
                "library",
            ),
            (
                r#"{"docs": "astro dev --root docs"}"#,
                r#"{"astro": "^5.0.0"}"#,
                "library",
            ),
            (
                r#"{"build": "astro check"}"#,
                r#"{"astro": "^5.0.0", "@astrojs/node": "^9.0.0"}"#,
                "library",
            ),
        ] {
            let dir = repo(&[
                (
                    "package.json",
                    &format!(
                        r#"{{"name": "shop", "scripts": {scripts}, "dependencies": {packages}}}"#
                    ),
                ),
                ("src/index.ts", "export const total = (a: number) => a;\n"),
            ]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{scripts}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_nest_app_is_a_server() {
        for (start, shape) in [
            (
                "const app = await NestFactory.create(AppModule);\nawait app.init();\n",
                "server",
            ),
            (
                "const app = await NestFactory.create<NestExpressApplication>(AppModule);\n",
                "server",
            ),
            (
                "const jobs = await NestFactory.createApplicationContext(JobsModule);\n",
                "library",
            ),
            ("await CommandFactory.run(AppModule);\n", "library"),
        ] {
            let dir = repo(&[
                (
                    "package.json",
                    r#"{"name": "shop", "scripts": {"start": "nest start"}}"#,
                ),
                ("src/main.ts", start),
            ]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{start}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_hono_app_is_a_server() {
        let dir = repo(&[(
            "src/index.ts",
            "import { Hono } from 'hono';\nexport default new Hono();\n",
        )]);
        let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(plan.shape, "server", "{:?}", plan.entry_points);
        assert_eq!(plan.entry_points[0].path, "src/index.ts");
    }

    #[test]
    fn a_fastify_app_is_a_server() {
        for (path, code, lang, shape) in [
            (
                "src/app.js",
                "import Fastify from 'fastify';\nexport const app = Fastify({ logger: true });\n",
                Lang::Ts,
                "server",
            ),
            (
                "src/app.ts",
                "export function build() {\n  return fastify<Server>({ logger: true });\n}\n",
                Lang::Ts,
                "server",
            ),
            (
                "src/build.ts",
                "export const build = () => fastify({ logger: true });\n",
                Lang::Ts,
                "server",
            ),
            (
                "src/adapters.ts",
                "export function fastify(handler: Handler) {\n  return (req, reply) => reply.send(handler(req));\n}\n",
                Lang::Ts,
                "library",
            ),
            (
                "speed.py",
                "def fastify(fn):\n    return fn\n\ntotal = fastify(sum)\n",
                Lang::Python,
                "library",
            ),
        ] {
            let dir = repo(&[(path, code)]);
            let report = crate::analyze::analyze_lang(&dir, lang).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{path}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_chi_router_is_a_server() {
        for (call, shape) in [
            ("chi.NewRouter()", "server"),
            ("chi.NewMux()", "server"),
            ("chi.New(3)", "cli"),
        ] {
            let main = format!("package main\n\nfunc main() {{\n\tr := {call}\n\t_ = r\n}}\n");
            let dir = repo(&[("main.go", &main)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Go).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{call}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_gorilla_mux_router_is_a_server() {
        let dir = repo(&[(
            "main.go",
            "package main\n\nfunc main() {\n\tr := mux.NewRouter()\n\t_ = r\n}\n",
        )]);
        let report = crate::analyze::analyze_lang(&dir, Lang::Go).unwrap();
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(plan.shape, "server", "{:?}", plan.entry_points);
    }

    #[test]
    fn a_koa_app_is_a_server() {
        let dir = repo(&[(
            "app.ts",
            "import Koa from 'koa';\nconst app = new Koa();\nexport default app;\n",
        )]);
        let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(plan.shape, "server", "{:?}", plan.entry_points);
    }

    #[test]
    fn a_tornado_app_is_a_server() {
        let dir = repo(&[(
            "app.py",
            "import tornado.web\n\napp = tornado.web.Application([])\n",
        )]);
        let report = crate::analyze::analyze_lang(&dir, Lang::Python).unwrap();
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(plan.shape, "server", "{:?}", plan.entry_points);
    }

    #[test]
    fn a_quarkus_app_is_a_server() {
        for (start, shape) in [
            ("Quarkus.run(args);", "server"),
            ("Quarkus.run(Hello.class, args);", "cli"),
            (
                "Quarkus.run(Hello.class, args);\n    Quarkus.waitForExit();",
                "server",
            ),
        ] {
            let app = format!(
                "import io.quarkus.runtime.Quarkus;\npublic class App {{\n  public static void main(String[] args) {{\n    {start}\n  }}\n}}\n"
            );
            let dir = repo(&[("src/main/java/App.java", &app)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Java).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{start}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn an_azure_functions_project_is_a_server() {
        let dir = repo(&[
            (
                "Functions.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk.Functions\"></Project>\n",
            ),
            (
                "Hello.cs",
                "public static class Hello { public static void Run() {} }\n",
            ),
        ]);
        let report = crate::analyze::analyze(&dir).unwrap();
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(plan.shape, "server", "{:?}", plan.entry_points);
        assert_eq!(plan.entry_points[0].kind, "server");
    }

    #[test]
    fn an_elysia_app_is_a_server() {
        let dir = repo(&[(
            "src/index.ts",
            "import { Elysia } from 'elysia';\nexport default new Elysia();\n",
        )]);
        let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(plan.shape, "server", "{:?}", plan.entry_points);
        assert_eq!(plan.entry_points[0].path, "src/index.ts");
    }

    #[test]
    fn a_hapi_app_is_a_server() {
        for (start, shape) in [
            (
                "const server = Hapi.server({ port: 3000 });\nawait server.start();\n",
                "server",
            ),
            ("export const name = 'Hapi';\n", "library"),
        ] {
            let dir = repo(&[("src/server.ts", start)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{start}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn an_adonis_app_is_a_server() {
        for (scripts, shape) in [
            (r#"{"dev": "node ace serve --watch"}"#, "server"),
            (r#"{"start": "ace serve"}"#, "server"),
            (r#"{"test": "node ace test"}"#, "library"),
            (r#"{"docs": "cd docs && node ace serve"}"#, "library"),
        ] {
            let dir = repo(&[
                (
                    "package.json",
                    &format!(r#"{{"name": "shop", "scripts": {scripts}}}"#),
                ),
                (
                    "start/routes.ts",
                    "export const total = (a: number) => a;\n",
                ),
            ]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{scripts}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_buffalo_app_is_a_server() {
        for (call, shape) in [
            ("buffalo.New(buffalo.Options{Env: env})", "server"),
            ("other.New(buffalo.Options{})", "cli"),
        ] {
            let main = format!("package main\n\nfunc main() {{\n\tapp := {call}\n\t_ = app\n}}\n");
            let dir = repo(&[("main.go", &main)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Go).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{call}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_go_zero_rest_server_is_a_server() {
        for (call, shape) in [
            ("rest.MustNewServer(c.RestConf)", "server"),
            ("rest.NewServer(c)", "cli"),
        ] {
            let main = format!("package main\n\nfunc main() {{\n\ts := {call}\n\ts.Start()\n}}\n");
            let dir = repo(&[("main.go", &main)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Go).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{call}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn an_aiohttp_app_is_a_server() {
        for (text, shape) in [
            (
                "from aiohttp import web\n\napp = web.Application()\n",
                "server",
            ),
            (
                "import aiohttp.web\n\napp = aiohttp.web.Application()\n",
                "server",
            ),
            ("def Application():\n    return 1\n", "library"),
            ("import myweb\n\napp = myweb.Application()\n", "library"),
        ] {
            let dir = repo(&[("app.py", text)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Python).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_django_ninja_api_is_a_server() {
        for (text, shape) in [
            ("from ninja import NinjaAPI\n\napi = NinjaAPI()\n", "server"),
            ("def ninja():\n    return 1\n", "library"),
        ] {
            let dir = repo(&[("api.py", text)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Python).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_grape_api_is_a_server() {
        for (text, shape) in [
            (
                "class API < Grape::API\n  get :hello do\n    { hello: 'world' }\n  end\nend\n",
                "server",
            ),
            ("class API\n  def hello\n  end\nend\n", "library"),
        ] {
            let dir = repo(&[("api.rb", text)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ruby).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_spark_java_app_is_a_server() {
        for (start, shape) in [
            (
                "import static spark.Spark.get;\npublic class App {\n  public static void main(String[] args) {\n    get(\"/hello\", (req, res) -> \"ok\");\n  }\n}\n",
                "server",
            ),
            (
                "import spark.Spark;\npublic class App {\n  public static void main(String[] args) {\n    Spark.port(8080);\n  }\n}\n",
                "server",
            ),
            (
                "public class App {\n  public static void main(String[] args) {\n    System.out.println(\"ok\");\n  }\n}\n",
                "cli",
            ),
        ] {
            let dir = repo(&[("src/main/java/App.java", start)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Java).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{start}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_jooby_app_is_a_server() {
        for (start, shape) in [
            (
                "public class App extends Jooby {\n  { get(\"/\", ctx -> \"ok\"); }\n  public static void main(String[] args) {\n    runApp(args, App::new);\n  }\n}\n",
                "server",
            ),
            (
                "public class App {\n  public static void main(String[] args) {\n    Jooby.runApp(args, App::new);\n  }\n}\n",
                "server",
            ),
            (
                "public class App {\n  public static void main(String[] args) {}\n}\n",
                "cli",
            ),
        ] {
            let dir = repo(&[("src/main/java/App.java", start)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Java).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{start}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_strapi_app_is_a_server() {
        for (scripts, shape) in [
            (r#"{"start": "strapi start"}"#, "server"),
            (r#"{"dev": "strapi develop"}"#, "server"),
            (r#"{"build": "strapi build"}"#, "library"),
            (r#"{"docs": "cd docs && strapi start"}"#, "library"),
        ] {
            let dir = repo(&[
                (
                    "package.json",
                    &format!(r#"{{"name": "shop", "scripts": {scripts}}}"#),
                ),
                ("src/index.ts", "export const total = (a: number) => a;\n"),
            ]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{scripts}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_falcon_api_is_a_server() {
        for (text, shape) in [
            ("import falcon\n\napi = falcon.API()\n", "server"),
            ("import falcon\n\napp = falcon.App()\n", "server"),
            ("def API():\n    return 1\n", "library"),
        ] {
            let dir = repo(&[("app.py", text)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Python).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn an_httprouter_is_a_server() {
        for (call, shape) in [
            ("httprouter.New()", "server"),
            ("httprouter.CleanPath(p)", "cli"),
        ] {
            let main = format!("package main\n\nfunc main() {{\n\tr := {call}\n\t_ = r\n}}\n");
            let dir = repo(&[("main.go", &main)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Go).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{call}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_roda_app_is_a_server() {
        for (text, shape) in [
            (
                "class App < Roda\n  route do |r|\n    r.root { \"ok\" }\n  end\nend\n",
                "server",
            ),
            ("class App\n  def hello\n  end\nend\n", "library"),
        ] {
            let dir = repo(&[("app.rb", text)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ruby).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_vertx_app_is_a_server() {
        for (start, shape) in [
            (
                "import io.vertx.core.Vertx;\npublic class App {\n  public static void main(String[] args) {\n    Vertx vertx = Vertx.vertx();\n  }\n}\n",
                "server",
            ),
            (
                "public class App {\n  public static void main(String[] args) {\n    System.out.println(\"ok\");\n  }\n}\n",
                "cli",
            ),
        ] {
            let dir = repo(&[("src/main/java/App.java", start)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Java).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{start}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_polka_app_is_a_server() {
        for (code, shape) in [
            (
                "import polka from 'polka';\nconst app = polka();\nexport default app;\n",
                "server",
            ),
            ("const app = new Polka();\nexport default app;\n", "server"),
            (
                "export function polka(handler) {\n  return handler;\n}\n",
                "library",
            ),
        ] {
            let dir = repo(&[("src/app.ts", code)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{code}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_martini_app_is_a_server() {
        for (call, shape) in [
            ("martini.Classic()", "server"),
            ("martini.New()", "server"),
            ("martini.Env = martini.Dev", "cli"),
        ] {
            let main = format!("package main\n\nfunc main() {{\n\tm := {call}\n\t_ = m\n}}\n");
            let dir = repo(&[("main.go", &main)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Go).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{call}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_helidon_app_is_a_server() {
        for (start, shape) in [
            (
                "import io.helidon.webserver.WebServer;\npublic class App {\n  public static void main(String[] args) {\n    WebServer.builder().port(8080).build();\n  }\n}\n",
                "server",
            ),
            (
                "public class App {\n  public static void main(String[] args) {\n    System.out.println(\"ok\");\n  }\n}\n",
                "cli",
            ),
        ] {
            let dir = repo(&[("src/main/java/App.java", start)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Java).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{start}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_ratpack_app_is_a_server() {
        for (start, shape) in [
            (
                "import ratpack.server.RatpackServer;\npublic class App {\n  public static void main(String[] args) throws Exception {\n    RatpackServer.start(s -> s.handlers(c -> c.get(ctx -> ctx.render(\"ok\"))));\n  }\n}\n",
                "server",
            ),
            (
                "import ratpack.server.RatpackServer;\npublic class App {\n  public static void main(String[] args) {\n    RatpackServer.of(s -> s);\n  }\n}\n",
                "server",
            ),
            (
                "public class App {\n  public static void main(String[] args) {\n    System.out.println(\"ok\");\n  }\n}\n",
                "cli",
            ),
        ] {
            let dir = repo(&[("src/main/java/App.java", start)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Java).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{start}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_swoole_http_server_is_a_server() {
        for (text, shape) in [
            (
                "<?php\n$http = new Swoole\\Http\\Server(\"127.0.0.1\", 9501);\n$http->start();\n",
                "server",
            ),
            ("<?php\necho \"ok\";\n", "library"),
        ] {
            let dir = repo(&[("server.php", text)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Php).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_feathers_app_is_a_server() {
        for (code, shape) in [
            (
                "import feathers from '@feathersjs/feathers';\nconst app = feathers();\nexport default app;\n",
                "server",
            ),
            ("export default feathers();\n", "server"),
            (
                "export function feathers(handler) {\n  return handler;\n}\n",
                "library",
            ),
        ] {
            let dir = repo(&[("src/app.ts", code)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{code}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_sails_app_is_a_server() {
        for (code, shape) in [
            (
                "import sails from 'sails';\nsails.lift({\n  port: 1337,\n});\n",
                "server",
            ),
            (
                "export function lift(opts) {\n  return opts;\n}\n",
                "library",
            ),
        ] {
            let dir = repo(&[("src/app.ts", code)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{code}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_gatsby_app_is_a_server() {
        for (scripts, shape) in [
            (r#"{"develop": "gatsby develop"}"#, "server"),
            (r#"{"start": "gatsby serve"}"#, "server"),
            (r#"{"build": "gatsby build"}"#, "library"),
            (r#"{"docs": "cd docs && gatsby develop"}"#, "library"),
        ] {
            let dir = repo(&[
                (
                    "package.json",
                    &format!(r#"{{"name": "shop", "scripts": {scripts}}}"#),
                ),
                ("src/index.ts", "export const total = (a: number) => a;\n"),
            ]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{scripts}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_macaron_app_is_a_server() {
        for (call, shape) in [
            ("macaron.Classic()", "server"),
            ("macaron.New()", "server"),
            ("macaron.Env = macaron.DEV", "cli"),
        ] {
            let main = format!("package main\n\nfunc main() {{\n\tm := {call}\n\t_ = m\n}}\n");
            let dir = repo(&[("main.go", &main)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Go).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{call}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_kratos_app_is_a_server() {
        for (call, shape) in [("kratos.New()", "server"), ("other.New()", "cli")] {
            let main = format!("package main\n\nfunc main() {{\n\ta := {call}\n\t_ = a\n}}\n");
            let dir = repo(&[("main.go", &main)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Go).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{call}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_cherrypy_app_is_a_server() {
        for (text, shape) in [
            ("import cherrypy\n\ncherrypy.quickstart(Root())\n", "server"),
            ("def quickstart():\n    return 1\n", "library"),
        ] {
            let dir = repo(&[("app.py", text)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Python).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_pyramid_app_is_a_server() {
        for (text, shape) in [
            (
                "from pyramid.config import Configurator\n\nconfig = Configurator()\napp = config.make_wsgi_app()\n",
                "server",
            ),
            ("def make_wsgi_app():\n    return 1\n", "library"),
        ] {
            let dir = repo(&[("app.py", text)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Python).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_slim_app_is_a_server() {
        for (text, shape) in [
            (
                "<?php\n$app = Slim\\Factory\\AppFactory::create();\n$app->run();\n",
                "server",
            ),
            (
                "<?php\nuse Slim\\Factory\\AppFactory;\n$app = AppFactory::createFromContainer($c);\n",
                "server",
            ),
            ("<?php\n$app = OrderAppFactory::create();\n", "library"),
            ("<?php\necho \"ok\";\n", "library"),
        ] {
            let dir = repo(&[("src/app.php", text)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Php).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_hanami_app_is_a_server() {
        for (text, shape) in [
            ("class App < Hanami::Application\nend\n", "server"),
            ("class App < Hanami::App\nend\n", "server"),
            ("class App\n  def hello\n  end\nend\n", "library"),
        ] {
            let dir = repo(&[("app.rb", text)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ruby).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn an_undertow_app_is_a_server() {
        for (start, shape) in [
            (
                "import io.undertow.Undertow;\npublic class App {\n  public static void main(String[] args) {\n    Undertow.builder().addHttpListener(8080, \"localhost\").build();\n  }\n}\n",
                "server",
            ),
            (
                "public class App {\n  public static void main(String[] args) {\n    System.out.println(\"ok\");\n  }\n}\n",
                "cli",
            ),
        ] {
            let dir = repo(&[("src/main/java/App.java", start)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Java).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{start}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_loopback_app_is_a_server() {
        for (code, shape) in [
            (
                "import { RestApplication } from '@loopback/rest';\nconst app = new RestApplication();\nexport default app;\n",
                "server",
            ),
            (
                "import {RestApplication} from '@loopback/rest';\n\nexport class ShopApplication extends BootMixin(\n  ServiceMixin(RepositoryMixin(RestApplication)),\n) {}\n",
                "server",
            ),
            (
                "import {RestApplication} from '@loopback/rest';\n\nexport const bind = (app: RestApplication) => app;\n",
                "library",
            ),
            ("export class Application {\n  start() {}\n}\n", "library"),
        ] {
            let dir = repo(&[("src/app.ts", code)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{code}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn an_ember_app_is_a_server() {
        for (keywords, scripts, shape) in [
            ("[]", r#"{"start": "ember serve"}"#, "server"),
            ("[]", r#"{"build": "ember build"}"#, "library"),
            ("[]", r#"{"docs": "cd docs && ember serve"}"#, "library"),
            (
                r#"["ember-addon"]"#,
                r#"{"start": "ember serve"}"#,
                "library",
            ),
        ] {
            let dir = repo(&[
                (
                    "package.json",
                    &format!(r#"{{"name": "shop", "keywords": {keywords}, "scripts": {scripts}}}"#),
                ),
                ("src/index.ts", "export const total = (a: number) => a;\n"),
            ]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(
                plan.shape, shape,
                "{keywords} {scripts}: {:?}",
                plan.entry_points
            );
        }
    }

    #[test]
    fn a_dash_app_is_a_server() {
        for (code, shape) in [
            ("import dash\napp = dash.Dash(__name__)\n", "server"),
            (
                "from dash import Dash\n\napp = Dash(__name__)\nserver = app.server\n",
                "server",
            ),
            (
                "class Dash(tuple):\n    pass\n\nline = Dash((4, 2))\n",
                "library",
            ),
            ("def dash(name):\n    return name\n", "library"),
        ] {
            let dir = repo(&[("app.py", code)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Python).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{code}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_hug_api_is_a_server() {
        for (code, shape) in [
            (
                "import hug\n\n\n@hug.get('/total')\ndef total(a: int):\n    return a\n",
                "server",
            ),
            (
                "import hug\nimport routes\n\nhug.API(__name__).http.serve()\n",
                "server",
            ),
            (
                "import hug\n\nAPI = hug.API('git')\n\n\n@hug.cli(api=API)\ndef push():\n    return 1\n\n\nif __name__ == '__main__':\n    API.cli()\n",
                "cli",
            ),
            ("def API(name):\n    return name\n", "library"),
        ] {
            let dir = repo(&[("app.py", code)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Python).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{code}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn an_apollo_server_is_a_server() {
        for (code, shape) in [
            (
                "import { ApolloServer } from '@apollo/server';\nconst server = new ApolloServer({ typeDefs, resolvers });\nexport default server;\n",
                "server",
            ),
            (
                "import { ApolloServer } from '@apollo/server';\nconst server = new ApolloServer<MyContext>({ typeDefs, resolvers });\nexport default server;\n",
                "server",
            ),
            (
                "export function Apollo(handler) {\n  return handler;\n}\n",
                "library",
            ),
        ] {
            let dir = repo(&[("src/app.ts", code)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ts).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{code}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_kitex_server_is_a_server() {
        for (import, call, shape) in [
            (
                "rpc \"github.com/cloudwego/kitex/server\"",
                "rpc.NewServer()",
                "server",
            ),
            (
                "\"example.com/demo/kitex_gen/foo/echo\"",
                "echo.NewServer(handler)",
                "server",
            ),
            (
                "\"example.com/demo/kitex_gen/types\"",
                "types.NewServer()",
                "cli",
            ),
            (
                "\"github.com/cloudwego/kitex/server/genericserver\"",
                "genericserver.NewServer(handler, g)",
                "server",
            ),
            ("\"example.com/kitex\"", "kitex.NewServer()", "cli"),
        ] {
            let main = format!(
                "package main\nimport {import}\nfunc main() {{\n\ta := {call}\n\t_ = a\n}}\n"
            );
            let dir = repo(&[("main.go", &main)]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Go).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{call}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_rack_app_is_a_server() {
        let shape = |files: &[(&str, &str)]| {
            let dir = repo(files);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ruby).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            plan.shape
        };
        let app = ("app.rb", "class App\n  def self.call(env)\n  end\nend\n");
        assert_eq!(
            shape(&[app, ("config.ru", "require_relative 'app'\nrun App\n")]),
            "server"
        );
        assert_eq!(shape(&[app]), "library");
        let gem = (
            "demo.gemspec",
            "Gem::Specification.new do |s|\n  s.name = 'demo'\nend\n",
        );
        assert_eq!(
            shape(&[app, gem, ("config.ru", "run Combustion::Application\n")]),
            "library"
        );
    }

    #[test]
    fn the_rails_gem_declares_its_parts() {
        let declared = |gemfile: &str| {
            let dir = repo(&[
                ("Gemfile", gemfile),
                (
                    "lib/a.rb",
                    "require \"active_support/core_ext\"\nmodule A\n  def self.total(a) = a\nend\n",
                ),
            ]);
            let report = crate::analyze::analyze_lang(&dir, Lang::Ruby).unwrap();
            let app = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            app.dependencies
                .iter()
                .find(|d| d.name == "active_support")
                .map(|d| d.declared)
        };
        assert_eq!(declared("gem \"rails\"\n"), Some(true));
        assert_eq!(declared("gem \"sinatra\"\n"), Some(false));
    }

    #[test]
    fn a_ruby_main_guard_is_an_entry_point_however_it_is_written() {
        for guard in [
            "__FILE__ == $0",
            "$0 == __FILE__",
            "__FILE__ == $PROGRAM_NAME",
            "$PROGRAM_NAME == __FILE__",
        ] {
            let dir = repo(&[(
                "tool.rb",
                &format!("def double(x)\n  x * 2\nend\n\nputs double(2) if {guard}\n"),
            )]);
            let report = crate::analyze::analyze(&dir).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, "cli", "{guard}");
        }
    }

    fn gem_executables(spec: &str) -> Vec<String> {
        let dir = repo(&[(
            "demo.gemspec",
            &format!("Gem::Specification.new do |s|\n{spec}\nend\n"),
        )]);
        let found = manifest_entries(&dir, Lang::Ruby);
        std::fs::remove_dir_all(&dir).unwrap();
        found.into_iter().map(|e| e.path).collect()
    }

    #[test]
    fn gemspec_executables_are_in_bin_unless_bindir_says_otherwise() {
        let list = "  s.executables = [\"demo\"]";
        assert_eq!(gem_executables(list), ["bin/demo"]);
        assert_eq!(
            gem_executables(&format!("  # s.bindir = \"old\"\n{list}")),
            ["bin/demo"]
        );
        assert_eq!(
            gem_executables(&format!("  s.bindir = \"exe\"\n{list}")),
            ["exe/demo"]
        );
    }

    #[test]
    fn gemspec_literals_cannot_hide_or_replace_real_assignments() {
        assert_eq!(
            gem_executables(
                r#"s.description = %q{It doesn't match s.executables = ['fake']}
s.summary = <<~DOC
  a stray apostrophe ' and s.bindir = "never"
DOC
s.author = "\é"
s.bindir = "exe"; s.name = 'example s.bindir = "wrong"'
s.executables = ["real"]; s.summary = 'try s.executables = ["wrong"]'"#
            ),
            ["exe/real"]
        );
    }

    #[test]
    fn gemspec_dynamic_commands_and_comments_are_not_executable_names() {
        assert_eq!(
            gem_executables(
                r##"s.executables = ["one", # "two"
             "#{name}", "three"].freeze"##
            ),
            ["bin/one", "bin/three"]
        );
    }

    #[test]
    fn gemspec_uses_the_first_list_and_the_final_known_directory() {
        let spec = r#"s.bindir = "exe"
s.executables = ["demo"]
if false
  s.executables = []
end"#;
        assert_eq!(gem_executables(spec), ["exe/demo"]);
        let unknown = format!("{spec}\ns.bindir = some_directory");
        assert!(gem_executables(&unknown).is_empty());
        assert_eq!(
            gem_executables(&format!("{unknown}\ns.bindir = 'cmd'")),
            ["cmd/demo"]
        );
    }

    #[test]
    fn gemspec_paths_use_decoded_literals() {
        let spec = r#"s.bindir = "ex\x65"
s.executables = ["de\x6do", 'it\'s', "na\xc3\xafve"]"#;
        assert_eq!(gem_executables(spec), ["exe/demo", "exe/it's", "exe/naïve"]);
    }

    #[test]
    fn frozen_gemspec_executables_keep_their_names() {
        assert_eq!(
            gem_executables("  s.executables = [\"one\".freeze, 'two'.freeze]"),
            ["bin/one", "bin/two"]
        );
    }

    #[test]
    fn gemspec_executables_take_every_word_list_delimiter() {
        assert_eq!(
            gem_executables("  # s.executables = %w{old}\n  s.executables = %w[demo.freeze]"),
            ["bin/demo.freeze"]
        );
        for list in [
            "%w[a b]", "%w(a b)", "%w{a b}", "%w<a b>", "%w|a b|", "%w{a\tb}",
        ] {
            assert_eq!(
                gem_executables(&format!("  s.executables = {list}")),
                ["bin/a", "bin/b"],
                "{list}"
            );
        }
    }

    #[test]
    fn executables_are_read_from_every_gemspec_in_the_root() {
        let dir = repo(&[
            (
                "a.gemspec",
                "Gem::Specification.new do |s|\n  s.executables = [\"a\"]\nend\n",
            ),
            (
                "b.gemspec",
                "Gem::Specification.new do |s|\n  s.bindir = \"exe\"\n  s.executables = %w[b]\nend\n",
            ),
        ]);
        let found = manifest_entries(&dir, Lang::Ruby);
        std::fs::remove_dir_all(&dir).unwrap();
        let paths: Vec<String> = found.into_iter().map(|e| e.path).collect();
        assert_eq!(paths, ["bin/a", "exe/b"]);
    }

    #[test]
    fn an_executable_declared_by_two_gemspecs_is_listed_once() {
        let dir = repo(&[
            (
                "a.gemspec",
                "Gem::Specification.new do |s|\n  s.executables = [\"tool\"]\nend\n",
            ),
            (
                "b.gemspec",
                "Gem::Specification.new do |s|\n  s.executables = [\"tool\"]\nend\n",
            ),
        ]);
        let found = manifest_entries(&dir, Lang::Ruby);
        std::fs::remove_dir_all(&dir).unwrap();
        let paths: Vec<String> = found.into_iter().map(|e| e.path).collect();
        assert_eq!(paths, ["bin/tool"]);
    }

    #[test]
    fn gemspec_description_string_is_not_an_executable_assignment() {
        let dir = repo(&[(
            "a.gemspec",
            "Gem::Specification.new do |s|\n  s.description = 'Set s.executables = [\"x\"] to ship a command'\n  s.bindir = 'bin'\nend\n",
        )]);
        let found = manifest_entries(&dir, Lang::Ruby);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn distinct_executable_names_sharing_a_path_are_both_kept() {
        let dir = repo(&[(
            "package.json",
            r#"{"name":"demo","bin":{"tool":"cli.js","tool-admin":"cli.js"}}"#,
        )]);
        let found = manifest_entries(&dir, Lang::Ts);
        std::fs::remove_dir_all(&dir).unwrap();
        let names: Vec<Option<&str>> = found.iter().map(|e| e.name.as_deref()).collect();
        assert!(
            names.contains(&Some("tool")) && names.contains(&Some("tool-admin")),
            "{found:?}"
        );
    }

    #[test]
    fn gemspec_discovery_skips_a_directory_named_like_a_gemspec() {
        let dir = repo(&[(
            "a.gemspec",
            "Gem::Specification.new do |s|\n  s.executables = [\"a\"]\nend\n",
        )]);
        std::fs::create_dir(dir.join("z.gemspec")).unwrap();
        let found = manifest_entries(&dir, Lang::Ruby);
        std::fs::remove_dir_all(&dir).unwrap();
        let paths: Vec<String> = found.into_iter().map(|e| e.path).collect();
        assert_eq!(paths, ["bin/a"]);
    }

    #[cfg(unix)]
    #[test]
    fn gemspec_discovery_skips_a_named_pipe() {
        use std::os::unix::fs::FileTypeExt;

        let dir = repo(&[(
            "a.gemspec",
            "Gem::Specification.new do |s|\n  s.executables = [\"a\"]\nend\n",
        )]);
        let fifo = dir.join("b.gemspec");
        let created = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .is_ok_and(|status| status.success());
        if !created {
            // No `mkfifo` on this machine: the metadata filter still applies, nothing to check.
            std::fs::remove_dir_all(&dir).unwrap();
            return;
        }
        assert!(std::fs::metadata(&fifo).unwrap().file_type().is_fifo());
        let found = manifest_entries(&dir, Lang::Ruby);
        std::fs::remove_dir_all(&dir).unwrap();
        let paths: Vec<String> = found.into_iter().map(|e| e.path).collect();
        assert_eq!(paths, ["bin/a"]);
    }

    #[test]
    fn a_csproj_output_type_may_have_a_condition() {
        for (csproj, exe) in [
            (
                r#"<OutputType Condition="'$(TargetFramework)' == 'net8.0'">Exe</OutputType>"#,
                true,
            ),
            (
                r#"<OutputType Condition="'$(Major)' > '5'">Exe</OutputType>"#,
                true,
            ),
            (
                r#"<OutputType Condition="'$(X)' == 'Exe'">Library</OutputType>"#,
                false,
            ),
            ("<OutputTypeName>Exe</OutputTypeName>", false),
        ] {
            assert_eq!(output_type_is_exe(csproj), exe, "{csproj}");
        }
    }

    #[test]
    fn an_app_of_a_web_framework_is_a_server() {
        for (lang, file, text, shape) in [
            (
                Lang::Go,
                "main.go",
                "package main\n\nfunc main() {\n\tr := gin.Default()\n\tr.Run()\n}\n",
                "server",
            ),
            (
                Lang::Go,
                "main.go",
                "package main\n\nfunc main() {\n\ts := grpc.NewServer()\n\ts.Serve(l)\n}\n",
                "server",
            ),
            (
                Lang::Python,
                "app.py",
                "app = Starlette(routes=[])\n",
                "server",
            ),
            (Lang::Python, "app.py", "box = Bottle(3)\n", "library"),
            (
                Lang::Ruby,
                "app.rb",
                "require \"sinatra\"\n\nget \"/\" do\n  \"hi\"\nend\n",
                "server",
            ),
            (
                Lang::Ruby,
                "app.rb",
                "# require \"sinatra\"\nmodule App; end\n",
                "library",
            ),
            (
                Lang::Java,
                "App.java",
                "class App { public static void main(String[] a) { Javalin.create().start(7070); } }\n",
                "server",
            ),
        ] {
            let dir = repo(&[(file, text)]);
            let report = crate::analyze::analyze_lang(&dir, lang).unwrap();
            let plan = whole_app(&dir, &report);
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(plan.shape, shape, "{text}: {:?}", plan.entry_points);
        }
    }

    #[test]
    fn a_webassembly_project_is_not_a_server() {
        let kinds = |project: &str| {
            let dir = repo(&[("App.csproj", project)]);
            let found = manifest_entries(&dir, Lang::Csharp);
            std::fs::remove_dir_all(&dir).unwrap();
            found.into_iter().map(|e| e.kind).collect::<Vec<_>>()
        };
        assert!(kinds(r#"<Project Sdk="Microsoft.NET.Sdk.WebAssembly"></Project>"#).is_empty());
        for web in [
            r#"<Project Sdk="Microsoft.NET.Sdk.Web"></Project>"#,
            r#"<Project Sdk="Microsoft.NET.Sdk.Web/8.0.100"></Project>"#,
            r#"<Project><Sdk Name="Microsoft.NET.Sdk.Web" /></Project>"#,
        ] {
            assert_eq!(kinds(web), ["server"], "{web}");
        }
    }

    #[test]
    fn a_worker_service_is_an_entry_point() {
        let dir = repo(&[(
            "src/Jobs/Jobs.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk.Worker"></Project>"#,
        )]);
        let found = manifest_entries(&dir, Lang::Csharp);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].kind, found[0].path.as_str()), ("cli", "src/Jobs"));
    }

    #[test]
    fn a_utf16_source_file_still_names_its_entry_point() {
        // analyze decodes UTF-16 by its byte-order mark (PowerShell saves scripts that way);
        // whole_app reading the same file must find the entry point too.
        let dir = repo(&[("tool.ps1", "")]);
        let source = "param([string]$Name)\nWrite-Output $Name\n";
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(source.encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(dir.join("tool.ps1"), bytes).unwrap();
        let report = crate::analyze::analyze(&dir).unwrap();
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(plan.shape, "cli", "{:?}", plan.entry_points);
        assert!(
            plan.entry_points
                .iter()
                .any(|e| e.kind == "cli" && e.path == "tool.ps1"),
            "{:?}",
            plan.entry_points
        );
    }
    #[test]
    fn a_utf16_go_file_is_not_a_cli_entry() {
        // Go requires UTF-8; analyze reports "unable to read main.go as UTF-8", so whole_app must
        // not decode the file and classify it as a CLI entry either.
        let dir = repo(&[("main.go", "")]);
        let source = "package main\nfunc main() {}\n";
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(source.encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(dir.join("main.go"), bytes).unwrap();
        let report = crate::analyze::analyze(&dir).unwrap();
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            !plan.entry_points.iter().any(|e| e.kind == "cli"),
            "{:?}",
            plan.entry_points
        );
    }

    #[test]
    fn a_utf16_pyproject_is_not_a_cli_manifest() {
        // TOML is UTF-8; a UTF-16 pyproject.toml is not a valid manifest and must not add scripts.
        let dir = repo(&[(
            "src/lib.py",
            "def add(a: int, b: int) -> int:\n    return a + b\n",
        )]);
        let source = "[project]\nname = \"x\"\n[project.scripts]\nx = \"lib:add\"\n";
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(source.encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(dir.join("pyproject.toml"), bytes).unwrap();
        let report = crate::analyze::analyze(&dir).unwrap();
        let plan = whole_app(&dir, &report);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_ne!(plan.shape, "cli", "{:?}", plan.entry_points);
    }

    #[test]
    fn a_lossy_package_bin_path_is_not_a_cli_entry() {
        let dir = repo(&[("index.js", "")]);
        let mut bytes = b"{\"name\":\"app\",\"bin\":\"bin/caf".to_vec();
        bytes.push(0xe9);
        bytes.extend_from_slice(b"\"}");
        std::fs::write(dir.join("package.json"), bytes).unwrap();
        let entries = manifest_entries(&dir, Lang::Ts);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            entries.iter().all(|e| !e.evidence.contains("package.json")),
            "{entries:?}"
        );
    }
}
