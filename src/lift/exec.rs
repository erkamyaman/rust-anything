//! Ask Clippy which calls resolve to process APIs, after rustc has selected
//! targets, expanded macros and resolved methods. Source syntax is used only to
//! recover literal arguments at the reported spans, never to infer a binding.
use anyhow::{Context, Result, bail, ensure};
use proc_macro2::{TokenStream, TokenTree};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;
use syn::Expr;
use syn::parse::Parser;
use syn::spanned::Spanned;
use syn::visit::Visit;

const CONFIG: &str = r#"disallowed-methods = [
    { path = "std::process::Command::new", reason = "lift-command" },
    { path = "std::os::unix::process::CommandExt::exec", reason = "lift-exec" },
    { path = "std::os::unix::process::CommandExt::process_group", reason = "lift-builder" },
    { path = "std::os::unix::process::CommandExt::uid", reason = "lift-builder" },
    { path = "std::os::unix::process::CommandExt::gid", reason = "lift-builder" },
    { path = "std::os::unix::process::CommandExt::arg0", reason = "lift-builder" },
    { path = "std::os::unix::process::CommandExt::pre_exec", reason = "lift-builder" },
    { path = "std::process::Command::arg", reason = "lift-builder" },
    { path = "std::process::Command::args", reason = "lift-builder" },
    { path = "std::process::Command::env", reason = "lift-builder" },
    { path = "std::process::Command::envs", reason = "lift-builder" },
    { path = "std::process::Command::env_remove", reason = "lift-builder" },
    { path = "std::process::Command::env_clear", reason = "lift-builder" },
    { path = "std::process::Command::current_dir", reason = "lift-builder" },
    { path = "std::process::Command::stdin", reason = "lift-builder" },
    { path = "std::process::Command::stdout", reason = "lift-builder" },
    { path = "std::process::Command::stderr", reason = "lift-builder" },
]
"#;

/// How a process start names its program.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Program {
    /// A string literal: the scan can compare it with the original's interpreters and entry.
    Literal(String),
    /// A program derived from `current_exe`: the binary starts itself (or a sibling it ships).
    SelfExe,
    /// A local bound from an expression that names one of the binaries the lift ships.
    Product,
    /// Anything else: the lift cannot tell whether it is the original.
    Unknown,
}

pub(super) type Spawns = BTreeSet<(PathBuf, usize, Program)>;

type Features = BTreeSet<String>;

/// Cargo can build a path dependency more than once (e.g. build vs normal
/// dependency). Keep the actual sets separate: a union can hide negative cfgs.
#[derive(Default)]
pub(super) struct HostGraph {
    dependencies: BTreeMap<PathBuf, BTreeSet<Features>>,
    tools: Option<ProbeTools>,
}

impl HostGraph {
    pub(super) fn unscanned(&self) -> impl Iterator<Item = &PathBuf> {
        self.dependencies.keys()
    }

    pub(super) fn scan(
        &mut self,
        dir: &Path,
        target: &Path,
        app: bool,
        products: &BTreeSet<String>,
    ) -> Result<Spawns> {
        let manifest = dir.join("Cargo.toml").canonicalize()?;
        let tools = match &self.tools {
            Some(tools) => tools,
            None => self.tools.insert(ProbeTools::new()?),
        };
        let probe = Probe {
            manifest: &manifest,
            target,
            tools,
            products,
        };
        let mut spawns = Spawns::new();
        let defaults = probe.run(None, app.then_some(&mut self.dependencies), &mut spawns)?;
        if let Some(variants) = self.dependencies.remove(&manifest) {
            for features in variants.difference(&defaults) {
                let observed = probe.run(Some(features), None, &mut spawns)?;
                ensure!(
                    observed.contains(features),
                    "could not reproduce app dependency features {features:?}"
                );
            }
        }
        Ok(spawns)
    }
}

// One temporary tool per lift, built with the host rustc already required
// by Cargo. No shell quoting, persistent installation or nightly APIs.
struct ProbeTools {
    dir: PathBuf,
    wrapper: PathBuf,
}

