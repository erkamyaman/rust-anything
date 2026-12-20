//! The module a computed `require` or `import()` loads, when its argument is fixed when the file
//! loads: `require(path.join(__dirname, "lib.js"))` loads one file of the repository, as a
//! literal `require("./lib.js")` does.
//!
//! An argument is fixed when it is built only from string literals, template literals whose
//! parts are fixed, `__dirname` and `__filename`, `+`, `path.join`, `path.resolve` with
//! `__dirname` in front and `path.dirname`, and `const` bindings of such expressions. Anything
//! else (a parameter, `process.argv`, `process.cwd()`, a `let`) depends on how the program runs.

use std::collections::{HashMap, HashSet};

use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, ImportDeclaration,
    ImportDeclarationSpecifier, Program, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::operator::BinaryOperator;

/// How deeply nested an expression is read before giving up.
const MAX_DEPTH: usize = 32;

/// A value known when the file loads.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    /// A string, such as `"./lib"`: `require` reads it as a specifier.
    Text(String),
    /// A path inside the file's own folder, written relative to it with `/` (`""` is the
    /// folder itself, `"../lib/a.js"` a sibling folder's file).
    Here(String),
}

/// What a file's own bindings say about its paths.
pub(super) struct StaticPaths {
    /// `const` bindings with a fixed value.
    values: HashMap<String, Value>,
    /// Names bound to Node's `path` module.
    modules: HashSet<String>,
    /// Names bound to one of its functions: `const { join } = require("path")`.
    functions: HashMap<String, PathFn>,
    /// Every name the file binds, so a global such as `__dirname` is known not to be shadowed.
    bound: HashSet<String>,
    /// The file's own name, for `__filename`.
    file_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PathFn {
    Join,
    Resolve,
    Dirname,
}

impl PathFn {
    fn named(name: &str) -> Option<Self> {
        match name {
            "join" => Some(Self::Join),
            "resolve" => Some(Self::Resolve),
            "dirname" => Some(Self::Dirname),
            _ => None,
        }
    }
}

impl StaticPaths {
    pub(super) fn of(program: &Program<'_>, path: &str) -> Self {
        let mut bindings = Bindings::default();
        bindings.visit_program(program);
        // A name bound twice (a `const` in two scopes, or a parameter of the same name) could
        // mean either: leave it unknown.
        let counts = bindings.counts;
        let once = |name: &String| counts.get(name) == Some(&1);
        let mut paths = Self {
            values: HashMap::new(),
            modules: bindings.modules.into_iter().filter(once).collect(),
            functions: bindings
                .functions
                .into_iter()
                .filter(|(n, _)| once(n))
                .collect(),
            bound: counts.keys().cloned().collect(),
            file_name: path.rsplit(['/', '\\']).next().unwrap_or(path).to_string(),
        };
        // In source order, so a binding finds the value of one it uses.
        let mut consts = Consts {
            paths: &mut paths,
            counts: &counts,
        };
        consts.visit_program(program);
        paths
    }

    /// The specifier `expr` loads, when it is fixed: `"./lib.js"` for
    /// `path.join(__dirname, "lib.js")`.
    pub(super) fn specifier(&self, expr: &Expression<'_>) -> Option<String> {
        Some(match self.eval(expr, 0)? {
            Value::Text(text) => text,
            Value::Here(rel) if rel.is_empty() => ".".to_string(),
            Value::Here(rel) if rel == ".." || rel.starts_with("../") => rel,
            Value::Here(rel) => format!("./{rel}"),
        })
    }

