//! The module a computed `require` or `import()` loads, when its argument is fixed when the file
//! loads: `require(path.join(__dirname, "lib.js"))` loads one file of the repository, as a
//! literal `require("./lib.js")` does.
//!
//! An argument is fixed when it is built only from string literals, template literals whose
//! parts are fixed, `__dirname` and `__filename`, `+`, `path.join`, `path.resolve` with
//! `__dirname` in front and `path.dirname`, and `const` bindings of such expressions. Anything
//! else (a parameter, `process.argv`, `process.cwd()`, a `let`) depends on how the program runs.
//! The `path` module counts only through a `const` or an import that the file reads only as
//! `path.<name>`, and `require` and `__dirname` only when the file never binds or writes them:
//! anything else may have been replaced before the call. A binding counts only when the
//! module's top level declares it and no other declaration in the file has its name, so a free
//! name in a function never reads a `const` of another function.

use std::collections::{HashMap, HashSet};

use oxc_ast::ast::{
    Argument, AssignmentTarget, BindingPattern, CallExpression, Declaration, Expression,
    IdentifierReference, ImportDeclaration, ImportDeclarationSpecifier, Program,
    SimpleAssignmentTarget, Statement, StaticMemberExpression, UnaryExpression,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

/// How deeply nested an expression is read before giving up.
const MAX_DEPTH: usize = 32;

/// The longest value read, in bytes: a module path longer than this is not worth reading, and
/// `const b = a + a` repeated would otherwise build gigabytes.
const MAX_BYTES: usize = 4096;

/// How many bytes of `const` values one file keeps.
const MAX_KEPT: usize = 1 << 20;

/// Properties of the `path` module that are objects, which an alias could change.
const PATH_OBJECTS: [&str; 3] = ["posix", "win32", "default"];

/// A value known when the file loads.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Value {
    /// A string, such as `"./lib"`: `require` reads it as a specifier.
    Text(String),
    /// A path in the file's own folder: the folder `up` levels above it, then `rest` as written,
    /// `""` or text that starts with `/` (`"/lib/"` for `__dirname + "/lib/"`). Node normalizes
    /// a path only in `path.join` and `path.resolve`, so `+` keeps what it is given.
    Here { up: usize, rest: String },
}

impl Value {
    fn len(&self) -> usize {
        match self {
            Value::Text(text) => text.len(),
            Value::Here { rest, .. } => rest.len(),
        }
    }
}