impl ProbeTools {
    fn new() -> Result<Self> {
        let dir = crate::app::temp_dir("lift-clippy")?;
        let wrapper = dir.join(format!("probe-wrapper{}", std::env::consts::EXE_SUFFIX));
        let tools = Self { dir, wrapper };
        let source = tools.dir.join("probe_wrapper.rs");
        std::fs::write(&source, include_str!("probe_wrapper.rs.in"))?;
        std::fs::write(tools.dir.join("clippy.toml"), CONFIG)?;
        let output = crate::process::output(
            Command::new("rustc")
                .arg("--edition=2024")
                .arg(source)
                .arg("-o")
                .arg(&tools.wrapper),
            crate::process::BUILD,
        )?;
        ensure!(
            output.status.success(),
            "cannot build process probe: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(tools)
    }
}

impl Drop for ProbeTools {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct Probe<'a> {
    manifest: &'a Path,
    target: &'a Path,
    tools: &'a ProbeTools,
    /// Binary names the lifted app and its staged crates ship (`bridge`, `bb-cli`, ...).
    products: &'a BTreeSet<String>,
}

impl Probe<'_> {
    fn run(
        &self,
        features: Option<&Features>,
        mut dependencies: Option<&mut BTreeMap<PathBuf, BTreeSet<Features>>>,
        spawns: &mut Spawns,
    ) -> Result<BTreeSet<Features>> {
        let scratch = &self.tools.dir;
        let dir = self
            .manifest
            .parent()
            .context("missing package directory")?;
        let report = scratch.join("messages.jsonl");
        let errors = scratch.join("stderr");
        // Cargo's default targets include both lib and bins, but not test harnesses.
        // Keep this probe separate from the normal, project-configured -D warnings
        // gate. Force diagnostics even under a source-level allow attribute.
        let mut cmd = Command::new("cargo");
        cmd.args([
            "clippy",
            "--quiet",
            "--no-deps",
            "--message-format=json",
            "--manifest-path",
        ])
        .arg(self.manifest);
        if let Some(features) = features {
            cmd.args(["--lib", "--no-default-features"]);
            for feature in features {
                cmd.arg("--features").arg(feature);
            }
        }
        // The driver sets bare `--cfg clippy`. Declare only a named value
        // as expected so rustc reports actual uses of the bare predicate,
        // including those expanded from macros, not strings or data inputs.
        cmd.args([
            "--",
            "--force-warn",
            "clippy::disallowed_methods",
            "--force-warn",
            "unexpected_cfgs",
            "--check-cfg",
            "cfg(any())",
            "--check-cfg",
            "cfg(feature,values(any()))",
            "--check-cfg",
            r#"cfg(clippy,values("lift-host-probe"))"#,
        ])
        .env("RUSTC_WRAPPER", &self.tools.wrapper)
        .env("CLIPPY_CONF_DIR", scratch)
        .env("CARGO_TARGET_DIR", self.target)
        // The usual tail capture could drop the first finding in a large crate.
        .stdout(File::create(&report)?)
        .stderr(File::create(&errors)?);
        let status = crate::process::status(&mut cmd, crate::process::BUILD)?;
        let mut files = BTreeMap::<PathBuf, BTreeMap<_, Sites>>::new();
        let mut observed = BTreeSet::new();
        let mut workspace = None;
        let mut complete = false;
        for line in BufReader::new(File::open(report)?).lines() {
            let mut event: Value =
                serde_json::from_str(&line?).context("invalid Cargo diagnostic")?;
            if event["reason"] == "build-finished" {
                complete = event["success"] == true;
                continue;
            }
            if event["reason"] == "compiler-artifact"
                && event["package_id"]
                    .as_str()
                    .is_some_and(|id| id.starts_with("path+"))
            {
                let path = Path::new(
                    event["manifest_path"]
                        .as_str()
                        .context("missing artifact manifest")?,
                )
                .canonicalize()?;
                if matches!(
                    event["target"]["kind"][0].as_str(),
                    Some("custom-build" | "bin")
                ) {
                    continue;
                }
                let enabled: Features = serde_json::from_value(event["features"].take())?;
                if path == self.manifest {
                    observed.insert(enabled);
                } else if let Some(deps) = dependencies.as_deref_mut() {
                    deps.entry(path).or_default().insert(enabled);
                }
                continue;
            }
            if event["reason"] != "compiler-message" {
                continue;
            }
            let msg = &event["message"];
            if msg["level"] == "error" {
                bail!("{}", msg["message"].as_str().unwrap_or("compiler error"));
            }
            if msg["code"]["code"] == "unexpected_cfgs"
                && msg["children"].as_array().is_some_and(|notes| {
                    notes.iter().any(|note| {
                        note["message"]
                            .as_str()
                            .is_some_and(|s| s.contains("lift-host-probe"))
                    })
                })
            {
                let span = primary_span(msg)?;
                bail!(
                    "{}:{}: cfg(clippy) can change the host build",
                    span["file_name"].as_str().context("missing cfg source")?,
                    span["line_start"]
                );
            }
            if msg["code"]["code"] != "clippy::disallowed_methods" {
                continue;
            }
            let kind = msg["children"]
                .as_array()
                .and_then(|notes| {
                    notes
                        .iter()
                        .find_map(|note| match note["message"].as_str()? {
                            "lift-command" => Some(Kind::New),
                            "lift-exec" => Some(Kind::Exec),
                            "lift-builder" => Some(Kind::Builder),
                            _ => None,
                        })
                })
                .context("unrecognized process diagnostic")?;
            let span = primary_span(msg)?;
            let path = Path::new(span["file_name"].as_str().context("missing source path")?);
            let path = workspace_root(self.manifest, &mut workspace)?
                .join(path)
                .canonicalize()?;
            let target = &event["target"];
            let identity = (
                target["kind"][0]
                    .as_str()
                    .context("missing target kind")?
                    .to_owned(),
                target["name"]
                    .as_str()
                    .context("missing target name")?
                    .to_owned(),
                span["expansion"].to_string(),
            );
            let end = span["byte_end"].as_u64().context("missing byte offset")? as usize;
            let line = span["line_start"].as_u64().context("missing source line")? as usize;
            files
                .entry(path)
                .or_default()
                .entry(identity)
                .or_default()
                .insert(end, (line, kind));
        }
        ensure!(
            status.success() && complete,
            "cargo clippy did not complete: {}",
            std::fs::read_to_string(errors)?.trim()
        );
        for (path, groups) in files {
            let bytes =
                std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
            let source = std::str::from_utf8(&bytes)?;
            // Rustc reports offsets in the original bytes, including the BOM
            // and shebang. Blank them rather than shifting every later span.
            let body = source.strip_prefix('\u{feff}').unwrap_or(source);
            let skip = if let Some(rest) = body.strip_prefix("#!")
                && !rest.trim_start().starts_with('[')
            {
                source.find('\n').unwrap_or(source.len())
            } else {
                source.len() - body.len()
            };
            let mut bytes = bytes;
            bytes[..skip].fill(b' ');
            let source = std::str::from_utf8(&bytes)?;
            let path = path.strip_prefix(dir).unwrap_or(&path);
            let tokens = source
                .parse::<TokenStream>()
                .map_err(|_| anyhow::anyhow!("cannot inspect {}", path.display()))?;
            let syntax = Syntax::parse(tokens, self.products);
            for sites in groups.values() {
                syntax.classify(path, sites, spawns);
            }
        }
        Ok(observed)
    }
}