    fn eval(&self, expr: &Expression<'_>, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        match expr.get_inner_expression() {
            Expression::StringLiteral(s) => Some(Value::Text(s.value.display().to_string())),
            Expression::TemplateLiteral(t) => {
                let mut value = Value::Text(String::new());
                for (i, quasi) in t.quasis.iter().enumerate() {
                    value = concat(
                        value,
                        Value::Text(quasi.value.cooked?.display().to_string()),
                    )?;
                    if let Some(part) = t.expressions.get(i) {
                        value = concat(value, self.eval(part, depth + 1)?)?;
                    }
                }
                Some(value)
            }
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if let Some(value) = self.values.get(name) {
                    return Some(value.clone());
                }
                match name {
                    _ if self.bound.contains(name) => None,
                    "__dirname" => Some(Value::Here(String::new())),
                    "__filename" => Some(Value::Here(self.file_name.clone())),
                    _ => None,
                }
            }
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Addition => concat(
                self.eval(&b.left, depth + 1)?,
                self.eval(&b.right, depth + 1)?,
            ),
            Expression::CallExpression(call) => {
                let function = self.path_fn(call)?;
                let mut args = Vec::with_capacity(call.arguments.len());
                for arg in &call.arguments {
                    args.push(self.eval(arg.as_expression()?, depth + 1)?);
                }
                apply(function, args)
            }
            _ => None,
        }
    }

    /// Which function of the `path` module `call` calls, if any.
    fn path_fn(&self, call: &CallExpression<'_>) -> Option<PathFn> {
        match call.callee.get_inner_expression() {
            Expression::Identifier(id) => self.functions.get(id.name.as_str()).copied(),
            Expression::StaticMemberExpression(member) => {
                let function = PathFn::named(member.property.name.as_str())?;
                self.is_path_module(&member.object).then_some(function)
            }
            _ => None,
        }
    }

    /// `path`, `require("path")` or `path.posix` (`path.win32` joins with `\`).
    fn is_path_module(&self, expr: &Expression<'_>) -> bool {
        match expr.get_inner_expression() {
            Expression::Identifier(id) => self.modules.contains(id.name.as_str()),
            Expression::CallExpression(call) => requires_path(call),
            Expression::StaticMemberExpression(member) => {
                member.property.name == "posix" && self.is_path_module(&member.object)
            }
            _ => false,
        }
    }
}

/// `a + b` for fixed values.
fn concat(left: Value, right: Value) -> Option<Value> {
    match (left, right) {
        (Value::Text(a), Value::Text(b)) => Some(Value::Text(a + &b)),
        (Value::Text(a), here) if a.is_empty() => Some(here),
        // `__dirname + "/lib.js"`; `__dirname + "lib.js"` names a file beside the folder.
        (Value::Here(rel), Value::Text(b)) if !rel.is_empty() || b.starts_with('/') => {
            normalize(&(rel + &b)).map(Value::Here)
        }
        _ => None,
    }
}

/// `path.join`, `path.resolve` or `path.dirname` on fixed values, with POSIX rules.
fn apply(function: PathFn, args: Vec<Value>) -> Option<Value> {
    match function {
        PathFn::Join => {
            let mut args = args.into_iter();
            match args.next() {
                None => Some(Value::Text(".".to_string())),
                Some(Value::Here(rel)) => {
                    let mut joined = rel;
                    for arg in args {
                        let Value::Text(part) = arg else { return None };
                        joined = format!("{joined}/{part}");
                    }
                    normalize(&joined).map(Value::Here)
                }
                // `path.join("a", "b")` is a specifier, not a path in this folder.
                Some(Value::Text(first)) => {
                    let mut joined = first;
                    for arg in args {
                        let Value::Text(part) = arg else { return None };
                        joined = format!("{joined}/{part}");
                    }
                    Some(Value::Text(normalize_text(&joined)))
                }
            }
        }
        PathFn::Resolve => {
            // Starts from the last absolute argument; without one, from the working directory.
            let start = args.iter().rposition(|a| match a {
                Value::Here(_) => true,
                Value::Text(t) => t.starts_with('/'),
            })?;
            let mut args = args.into_iter().skip(start);
            let Some(Value::Here(rel)) = args.next() else {
                return None;
            };
            let mut joined = rel;
            for arg in args {
                let Value::Text(part) = arg else { return None };
                joined = format!("{joined}/{part}");
            }
            normalize(&joined).map(Value::Here)
        }
        PathFn::Dirname => match <[Value; 1]>::try_from(args).ok()? {
            [Value::Here(rel)] => normalize(&format!("{rel}/..")).map(Value::Here),
            [Value::Text(_)] => None,
        },
    }
}