/// What a file's own bindings say about its paths.
pub(super) struct StaticPaths {
    /// `const` bindings with a fixed value.
    values: HashMap<String, Value>,
    /// Names bound to Node's `path` module.
    modules: HashSet<String>,
    /// Names bound to one of its functions: `const { join } = require("path")`.
    functions: HashMap<String, PathFn>,
    /// Every name the file binds or writes, so a global such as `__dirname` or `require` is
    /// known not to be shadowed or replaced.
    bound: HashSet<String>,
    /// `require("path")` is Node's module, unchanged.
    require_path: bool,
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
        let Bindings {
            counts,
            aliases,
            modules,
            functions,
            written,
            refs,
            member_refs,
            ..
        } = bindings;
        let require = !counts.contains_key("require") && !written.contains("require");
        let top = top_level_names(program);
        // A name of the module used other than as `path.<name>` may be an alias that changes
        // it, and a change to the module is seen by every name of it.
        let patched = written.contains("require")
            || aliases
                .iter()
                .any(|name| written.contains(name) || refs.get(name) != member_refs.get(name));
        // A name bound twice (a `const` in two scopes, or a parameter of the same name) could
        // mean either, and one bound only inside a function is not what a free name elsewhere
        // reads: leave both unknown.
        let once = |name: &String| {
            counts.get(name) == Some(&1) && top.contains(name) && !written.contains(name)
        };
        let trusted = |name: &String, needs_require: bool| {
            !patched && (require || !needs_require) && once(name)
        };
        let mut paths = Self {
            values: HashMap::new(),
            modules: modules
                .into_iter()
                .filter(|(n, r)| trusted(n, *r))
                .map(|(n, _)| n)
                .collect(),
            functions: functions
                .into_iter()
                .filter(|(n, _, r)| trusted(n, *r))
                .map(|(n, f, _)| (n, f))
                .collect(),
            bound: counts.keys().chain(&written).cloned().collect(),
            require_path: require && !patched,
            file_name: path.rsplit(['/', '\\']).next().unwrap_or(path).to_string(),
        };
        // In source order, so a binding finds the value of one it uses.
        let mut consts = Consts {
            paths: &mut paths,
            counts: &counts,
            top: &top,
            kept: 0,
        };
        consts.visit_program(program);
        paths
    }

    /// `require` is Node's own: the file never binds or writes the name.
    pub(super) fn require_is_node(&self) -> bool {
        !self.bound.contains("require")
    }

    /// The specifier `expr` loads, when it is fixed: `"./lib.js"` for
    /// `path.join(__dirname, "lib.js")`.
    pub(super) fn specifier(&self, expr: &Expression<'_>) -> Option<String> {
        Some(match self.eval(expr, 0)? {
            Value::Text(text) => text,
            // `require` normalizes an absolute path; a trailing `/` asks for a folder.
            Value::Here { up, rest } => {
                let (up, segments) = climb(up, &rest);
                let mut specifier = match (up, segments.is_empty()) {
                    (0, true) => ".".to_string(),
                    (0, false) => format!("./{segments}"),
                    (up, true) => vec![".."; up].join("/"),
                    (up, false) => format!("{}/{segments}", vec![".."; up].join("/")),
                };
                if rest.ends_with('/') && !segments.is_empty() {
                    specifier.push('/');
                }
                specifier
            }
        })
    }

    fn eval(&self, expr: &Expression<'_>, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        match expr.get_inner_expression() {
            Expression::StringLiteral(s) => capped(s.value.display().to_string()).map(Value::Text),
            Expression::TemplateLiteral(t) => {
                let mut value = Value::Text(String::new());
                for (i, quasi) in t.quasis.iter().enumerate() {
                    value = concat(
                        value,
                        Value::Text(capped(quasi.value.cooked?.display().to_string())?),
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
                    "__dirname" => Some(Value::Here {
                        up: 0,
                        rest: String::new(),
                    }),
                    "__filename" => Some(Value::Here {
                        up: 0,
                        rest: format!("/{}", self.file_name),
                    }),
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
            Expression::CallExpression(call) => self.require_path && requires_path(call),
            Expression::StaticMemberExpression(member) => {
                member.property.name == "posix" && self.is_path_module(&member.object)
            }
            _ => false,
        }
    }
}

/// `text` when it is short enough to read.
fn capped(text: String) -> Option<String> {
    (text.len() <= MAX_BYTES).then_some(text)
}

/// `a + b` for fixed values, as written.
fn concat(left: Value, right: Value) -> Option<Value> {
    if left.len() + right.len() > MAX_BYTES {
        return None;
    }
    match (left, right) {
        (Value::Text(a), Value::Text(b)) => Some(Value::Text(a + &b)),
        (Value::Text(a), here) if a.is_empty() => Some(here),
        (here, Value::Text(b)) if b.is_empty() => Some(here),
        // `__dirname + "/lib.js"`; `__dirname + "lib.js"` names a file beside the folder, and
        // a `\` is a separator only on Windows.
        (Value::Here { up, rest }, Value::Text(b))
            if !b.contains('\\') && (!rest.is_empty() || b.starts_with('/')) =>
        {
            Some(Value::Here {
                up,
                rest: rest + &b,
            })
        }
        _ => None,
    }
}

/// `path.join`, `path.resolve` or `path.dirname` on fixed values, as Node's POSIX functions
/// compute them.
fn apply(function: PathFn, args: Vec<Value>) -> Option<Value> {
    // A `\` is a separator only on Windows.
    if args
        .iter()
        .any(|a| matches!(a, Value::Text(t) if t.contains('\\')))
    {
        return None;
    }
    // `join` and `resolve` leave out empty arguments; `dirname` reads its first one only.
    let mut args = args.into_iter().filter(move |a| {
        function == PathFn::Dirname || !matches!(a, Value::Text(t) if t.is_empty())
    });
    match function {
        PathFn::Join => match args.next() {
            None => Some(Value::Text(".".to_string())),
            Some(Value::Here { up, rest }) => below(up, &(rest + &texts(args)?), true),
            // `path.join("a", "b")` is a specifier, not a path in this folder.
            Some(Value::Text(first)) => {
                capped(normalize(&(first + &texts(args)?))).map(Value::Text)
            }
        },
        PathFn::Resolve => {
            // Starts from the last absolute argument; without one, from the working directory.
            let args: Vec<Value> = args.collect();
            let start = args.iter().rposition(|a| match a {
                Value::Here { .. } => true,
                Value::Text(t) => t.starts_with('/'),
            })?;
            let mut args = args.into_iter().skip(start);
            let Some(Value::Here { up, rest }) = args.next() else {
                return None;
            };
            below(up, &(rest + &texts(args)?), false)
        }
        PathFn::Dirname => match <[Value; 1]>::try_from(args.collect::<Vec<_>>()).ok()? {
            // The last segment goes as written (`/a/..` gives `/a`); with none in `rest`, the
            // folder's own.
            [Value::Here { up, rest }] => Some(
                match Some(rest.trim_end_matches('/'))
                    .filter(|r| !r.is_empty())
                    .and_then(|r| r.rfind('/'))
                {
                    Some(end) => Value::Here {
                        up,
                        rest: rest[..end].to_string(),
                    },
                    None => Value::Here {
                        up: up + 1,
                        rest: String::new(),
                    },
                },
            ),
            [Value::Text(_)] => None,
        },
    }
}

/// `"/a/b"` for the text arguments `"a"`, `"b"`; `None` for a path argument after the first.
fn texts(args: impl Iterator<Item = Value>) -> Option<String> {
    let mut joined = String::new();
    for arg in args {
        let Value::Text(part) = arg else { return None };
        joined.push('/');
        joined.push_str(&part);
        if joined.len() > MAX_BYTES {
            return None;
        }
    }
    Some(joined)
}

/// `tail` below the folder `up` levels up, normalized as `path.join` (`trailing`: a trailing
/// `/` is kept) or `path.resolve` (it is not) does.
fn below(up: usize, tail: &str, trailing: bool) -> Option<Value> {
    let (up, segments) = climb(up, tail);
    let slash = if trailing && tail.ends_with('/') {
        "/"
    } else {
        ""
    };
    let rest = if segments.is_empty() {
        slash.to_string()
    } else {
        format!("/{segments}{slash}")
    };
    Some(Value::Here {
        up,
        rest: capped(rest)?,
    })
}

/// `tail` below the folder `up` levels up as that many levels and the segments below them:
/// `(1, "b")` for `0, "/a/../../b"`.
fn climb(up: usize, tail: &str) -> (usize, String) {
    let normal = normalize_string(tail, true);
    let mut segments = normal.split('/').filter(|s| !s.is_empty()).peekable();
    let mut up = up;
    while segments.next_if_eq(&"..").is_some() {
        up += 1;
    }
    (up, segments.collect::<Vec<_>>().join("/"))
}

/// Node's POSIX `normalizeString`: empty and `.` segments left out, `..` taking the segment
/// before it and, with none, kept when `above_root`.
fn normalize_string(path: &str, above_root: bool) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            ".." if !above_root => {}
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// Node's `path.posix.normalize`: a leading and a trailing `/` kept, `"."` when empty.
fn normalize(path: &str) -> String {
    if path.is_empty() {
        return ".".to_string();
    }
    let absolute = path.starts_with('/');
    let trailing = path.ends_with('/');
    let mut normal = normalize_string(path, !absolute);
    if normal.is_empty() {
        return match (absolute, trailing) {
            (true, _) => "/",
            (false, true) => "./",
            (false, false) => ".",
        }
        .to_string();
    }
    if trailing {
        normal.push('/');
    }
    if absolute {
        format!("/{normal}")
    } else {
        normal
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

/// The names the module's own top level declares: its variables and imports.
fn top_level_names(program: &Program<'_>) -> HashSet<String> {
    let mut names = HashSet::new();
    for statement in &program.body {
        let declaration = match statement {
            Statement::VariableDeclaration(declaration) => declaration,
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(declaration) => declaration,
                _ => continue,
            },
            Statement::ImportDeclaration(import) => {
                for specifier in import.specifiers.iter().flatten() {
                    names.insert(specifier.local().name.as_str().to_string());
                }
                continue;
            }
            _ => continue,
        };
        for declarator in &declaration.declarations {
            for id in declarator.id.get_binding_identifiers() {
                names.insert(id.name.as_str().to_string());
            }
        }
    }
    names
}

/// Every name the file binds or writes, the names it gives the `path` module and its
/// functions, and how it reads them.
#[derive(Default)]
struct Bindings {
    counts: HashMap<String, usize>,
    /// Every name bound to the `path` module, by any declaration.
    aliases: Vec<String>,
    /// Names bound to it by `const` or an import, and whether through `require`.
    modules: Vec<(String, bool)>,
    functions: Vec<(String, PathFn, bool)>,
    /// Names read in an assignment target, an update or a `delete`: `p` in `p = x`, `p.join = x`.
    written: HashSet<String>,
    refs: HashMap<String, usize>,
    /// References as `name.<property>`, with `name.posix` counted only as `name.posix.<property>`.
    member_refs: HashMap<String, usize>,
    /// Inside an assignment target, an update or a `delete`.
    writing: usize,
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
                    .push((id.name.as_str().to_string(), function, true));
            }
        }
    }

    fn writing(&mut self, walk: impl FnOnce(&mut Self)) {
        self.writing += 1;
        walk(self);
        self.writing -= 1;
    }
}