fn workspace_root<'a>(manifest: &Path, workspace: &'a mut Option<PathBuf>) -> Result<&'a Path> {
    if workspace.is_none() {
        let output = crate::process::output(
            Command::new("cargo")
                .args([
                    "locate-project",
                    "--workspace",
                    "--message-format",
                    "plain",
                    "--manifest-path",
                ])
                .arg(manifest),
            crate::process::BUILD,
        )?;
        ensure!(output.status.success(), "cannot locate Cargo workspace");
        let root = PathBuf::from(std::str::from_utf8(&output.stdout)?.trim_end());
        *workspace = root.parent().map(Path::to_owned);
    }
    workspace.as_deref().context("missing workspace root")
}

fn primary_span(msg: &Value) -> Result<&Value> {
    msg["spans"]
        .as_array()
        .and_then(|spans| spans.iter().find(|s| s["is_primary"] == true))
        .context("compiler diagnostic missing its primary span")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    New,
    Builder,
    Exec,
}

type Sites = BTreeMap<usize, (usize, Kind)>;

// Syntax belongs to the file. Resolution belongs to one target and expansion.
// Record only syntactic relationships; never infer a method's identity by name.
#[derive(Default)]
struct Syntax {
    programs: BTreeMap<usize, Program>,
    receivers: BTreeMap<usize, usize>,
    /// Names bound in the current function or block to a value derived from `current_exe`.
    self_locals: Vec<BTreeSet<String>>,
    /// Names bound in the current function or block to a path naming a shipped binary.
    product_locals: Vec<BTreeSet<String>>,
    /// Binary names the lift ships (`bridge`, `bb-cli`, ...).
    products: BTreeSet<String>,
}