/// `a/./b/../c` as `a/c`, relative to the file's folder; `..` past it stays in front.
fn normalize(path: &str) -> Option<String> {
    if path.contains('\\') {
        // A Windows separator: the path is not the same on every machine.
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// `path.join` of relative strings: normalized, `"."` when empty, a leading `/` kept.
fn normalize_text(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            _ => parts.push(part),
        }
    }
    match (absolute, parts.is_empty()) {
        (true, _) => format!("/{}", parts.join("/")),
        (false, true) => ".".to_string(),
        (false, false) => parts.join("/"),
    }
}

fn is_path_specifier(spec: &str) -> bool {
    matches!(
        spec,
        "path" | "node:path" | "path/posix" | "node:path/posix"
    )
}

/// `require("path")` or `require("node:path")`.
fn requires_path(call: &CallExpression<'_>) -> bool {
    matches!(call.callee.get_inner_expression(), Expression::Identifier(id) if id.name == "require")
        && matches!(
            call.arguments.first(),
            Some(Argument::StringLiteral(s)) if s.value.as_str().is_some_and(is_path_specifier)
        )
}

/// Every name the file binds, and the names it gives the `path` module and its functions.
#[derive(Default)]
struct Bindings {
    counts: HashMap<String, usize>,
    modules: Vec<String>,
    functions: Vec<(String, PathFn)>,
}

impl Bindings {
    /// `{ join, resolve: r }` of the `path` module.
    fn path_functions(&mut self, pattern: &BindingPattern<'_>) {
        let BindingPattern::ObjectPattern(object) = pattern else {
            return;
        };
        for property in &object.properties {
            let Some(function) = ["join", "resolve", "dirname"]
                .into_iter()
                .find(|n| property.key.is_specific_static_name(n))
                .and_then(PathFn::named)
            else {
                continue;
            };
            if let BindingPattern::BindingIdentifier(id) = &property.value {
                self.functions
                    .push((id.name.as_str().to_string(), function));
            }
        }
    }
}

impl<'a> Visit<'a> for Bindings {
    fn visit_binding_identifier(&mut self, it: &oxc_ast::ast::BindingIdentifier<'a>) {
        *self.counts.entry(it.name.as_str().to_string()).or_default() += 1;
    }

    fn visit_variable_declaration(&mut self, it: &VariableDeclaration<'a>) {
        for declarator in &it.declarations {
            let requires = declarator.init.as_ref().is_some_and(|init| {
                matches!(
                    init.get_inner_expression(),
                    Expression::CallExpression(call) if requires_path(call)
                )
            });
            if !requires {
                continue;
            }
            match &declarator.id {
                BindingPattern::BindingIdentifier(id) => {
                    self.modules.push(id.name.as_str().to_string());
                }
                pattern => self.path_functions(pattern),
            }
        }
        walk::walk_variable_declaration(self, it);
    }

    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        if it.source.value.as_str().is_some_and(is_path_specifier)
            && let Some(specifiers) = &it.specifiers
        {
            for specifier in specifiers {
                match specifier {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                        self.modules.push(s.local.name.as_str().to_string());
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                        self.modules.push(s.local.name.as_str().to_string());
                    }
                    ImportDeclarationSpecifier::ImportSpecifier(s) => {
                        if let Some(function) = PathFn::named(s.imported.name().as_str()) {
                            self.functions
                                .push((s.local.name.as_str().to_string(), function));
                        }
                    }
                }
            }
        }
        walk::walk_import_declaration(self, it);
    }
}

/// The values of `const` bindings bound once, read in source order.
struct Consts<'s> {
    paths: &'s mut StaticPaths,
    counts: &'s HashMap<String, usize>,
}

impl<'a> Visit<'a> for Consts<'_> {
    fn visit_variable_declaration(&mut self, it: &VariableDeclaration<'a>) {
        if it.kind == VariableDeclarationKind::Const {
            for declarator in &it.declarations {
                if let (BindingPattern::BindingIdentifier(id), Some(init)) =
                    (&declarator.id, &declarator.init)
                    && self.counts.get(id.name.as_str()) == Some(&1)
                    && let Some(value) = self.paths.eval(init, 0)
                {
                    self.paths
                        .values
                        .insert(id.name.as_str().to_string(), value);
                }
            }
        }
        walk::walk_variable_declaration(self, it);
    }
}