impl<'a> Visit<'a> for Bindings {
    fn visit_binding_identifier(&mut self, it: &oxc_ast::ast::BindingIdentifier<'a>) {
        *self.counts.entry(it.name.as_str().to_string()).or_default() += 1;
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        let name = it.name.as_str();
        *self.refs.entry(name.to_string()).or_default() += 1;
        if self.writing > 0 {
            self.written.insert(name.to_string());
        }
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        let object = match it.object.get_inner_expression() {
            Expression::StaticMemberExpression(inner)
                if PATH_OBJECTS.contains(&inner.property.name.as_str()) =>
            {
                inner.object.get_inner_expression()
            }
            object => object,
        };
        if let Expression::Identifier(id) = object
            && !PATH_OBJECTS.contains(&it.property.name.as_str())
        {
            *self
                .member_refs
                .entry(id.name.as_str().to_string())
                .or_default() += 1;
        }
        walk::walk_static_member_expression(self, it);
    }

    fn visit_assignment_target(&mut self, it: &AssignmentTarget<'a>) {
        self.writing(|v| walk::walk_assignment_target(v, it));
    }

    fn visit_simple_assignment_target(&mut self, it: &SimpleAssignmentTarget<'a>) {
        self.writing(|v| walk::walk_simple_assignment_target(v, it));
    }