impl Syntax {
    fn parse(tokens: TokenStream, products: &BTreeSet<String>) -> Self {
        let mut syntax = Self {
            products: products.clone(),
            ..Self::default()
        };
        if let Ok(file) = syn::parse2::<syn::File>(tokens.clone()) {
            syntax.visit_file(&file);
        } else if let Ok(stmts) = syn::Block::parse_within.parse2(tokens) {
            for stmt in &stmts {
                syntax.visit_stmt(stmt);
            }
        }
        syntax
    }

    fn classify(&self, path: &Path, sites: &Sites, spawns: &mut Spawns) {
        for (&end, &(line, kind)) in sites {
            match kind {
                Kind::Builder => continue,
                Kind::Exec if self.fresh(end, sites) => continue,
                Kind::Exec => {
                    spawns.insert((path.to_owned(), line, Program::Unknown));
                }
                Kind::New => {
                    let program = self.programs.get(&end).cloned().unwrap_or(Program::Unknown);
                    spawns.insert((path.to_owned(), line, program));
                }
            }
        }
    }

    fn fresh(&self, mut end: usize, sites: &Sites) -> bool {
        while let Some(&receiver) = self.receivers.get(&end) {
            match sites.get(&receiver) {
                Some((_, Kind::New)) => return true,
                Some((_, Kind::Builder)) => end = receiver,
                _ => break,
            }
        }
        false
    }

    fn receiver(&mut self, end: usize, expr: &Expr) {
        let receiver = match expr {
            Expr::Reference(r) => return self.receiver(end, &r.expr),
            Expr::Paren(p) => return self.receiver(end, &p.expr),
            Expr::MethodCall(call) => call.method.span().byte_range().end,
            Expr::Call(call) => call.func.span().byte_range().end,
            _ => return,
        };
        self.receivers.insert(end, receiver);
    }
}

impl<'ast> Visit<'ast> for Syntax {
    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        self.receiver(call.method.span().byte_range().end, &call.receiver);
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        let end = call.func.span().byte_range().end;
        if let Some(arg) = call.args.first() {
            self.argument(end, arg);
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_block(&mut self, block: &'ast syn::Block) {
        self.self_locals.push(BTreeSet::new());
        self.product_locals.push(BTreeSet::new());
        syn::visit::visit_block(self, block);
        self.self_locals.pop();
        self.product_locals.pop();
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        syn::visit::visit_local(self, local);
        let Some(init) = &local.init else {
            return;
        };
        if self.is_direct_self(&init.expr) {
            self.bind_pat(&local.pat, true);
        } else if self.names_product(&init.expr) {
            self.bind_pat(&local.pat, false);
        }
    }

    fn visit_item_macro(&mut self, item: &'ast syn::ItemMacro) {
        if !item.mac.path.is_ident("macro_rules") {
            return;
        }
        // Only parse transcribers. Invocation tokens can be reordered or
        // discarded and do not establish a receiver relationship.
        let mut tokens = item.mac.tokens.clone().into_iter();
        while let Some(token) = tokens.next() {
            if matches!(token, TokenTree::Punct(p) if p.as_char() == '>')
                && let Some(TokenTree::Group(body)) = tokens.next()
            {
                if let Ok(stmts) = syn::Block::parse_within.parse2(transcriber(body.stream())) {
                    for stmt in &stmts {
                        self.visit_stmt(stmt);
                    }
                } else {
                    self.literal_arguments(body.stream());
                }
            }
        }
    }
}

impl Syntax {
    fn argument(&mut self, end: usize, arg: &Expr) {
        self.receiver(end, arg);
        let program = self.program(arg);
        self.programs.insert(end, program);
    }

    /// A literal program keeps its text; a program derived from `current_exe` is marked as the
    /// binary starting itself; anything else stays unknown so the lift still refuses it.
    fn program(&self, mut arg: &Expr) -> Program {
        while let Expr::Reference(reference) = arg {
            arg = &reference.expr;
        }
        while let Expr::Paren(paren) = arg {
            arg = &paren.expr;
        }
        if let Expr::Lit(lit) = arg
            && let syn::Lit::Str(text) = &lit.lit
        {
            return Program::Literal(text.value());
        }
        if let Expr::Path(path) = arg
            && let Some(ident) = path.path.get_ident()
        {
            let name = ident.to_string();
            if self.is_self_local(&name) {
                return Program::SelfExe;
            }
            if self
                .product_locals
                .iter()
                .any(|scope| scope.contains(&name))
            {
                return Program::Product;
            }
        }
        if self.is_direct_self(arg) {
            Program::SelfExe
        } else {
            Program::Unknown
        }
    }

    fn is_self_local(&self, name: &str) -> bool {
        self.self_locals.iter().any(|scope| scope.contains(name))
    }

    /// Whether a string literal names one of the binaries the lift ships: `bridge`, `bridge.exe`,
    /// `bb-cli`, `bb-cli.exe` and so on. A local bound from an expression containing one is a
    /// product entry point, not the original.
    fn is_product_name(&self, value: &str) -> bool {
        self.products
            .iter()
            .any(|name| value == name || value.strip_suffix(".exe") == Some(name.as_str()))
    }