    fn visit_unary_expression(&mut self, it: &UnaryExpression<'a>) {
        if it.operator == UnaryOperator::Delete {
            self.writing(|v| walk::walk_unary_expression(v, it));
        } else {
            walk::walk_unary_expression(self, it);
        }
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
            // A `let` or `var` may be assigned again before the call.
            let constant = it.kind == VariableDeclarationKind::Const;
            match &declarator.id {
                BindingPattern::BindingIdentifier(id) => {
                    let name = id.name.as_str().to_string();
                    if constant {
                        self.modules.push((name.clone(), true));
                    }
                    self.aliases.push(name);
                }
                pattern if constant => self.path_functions(pattern),
                _ => {}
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
                        let name = s.local.name.as_str().to_string();
                        self.modules.push((name.clone(), false));
                        self.aliases.push(name);
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                        let name = s.local.name.as_str().to_string();
                        self.modules.push((name.clone(), false));
                        self.aliases.push(name);
                    }
                    ImportDeclarationSpecifier::ImportSpecifier(s) => {
                        if let Some(function) = PathFn::named(s.imported.name().as_str()) {
                            self.functions.push((
                                s.local.name.as_str().to_string(),
                                function,
                                false,
                            ));
                        }
                    }
                }
            }
        }
        walk::walk_import_declaration(self, it);
    }
}

/// The values of `const` bindings bound once, at the top level, read in source order.
struct Consts<'s> {
    paths: &'s mut StaticPaths,
    counts: &'s HashMap<String, usize>,
    top: &'s HashSet<String>,
    /// Bytes of values kept so far, up to `MAX_KEPT`.
    kept: usize,
}

impl<'a> Visit<'a> for Consts<'_> {
    fn visit_variable_declaration(&mut self, it: &VariableDeclaration<'a>) {
        if it.kind == VariableDeclarationKind::Const {
            for declarator in &it.declarations {
                if let (BindingPattern::BindingIdentifier(id), Some(init)) =
                    (&declarator.id, &declarator.init)
                    && self.counts.get(id.name.as_str()) == Some(&1)
                    && self.top.contains(id.name.as_str())
                    && let Some(value) = self.paths.eval(init, 0)
                    && self.kept + value.len() <= MAX_KEPT
                {
                    self.kept += value.len();
                    self.paths
                        .values
                        .insert(id.name.as_str().to_string(), value);
                }
            }
        }
        walk::walk_variable_declaration(self, it);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `path.posix.join` and `path.posix.normalize` as Node 24 computes them.
    #[test]
    fn join_and_normalize_give_what_node_gives() {
        let joins: [(&[&str], &str); 21] = [
            (&[], "."),
            (&[""], "."),
            (&["", ""], "."),
            (&["", "lib.js"], "lib.js"),
            (&["a", "b/"], "a/b/"),
            (&["a", "b", ".."], "a"),
            (&["a/", "/b"], "a/b"),
            (&["..", "a"], "../a"),
            (&["../..", "a/../.."], "../../.."),
            (&["/a", "..", ".."], "/"),
            (&["/"], "/"),
            (&["a", "./"], "a/"),
            (&["./a"], "a"),
            (&["a//b"], "a/b"),
            (&[".", "."], "."),
            (&["a", ".."], "."),
            (&["a", "..", "/"], "./"),
            (&["x.", ".."], "."),
            (&["...", ".."], "."),
            (&["/a/b/", "../"], "/a/"),
            (&["..", "..", "x/"], "../../x/"),
        ];
        for (args, node) in joins {
            let args = args.iter().map(|a| Value::Text(a.to_string())).collect();
            assert_eq!(
                apply(PathFn::Join, args),
                Some(Value::Text(node.to_string())),
                "{node}"
            );
        }
    }
}