    fn names_product(&self, expr: &Expr) -> bool {
        struct ProductScan<'a> {
            syntax: &'a Syntax,
            found: bool,
        }
        impl<'ast> Visit<'ast> for ProductScan<'_> {
            fn visit_lit(&mut self, lit: &'ast syn::Lit) {
                if let syn::Lit::Str(text) = lit
                    && self.syntax.is_product_name(&text.value())
                {
                    self.found = true;
                }
                syn::visit::visit_lit(self, lit);
            }
        }
        let mut scan = ProductScan {
            syntax: self,
            found: false,
        };
        scan.visit_expr(expr);
        scan.found
    }

    /// A program is the current executable when it is a `current_exe` call, a method chain rooted
    /// at one, or a local bound directly from one. A parameter, or an `if`/`match`/helper call
    /// that merely contains a self local, is not recognized: it stays unknown and still blocks.
    fn is_direct_self(&self, expr: &Expr) -> bool {
        let mut expr = expr;
        loop {
            match expr {
                Expr::Reference(reference) => expr = &reference.expr,
                Expr::Paren(paren) => expr = &paren.expr,
                Expr::Try(try_expr) => expr = &try_expr.expr,
                Expr::Await(await_expr) => expr = &await_expr.base,
                Expr::MethodCall(call) => expr = &call.receiver,
                Expr::Field(field) => expr = &field.base,
                Expr::Call(call) => {
                    return matches!(&*call.func, Expr::Path(path)
                        if path.path.segments.last().is_some_and(|segment| segment.ident == "current_exe"));
                }
                _ => return false,
            }
        }
    }

    fn bind(&mut self, ident: &syn::Ident, self_bound: bool) {
        let name = ident.to_string();
        if name == "_" {
            return;
        }
        let locals = if self_bound {
            &mut self.self_locals
        } else {
            &mut self.product_locals
        };
        if let Some(scope) = locals.last_mut() {
            scope.insert(name);
        }
    }

    fn bind_pat(&mut self, pat: &syn::Pat, self_bound: bool) {
        match pat {
            syn::Pat::Ident(ident) => self.bind(&ident.ident, self_bound),
            syn::Pat::Paren(paren) => self.bind_pat(&paren.pat, self_bound),
            syn::Pat::Reference(reference) => self.bind_pat(&reference.pat, self_bound),
            syn::Pat::Type(typed) => self.bind_pat(&typed.pat, self_bound),
            syn::Pat::Tuple(tuple) => {
                for elem in &tuple.elems {
                    self.bind_pat(elem, self_bound);
                }
            }
            syn::Pat::TupleStruct(tuple) => {
                for elem in &tuple.elems {
                    self.bind_pat(elem, self_bound);
                }
            }
            syn::Pat::Struct(strukt) => {
                for field in &strukt.fields {
                    self.bind_pat(&field.pat, self_bound);
                }
            }
            syn::Pat::Slice(slice) => {
                for elem in &slice.elems {
                    self.bind_pat(elem, self_bound);
                }
            }
            syn::Pat::Or(or) => {
                for case in &or.cases {
                    self.bind_pat(case, self_bound);
                }
            }
            _ => {}
        }
    }

    // A repetition can make the enclosing arm invalid as unexpanded Rust.
    // Recover only self-contained literal arguments keyed by callee span;
    // only a compiler-confirmed constructor can consume them. Neither macro
    // invocation arguments nor this fallback establish receiver identity.
    fn literal_arguments(&mut self, tokens: TokenStream) {
        let mut previous = None;
        let mut statement_start = true;
        for token in tokens {
            if let TokenTree::Group(group) = &token {
                if let Some(end) = previous
                    && group.delimiter() == proc_macro2::Delimiter::Parenthesis
                    && let Ok(arg) = syn::parse2::<Expr>(group.stream())
                {
                    self.argument(end, &arg);
                } else if statement_start && group.delimiter() == proc_macro2::Delimiter::Brace {
                    // Descend only into standalone blocks. A metavariable or
                    // repetition can supply the `!` before an invocation group.
                    self.literal_arguments(group.stream());
                }
            }
            statement_start = matches!(&token, TokenTree::Punct(p) if p.as_char() == ';');
            previous = match token {
                TokenTree::Ident(i) => Some(i.span().byte_range().end),
                _ => None,
            };
        }
    }
}

// A sole argument like `.arg($a)` is opaque but does not obscure the
// receiver. Never remove `$` between tokens: it can supply the `!` in a
// nested invocation, where apparent calls are really arbitrary macro input.
fn transcriber(tokens: TokenStream) -> TokenStream {
    tokens
        .into_iter()
        .map(|token| {
            let TokenTree::Group(g) = token else {
                return token;
            };
            let mut inner = g.stream().into_iter();
            let body = if g.delimiter() == proc_macro2::Delimiter::Parenthesis
                && matches!(inner.next(), Some(TokenTree::Punct(p)) if p.as_char() == '$')
                && let Some(TokenTree::Ident(arg)) = inner.next()
                && inner.next().is_none()
            {
                TokenStream::from(TokenTree::Ident(arg))
            } else {
                transcriber(g.stream())
            };
            let mut group = proc_macro2::Group::new(g.delimiter(), body);
            group.set_span(g.span());
            TokenTree::Group(group)
        })
        .collect()
}
