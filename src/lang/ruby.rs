//! Ruby: gems, requires, risks, the gem-to-crate table, and module functions (`def self.x`,
//! `module_function`, `extend self`) with YARD types mapped into the TS-like type dialect.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use tree_sitter::Node;

use super::syntax::{self, named_children, text};
use crate::risks::{Risk, regex_needs_fancy};
use crate::ts::deps::CrateMatch;
use crate::ts::discover::{FileKind, Package, SourceFile, Workspace};
use crate::ts::exports::{ExportedFn, Param};
use crate::ts::scan::{FileFacts, Import};

fn language() -> tree_sitter::Language {
    tree_sitter_ruby::LANGUAGE.into()
}

pub(crate) const SKIP_DIRS: &[&str] = &[
    "vendor",
    "node_modules",
    "tmp",
    "log",
    "coverage",
    "pkg",
    "target",
    ".bundle",
];

// ---- discovery -------------------------------------------------------------------------------

/// Whether a Ruby line opens a block that its own `end` closes.
fn opens_a_block(line: &str) -> bool {
    let keyword = line == "begin"
        || ["if ", "unless ", "while ", "until ", "case ", "begin "]
            .iter()
            .any(|kw| line.starts_with(kw));
    if keyword {
        return block_balance(line) > 0;
    }
    line.ends_with(" do") || line.contains(" do |")
}

/// How many more blocks a line opens than its `end`s close: `if`, `unless`, `while`, `until`,
/// `case` and `begin` where a statement starts, and `do` outside a loop's own condition.
fn block_balance(line: &str) -> i32 {
    let mut code = String::with_capacity(line.len());
    let mut quote: Option<char> = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some(_) if c == '\\' => {
                let _ = chars.next();
            }
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                code.push(' ');
            }
            None if c == '#' => break,
            None if c == ';' || c == '(' => code.push_str(" ; "),
            None => code.push(c),
        }
    }
    let mut balance = 0;
    let mut statement_start = true;
    let mut in_loop = false;
    for word in code.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '?' | '!' | ';'))) {
        if word.is_empty() {
            continue;
        }
        match word {
            "if" | "unless" | "case" | "begin" if statement_start => balance += 1,
            "while" | "until" if statement_start => {
                balance += 1;
                in_loop = true;
            }
            "do" if in_loop => in_loop = false,
            "do" => balance += 1,
            "end" => balance -= 1,
            _ => {}
        }
        if word == ";" {
            in_loop = false;
        }
        statement_start = matches!(word, ";" | "then" | "else" | "do" | "begin");
    }
    balance
}

/// The byte offset of the `end` that closes a `do` opened on this line, or `None` when the
/// line leaves its block open. A one-line `group :test do gem "rspec" end` groups only the
/// code before its `end`, not a trailing statement or the lines that follow.
fn inline_do_close(line: &str) -> Option<usize> {
    let mut quote = None;
    let mut chars = line.char_indices().peekable();
    let mut balance = 0i32;
    let mut seen_do = false;
    let mut statement_start = true;
    let mut in_loop = false;
    while let Some((start, c)) = chars.next() {
        if let Some(q) = quote {
            if c == '\\' {
                chars.next();
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                continue;
            }
            '#' => break,
            ';' | '(' => {
                statement_start = true;
                in_loop = false;
                continue;
            }
            c if c.is_alphanumeric() || matches!(c, '_' | '?' | '!') => {
                let mut end = start + c.len_utf8();
                while let Some(&(next, ch)) = chars.peek() {
                    if ch.is_alphanumeric() || matches!(ch, '_' | '?' | '!') {
                        end = next + ch.len_utf8();
                        chars.next();
                    } else {
                        break;
                    }
                }
                let word = &line[start..end];
                match word {
                    "if" | "unless" | "case" | "begin" if statement_start => balance += 1,
                    "while" | "until" if statement_start => {
                        balance += 1;
                        in_loop = true;
                    }
                    "do" if in_loop => in_loop = false,
                    "do" => {
                        balance += 1;
                        seen_do = true;
                    }
                    "end" => {
                        balance -= 1;
                        if seen_do && balance == 0 {
                            return Some(start);
                        }
                    }
                    _ => {}
                }
                statement_start = matches!(word, "then" | "else" | "do" | "begin");
                continue;
            }
            _ => {}
        }
    }
    None
}

fn runtime_group(line: &str) -> bool {
    static RUNTIME: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let pattern = RUNTIME.get_or_init(|| {
        regex::Regex::new(
            r#"^group[\s(]+(?:(?::\w+|['"]\w+['"])\s*,\s*)*(?::(?:production|default)|['"](?:production|default)['"])(?:$|[\s,){}])"#,
        )
        .unwrap()
    });
    pattern.is_match(line.trim_start())
}

/// Whether the trailing options on a `gem` line assign it to a Bundler group (`group:`,
/// `groups:`, `:group =>`, `:groups =>`) outside string literals and `#` comments. A gem the
/// production or default group holds is a runtime one, as in a `group :production do` block.
fn has_inline_group(rest: &str) -> bool {
    static INLINE_GROUP: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let pattern = INLINE_GROUP.get_or_init(|| {
        regex::Regex::new(r#"(?:^|[,\s(])(?:groups?:(?:[^:]|$)|:groups?\s*=>)"#)
            .expect("valid regex")
    });
    static RUNTIME: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let runtime = RUNTIME.get_or_init(|| {
        regex::Regex::new(
            r"(?:^|[,\s(])(?:groups?:|:groups?\s*=>)\s*(?::|\[[^\]]*:|%[iw]\[\s*(?:[^\s\]]+\s+)*)(?:production|default)(?:$|[\s,\]);])",
        )
        .expect("valid regex")
    });
    let mut code = String::with_capacity(rest.len());
    let mut chars = rest.char_indices();
    while let Some((start, ch)) = chars.next() {
        match ch {
            '\'' | '"' => {
                code.push(' ');
                while let Some((end, c)) = chars.next() {
                    if c == '\\' {
                        chars.next();
                    } else if c == ch {
                        let value = &rest[start + 1..end];
                        if matches!(value, "production" | "default") {
                            code.push(':');
                            code.push_str(value);
                        }
                        break;
                    }
                }
                code.push(' ');
            }
            '#' | ';' => break,
            _ => code.push(ch),
        }
    }
    pattern.is_match(&code) && !runtime.is_match(&code)
}

/// The structural braces of a Ruby line in source order: `(byte offset, brace)` pairs,
/// ignoring braces inside quoted strings or after a `#` comment, so a path like
/// `"vendor/{x}"` or a trailing `# }` opens and closes nothing. A `group` written with
/// braces ends at its matching `}`; reading the delimiters in source order lets a `}`
/// that precedes a later `{` on one line close its group before the new frame opens.
fn brace_events(line: &str) -> Vec<(usize, char)> {
    let mut events = Vec::new();
    let mut quote = None;
    let mut chars = line.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if let Some(q) = quote {
            if c == '\\' {
                chars.next();
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '#' => break,
            '\'' | '"' => quote = Some(c),
            '{' | '}' => events.push((i, c)),
            _ => {}
        }
    }
    events
}

/// The gem names called with `gem` in a fragment of a line (inside a one-line block):
/// only calls in executable tokens count, so the contents of comments and of unrelated
/// strings are skipped, while a real call's own string argument is read.
fn inline_gems(body: &str) -> Vec<(usize, String)> {
    let chars: Vec<(usize, char)> = body.char_indices().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let (pos, c) = chars[i];
        if c == '#' {
            break;
        }
        if c == '\'' || c == '"' {
            let q = c;
            i += 1;
            while i < chars.len() {
                let ch = chars[i].1;
                i += 1;
                if ch == '\\' {
                    i += 1;
                } else if ch == q {
                    break;
                }
            }
            continue;
        }
        if body[pos..].starts_with("gem")
            && (pos == 0 || !word(body[..pos].chars().next_back().unwrap_or_default()))
            && chars.get(i + 3).is_none_or(|(_, next)| !word(*next))
        {
            let mut j = i + 3;
            while j < chars.len() && chars[j].1.is_whitespace() {
                j += 1;
            }
            if j < chars.len() && chars[j].1 == '(' {
                j += 1;
                while j < chars.len() && chars[j].1.is_whitespace() {
                    j += 1;
                }
            }
            if j < chars.len() && (chars[j].1 == '\'' || chars[j].1 == '"') {
                let q = chars[j].1;
                j += 1;
                let mut name = String::new();
                while j < chars.len() {
                    let ch = chars[j].1;
                    j += 1;
                    if ch == '\\' && j < chars.len() {
                        name.push(chars[j].1);
                        j += 1;
                    } else if ch == q {
                        break;
                    } else {
                        name.push(ch);
                    }
                }
                if !name.is_empty() {
                    out.push((pos, name));
                }
                i = j;
                continue;
            }
            i += 3;
            continue;
        }
        i += 1;
    }
    out
}

/// The part of a Ruby line before its comment, with quoted strings kept whole, so an
/// opener is judged on the code alone (`group(:test) do # test tools` opens its block).
fn code_before_comment(line: &str) -> &str {
    let mut quote = None;
    let mut chars = line.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if let Some(q) = quote {
            if c == '\\' {
                chars.next();
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '#' => return &line[..i],
            '\'' | '"' => quote = Some(c),
            _ => {}
        }
    }
    line
}

/// Whether the `{` that follows `before` opens a `group` body: a `group` call
/// (`group :test`, `group(:test)`) since the last delimiter marks it. A `do` group's
/// braces are ordinary hash frames, and a `group` inside a quoted string or after a
/// `#` is not a call.
fn is_group_opener(before: &str, do_block: bool) -> bool {
    if do_block {
        return false;
    }
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut quote = None;
    let mut chars = before.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if let Some(q) = quote {
            if c == '\\' {
                chars.next();
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '#' => break,
            '\'' | '"' => quote = Some(c),
            'g' if before[i..].starts_with("group") => {
                let before_ok = i == 0 || !word(before[..i].chars().next_back().unwrap_or(' '));
                let after = before[i + 5..].chars().next();
                if before_ok && after.is_none_or(|n| !word(n)) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// The `gem` calls in one stretch of a line (between two structural braces), read with
/// the group context of that stretch. `inline_gems` skips comments and unrelated strings,
/// so a decoy `gem` in a quoted string does not count.
fn add_segment_gems(segment: &str, in_group: bool, deps: &mut Vec<String>, dev: &mut Vec<String>) {
    let mut calls = inline_gems(segment).into_iter().peekable();
    while let Some((start, name)) = calls.next() {
        let end = calls.peek().map_or(segment.len(), |(next, _)| *next);
        if in_group || has_inline_group(&segment[start..end]) {
            dev.push(name);
        } else {
            deps.push(name);
        }
    }
}

fn any_group(do_frames: &[bool], brace_frames: &[bool]) -> bool {
    do_frames.iter().any(|f| *f) || brace_frames.iter().any(|f| *f)
}

/// `spec.add_dependency "name"` and `gem "name"` lines. A gem inside a `group` block is a
/// development one. Blocks nest (`platform :mri do ... end`), so the group ends at its own
/// `end`, not at the first one: otherwise every gem after a nested block is read as a runtime
/// dependency. A group written with braces ends at its matching `}` instead.
fn gem_names(text: &str) -> (Vec<String>, Vec<String>) {
    let text = super::without_bom(text);
    // Join only a bare gem call before its first argument, preserving group scope.
    static GEM_START: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let joined = GEM_START
        .get_or_init(|| regex::Regex::new(r"(?m)^[ \t]*gem[ \t]*\(\s*\n\s*").unwrap())
        .replace_all(text, "gem(");
    let text = joined.as_ref();
    let (mut deps, mut dev) = (Vec::new(), Vec::new());
    // One frame per open block, `true` for a `group` frame: `do`/`end` frames and brace
    // frames are separate stacks, since each closer ends only its own kind. A stack, not a
    // single marker, so a nested `group` never replaces the enclosing one, and closing
    // the inner group leaves the outer one active.
    let mut do_frames: Vec<bool> = Vec::new();
    let mut brace_frames: Vec<bool> = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        let events = brace_events(t);
        let group_line = (t.starts_with("group ") || t.starts_with("group(")) && !runtime_group(t);
        let code = code_before_comment(t).trim_end();
        // The actual delimiter decides the frame: a group whose line carries a trailing
        // options hash and a `do` is a `do` group, and its balanced hash braces are
        // ordinary frames that open and close on the same line. A block that closes on the
        // same line leaves no frame open.
        let do_block = opens_a_block(code) && block_balance(code) > 0;
        if code == "end"
            || code.strip_prefix("end").is_some_and(|rest| {
                rest.chars()
                    .next()
                    .is_some_and(|c| !(c.is_alphanumeric() || matches!(c, '_' | '?' | '!')))
            })
        {
            do_frames.pop();
        }
        if do_block {
            do_frames.push(group_line);
        }
        let inline_end = if group_line && !do_block {
            inline_do_close(code)
        } else {
            None
        };
        // Walk the delimiters in source order: a `}` closes the active group before a
        // later `{` on the same line opens a new frame. The gems in each stretch of code
        // are read with the group context of that stretch, so a one-line group's body is
        // development-only while a statement after its `}` (`gem "rack"`) is a runtime
        // dependency, and a second group on the line keeps its own body in its frame.
        let mut cuts: Vec<(usize, Option<char>)> = events
            .iter()
            .map(|&(pos, brace)| (pos, Some(brace)))
            .collect();
        if let Some(end) = inline_end {
            cuts.push((end, None));
            cuts.sort_by_key(|(pos, _)| *pos);
        }
        let mut cursor = 0usize;
        for (pos, brace) in cuts {
            let segment = &t[cursor..pos];
            let in_group =
                any_group(&do_frames, &brace_frames) || inline_end.is_some_and(|end| cursor < end);
            add_segment_gems(segment, in_group, &mut deps, &mut dev);
            match brace {
                Some('{') => {
                    brace_frames.push(is_group_opener(segment, do_block) && !runtime_group(segment))
                }
                Some('}') => {
                    brace_frames.pop();
                }
                _ => {}
            }
            cursor = pos + usize::from(brace.is_some());
        }
        add_segment_gems(
            &t[cursor..],
            any_group(&do_frames, &brace_frames) || inline_end.is_some_and(|end| cursor < end),
            &mut deps,
            &mut dev,
        );
    }
    if let Some(tree) = syntax::parse(&language(), text) {
        syntax::walk(tree.root_node(), |node| {
            if node.kind() != "call" {
                return;
            }
            let Some(method) = node.child_by_field_name("method") else {
                return;
            };
            let dependencies = match syntax::text(method, text) {
                "add_dependency" | "add_runtime_dependency" => &mut deps,
                "add_development_dependency" => &mut dev,
                _ => return,
            };
            let Some(argument) = node
                .child_by_field_name("arguments")
                .and_then(|args| named_children(args).into_iter().find(|arg| !arg.is_extra()))
                .and_then(|arg| {
                    if arg.kind() == "string" {
                        return Some(arg);
                    }
                    if arg.kind() == "call"
                        && arg.child_by_field_name("block").is_none()
                        && arg
                            .child_by_field_name("method")
                            .is_some_and(|method| syntax::text(method, text) == "freeze")
                        && arg.child_by_field_name("arguments").is_none_or(|args| {
                            named_children(args).into_iter().all(|arg| arg.is_extra())
                        })
                    {
                        return arg
                            .child_by_field_name("receiver")
                            .filter(|receiver| receiver.kind() == "string");
                    }
                    None
                })
            else {
                return;
            };
            let name = syntax::text(argument, text).trim_matches(['\'', '"']);
            if !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            {
                dependencies.push(name.to_string());
            }
        });
    }
    (deps, dev)
}

fn is_bundler_gems_rb(path: &Path, text: &str) -> bool {
    if path.with_file_name("gems.locked").is_file() {
        return true;
    }
    let text = super::without_bom(text);
    let (deps, dev) = gem_names(text);
    if !deps.is_empty() || !dev.is_empty() {
        return true;
    }
    text.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed == "gemspec"
            || ["source", "gemspec", "git_source"].iter().any(|name| {
                trimmed.strip_prefix(name).is_some_and(|rest| {
                    let after = rest.trim_start();
                    (rest.starts_with('(') || rest.starts_with(char::is_whitespace))
                        && !after.starts_with('=')
                        && !after.starts_with("||=")
                        && !after.starts_with("&&=")
                        && !after.starts_with("+=")
                        && !after.starts_with("-=")
                        && !after.starts_with("*=")
                        && !after.starts_with("/=")
                        && !after.starts_with("%=")
                        && !after.starts_with("^=")
                        && !after.starts_with("&=")
                        && !after.starts_with("|=")
                        && !after.starts_with("<<=")
                        && !after.starts_with(">>=")
                        && !after.starts_with("**=")
                })
            })
    })
}

pub fn discover(root: &Path) -> Result<Workspace> {
    let mut packages: Vec<Package> = Vec::new();
    let mut files = Vec::new();
    use crate::walk::Entries;
    let walker = crate::walk::filtered(root, |e| {
        !(e.file_type().is_some_and(|t| t.is_dir())
            && SKIP_DIRS.contains(&e.file_name().to_string_lossy().as_ref()))
    })
    .hidden(true)
    .require_git(false)
    .entries();
    for entry in walker.flatten() {
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(root) else {
            continue;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let name = rel.rsplit('/').next().unwrap_or(&rel);
        let dir = rel
            .rsplit_once('/')
            .map_or(String::new(), |(d, _)| d.to_string());
        let manifest_text = if name.ends_with(".gemspec") || name == "Gemfile" {
            Some(std::fs::read_to_string(entry.path()).unwrap_or_default())
        } else if name == "gems.rb" {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            is_bundler_gems_rb(entry.path(), &text).then_some(text)
        } else {
            None
        };
        if let Some(text) = manifest_text {
            let (deps, dev) = gem_names(&text);
            let push_unique = |target: &mut Vec<String>, items: Vec<String>| {
                for dep in items {
                    if !target.contains(&dep) {
                        target.push(dep);
                    }
                }
            };
            if let Some(p) = packages.iter_mut().find(|p| p.dir == dir) {
                push_unique(&mut p.deps, deps);
                push_unique(&mut p.dev_deps, dev);
                if let Some(stem) = name.strip_suffix(".gemspec") {
                    p.name = stem.to_string();
                }
            } else {
                let (mut unique_deps, mut unique_dev) = (Vec::new(), Vec::new());
                push_unique(&mut unique_deps, deps);
                push_unique(&mut unique_dev, dev);
                packages.push(Package {
                    name: if let Some(stem) = name.strip_suffix(".gemspec") {
                        stem.to_string()
                    } else if dir.is_empty() {
                        root.file_name()
                            .map_or_else(|| "root".into(), |n| n.to_string_lossy().into_owned())
                    } else {
                        dir.clone()
                    },
                    src_root: if root.join(&dir).join("lib").is_dir() {
                        join(&dir, "lib")
                    } else {
                        dir.clone()
                    },
                    dir,
                    deps: unique_deps,
                    dev_deps: unique_dev,
                    namespaces: Vec::new(),
                });
            }
        } else if name.ends_with(".rb") {
            let is_test = name.ends_with("_test.rb")
                || name.ends_with("_spec.rb")
                || name.starts_with("test_")
                || rel
                    .split('/')
                    .any(|p| matches!(p, "test" | "spec" | "features"));
            files.push((
                rel,
                if is_test {
                    FileKind::Test
                } else {
                    FileKind::Source
                },
            ));
        }
    }
    if !packages.iter().any(|p| p.dir.is_empty()) {
        packages.push(Package {
            name: root
                .file_name()
                .map_or_else(|| "root".into(), |n| n.to_string_lossy().into_owned()),
            dir: String::new(),
            src_root: if root.join("lib").is_dir() {
                "lib".into()
            } else {
                String::new()
            },
            deps: Vec::new(),
            dev_deps: Vec::new(),
            namespaces: Vec::new(),
        });
    }
    packages.sort_by(|a, b| a.dir.cmp(&b.dir));
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let files = files
        .into_iter()
        .map(|(path, kind)| {
            let package = packages
                .iter()
                .enumerate()
                .filter(|(_, p)| p.dir.is_empty() || path.starts_with(&format!("{}/", p.dir)))
                .max_by_key(|(_, p)| p.dir.len())
                .map_or(0, |(i, _)| i);
            SourceFile {
                path,
                package,
                kind,
            }
        })
        .collect();
    Ok(Workspace { packages, files })
}

fn join(dir: &str, rest: &str) -> String {
    if dir.is_empty() {
        rest.to_string()
    } else {
        format!("{dir}/{rest}")
    }
}

// ---- risks and imports -----------------------------------------------------------------------

const CORE_CLASSES: &[&str] = &[
    "String",
    "Array",
    "Hash",
    "Integer",
    "Float",
    "Numeric",
    "Object",
    "Kernel",
    "Symbol",
    "NilClass",
    "Comparable",
    "Enumerable",
    "Module",
    "Class",
    "Time",
    "Range",
    "Proc",
];

const METAPROGRAMMING: &[&str] = &[
    "define_method",
    "method_missing",
    "respond_to_missing?",
    "instance_variable_set",
    "instance_variable_get",
    "class_eval",
    "module_eval",
    "instance_eval",
    "const_set",
    "remove_method",
    "alias_method",
    "prepend",
    "refine",
];

fn has_interpolation(node: Node) -> bool {
    named_children(node)
        .into_iter()
        .any(|c| c.kind() == "interpolation")
}

/// The text of a quoted string without interpolation or escapes.
fn plain_string<'a>(node: Node, source: &'a str) -> Option<&'a str> {
    let literal = text(node, source);
    let plain = node.kind() == "string"
        && literal.starts_with(['"', '\''])
        && !literal.contains('\\')
        && !has_interpolation(node);

    plain.then(|| literal.trim_matches(['"', '\'']))
}

/// The path of a `require` that starts at the file's own folder, as `./path`:
/// `File.expand_path("../util", __FILE__)`, `File.join(__dir__, "util")` and
/// `File.dirname(__FILE__) + "/util"`. Anything else is computed at runtime.
fn beside_file(node: Node, source: &str) -> Option<String> {
    let own_folder = |n: Node| matches!(text(n, source), "__dir__" | "File.dirname(__FILE__)");
    if node.kind() == "binary" {
        if text(node.child_by_field_name("operator")?, source) != "+" {
            return None;
        }

        let folder = node.child_by_field_name("left").filter(|n| own_folder(*n));
        let path = plain_string(node.child_by_field_name("right")?, source)?;
        return folder.and(path.strip_prefix('/')).map(|p| format!("./{p}"));
    }

    if text(node.child_by_field_name("receiver")?, source) != "File" {
        return None;
    }

    let args = named_children(node.child_by_field_name("arguments")?);
    match (text(node.child_by_field_name("method")?, source), &args[..]) {
        ("join", [folder, parts @ ..]) if own_folder(*folder) && !parts.is_empty() => {
            let parts: Option<Vec<&str>> = parts.iter().map(|p| plain_string(*p, source)).collect();
            Some(format!("./{}", parts?.join("/")))
        }
        ("expand_path", [path]) => beside_file(*path, source),
        ("expand_path", [path, folder]) if own_folder(*folder) => {
            // `/tmp/a` and `~/a` replace the folder.
            plain_string(*path, source)
                .filter(|p| !p.starts_with(['/', '~']))
                .map(|p| format!("./{p}"))
        }
        // `__FILE__` is the file, so the first `..` only leaves its name.
        ("expand_path", [path, file]) if text(*file, source) == "__FILE__" => {
            let path = plain_string(*path, source)?.strip_prefix("../")?;
            Some(format!("./{path}"))
        }
        _ => None,
    }
}

pub fn scan(source: &str) -> FileFacts {
    let mut facts = FileFacts {
        loc: syntax::loc(source, crate::lang::Lang::Ruby),
        ..FileFacts::default()
    };
    let Some(tree) = syntax::parse(&language(), source) else {
        return facts;
    };
    let root = tree.root_node();
    facts.parse_errors = usize::from(root.has_error());
    let add = |facts: &mut FileFacts, risk: Risk, node: Node| {
        facts
            .risks
            .entry(risk)
            .or_default()
            .push(syntax::line(node))
    };
    syntax::walk(root, |node| match node.kind() {
        "call" => {
            let method = node
                .child_by_field_name("method")
                .map_or("", |m| text(m, source));
            let has_receiver = node.child_by_field_name("receiver").is_some();
            match method {
                "require" | "require_relative" | "load" if !has_receiver => {
                    let arg = node
                        .child_by_field_name("arguments")
                        .and_then(|a| named_children(a).into_iter().next());
                    let beside = arg.and_then(|a| beside_file(a, source));
                    match arg {
                        _ if beside.is_some() => facts.imports.push(Import {
                            specifier: beside.unwrap_or_default(),
                            type_only: false,
                            dynamic: false,
                        }),
                        Some(a) if a.kind() == "string" && !has_interpolation(a) => {
                            let spec = text(a, source).trim_matches(|c| c == '"' || c == '\'');
                            facts.imports.push(Import {
                                specifier: if method == "require_relative" {
                                    format!("./{spec}")
                                } else {
                                    spec.to_string()
                                },
                                type_only: false,
                                dynamic: false,
                            });
                        }
                        _ => add(&mut facts, Risk::DynamicCode, node),
                    }
                }
                // `autoload :Parser, "mygem/parser"` requires the file when the constant is used.
                "autoload" => {
                    let path = node
                        .child_by_field_name("arguments")
                        .and_then(|a| named_children(a).into_iter().nth(1))
                        .filter(|p| p.kind() == "string" && !has_interpolation(*p));
                    if let Some(path) = path {
                        facts.imports.push(Import {
                            specifier: text(path, source).trim_matches(['"', '\'']).to_string(),
                            type_only: false,
                            dynamic: false,
                        });
                    }
                }
                "eval" | "instance_exec" | "class_exec" => add(&mut facts, Risk::DynamicCode, node),
                "send" | "public_send" | "__send__" | "method" | "const_get" | "respond_to?"
                | "is_a?" | "kind_of?" | "instance_of?" => add(&mut facts, Risk::Reflection, node),
                m if METAPROGRAMMING.contains(&m) => add(&mut facts, Risk::Monkeypatching, node),
                "each" | "map" | "each_with_index" | "times" | "each_char" | "select"
                | "reduce" | "inject" | "each_with_object" | "flat_map" => facts.loops += 1,
                "sort_by" | "sort" | "uniq" | "group_by" | "tally" => {
                    add(&mut facts, Risk::OrderedCollections, node)
                }
                "new"
                    if node.child_by_field_name("receiver").is_some_and(|r| {
                        matches!(text(r, source), "Thread" | "Mutex" | "Queue" | "Ractor")
                    }) =>
                {
                    add(&mut facts, Risk::Concurrency, node)
                }
                "new"
                    if node
                        .child_by_field_name("receiver")
                        .is_some_and(|r| text(r, source) == "Regexp") =>
                {
                    add(&mut facts, Risk::DynamicRegex, node)
                }
                "to_json" | "parse" | "generate" if text(node, source).contains("JSON") => {
                    add(&mut facts, Risk::Json, node)
                }
                "raise" | "fail" => add(&mut facts, Risk::Exceptions, node),
                _ => {}
            }
        }
        "class" | "module" => {
            if node.child_by_field_name("superclass").is_some() {
                add(&mut facts, Risk::ClassInheritance, node);
            }
            // Reopening a core class changes it for every caller.
            let name = node
                .child_by_field_name("name")
                .map_or("", |n| text(n, source));
            if CORE_CLASSES.contains(&name) && node.parent().is_some_and(|p| p.kind() == "program")
            {
                add(&mut facts, Risk::Monkeypatching, node);
            }
        }
        "singleton_class" => add(&mut facts, Risk::Monkeypatching, node),
        "regex" => {
            let pattern = text(node, source);
            let body = pattern
                .strip_prefix('/')
                .and_then(|p| p.rsplit_once('/'))
                .map_or(pattern, |(b, _)| b);
            // Onigmo's \h is hex, not horizontal space; other features need fancy-regex.
            if regex_needs_fancy(body, "") || body.contains("\\h") {
                add(&mut facts, Risk::RegexSyntax, node);
            }
        }
        "element_reference" => add(&mut facts, Risk::StringOffsets, node),
        "binary" | "operator_assignment" => {
            let op = node
                .child_by_field_name("operator")
                .map_or("", |o| text(o, source));
            match op {
                "/" | "%" | "/=" | "%=" => add(&mut facts, Risk::DivisionSemantics, node),
                "**" | "<<" | "**=" | "<<=" => add(&mut facts, Risk::IntegerSemantics, node),
                _ => {}
            }
        }
        "rescue" | "ensure" => add(&mut facts, Risk::Exceptions, node),
        "block" | "do_block" | "lambda" | "block_parameter" => {
            add(&mut facts, Risk::Callbacks, node)
        }
        "yield" => add(&mut facts, Risk::Generators, node),
        "nil" => add(&mut facts, Risk::NullReferences, node),
        "hash" => add(&mut facts, Risk::OrderedCollections, node),
        "while" | "until" | "for" => facts.loops += 1,
        "method" | "singleton_method" => add(&mut facts, Risk::DynamicTyping, node),
        _ => {}
    });
    facts
}

/// Whether the file holds a regex literal, wherever it sits: a `case` pattern (`when /…/`), a
/// `%r` with any delimiter, an argument or an operand. A literal is its own syntax, so this asks
/// the grammar instead of reading the text for the shapes a file might use; `risks::uses_regex`
/// adds the calls that take a pattern from somewhere else (`s.match?(pattern)`, `Regexp.new`).
pub fn uses_regex(source: &str) -> bool {
    let Some(tree) = syntax::parse(&language(), source) else {
        return false;
    };
    let mut found = false;
    syntax::walk(tree.root_node(), |node| {
        found = found || node.kind() == "regex";
    });
    found
}

/// Ruby's standard library and default gems: no crate needed to replace a `require` of them.
const STDLIB: &[&str] = &[
    "json",
    "set",
    "time",
    "date",
    "securerandom",
    "digest",
    "base64",
    "erb",
    "fileutils",
    "pathname",
    "tempfile",
    "stringio",
    "strscan",
    "uri",
    "net/http",
    "open3",
    "optparse",
    "logger",
    "yaml",
    "psych",
    "csv",
    "bigdecimal",
    "forwardable",
    "singleton",
    "observer",
    "English",
    "shellwords",
    "zlib",
    "socket",
    "timeout",
    "benchmark",
    "pp",
    "prettyprint",
    "ostruct",
    "open-uri",
    "tmpdir",
    "etc",
    "io/console",
    "monitor",
    "weakref",
    "objspace",
    "ripper",
    "coverage",
    "digest/sha2",
    "digest/md5",
    "openssl",
    "cgi",
    "rbconfig",
    "delegate",
    "did_you_mean",
    "error_highlight",
    "expect",
    "fcntl",
    "fiddle",
    "find",
    "io/console/size",
    "io/nonblock",
    "io/wait",
    "ipaddr",
    "net/https",
    "net/protocol",
    "pstore",
    "pty",
    "random/formatter",
    "readline",
    "reline",
    "resolv",
    "rubygems",
    "tsort",
    "un",
    "win32ole",
];

pub fn resolve(
    from: &str,
    spec: &str,
    index: &HashMap<&str, usize>,
    ws: &Workspace,
) -> super::Resolution {
    let with_ext = |p: &str| {
        if p.ends_with(".rb") {
            p.to_string()
        } else {
            format!("{p}.rb")
        }
    };
    if spec.starts_with("./") || spec.starts_with("../") {
        let dir = from.rsplit_once('/').map_or("", |(d, _)| d);
        let rel = spec.trim_start_matches("./");
        if let Some(path) = normalize(&join(dir, &with_ext(rel)))
            && let Some(i) = index.get(path.as_str())
        {
            return super::Resolution::File(*i);
        }
        return super::Resolution::Unresolved;
    }
    for p in &ws.packages {
        let candidate = join(&p.src_root, &with_ext(spec));
        if let Some(i) = index.get(candidate.as_str()) {
            return super::Resolution::File(*i);
        }
    }
    if STDLIB.contains(&spec) || STDLIB.contains(&spec.split('/').next().unwrap_or(spec)) {
        return super::Resolution::Stdlib;
    }
    super::Resolution::External(spec.split('/').next().unwrap_or(spec).to_string())
}

fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Rust counterparts of common gems.
pub fn lookup(gem: &str) -> Option<CrateMatch> {
    crate::crates::find("ruby", gem)
}

// ---- exports ---------------------------------------------------------------------------------

/// A YARD type list (`String, nil`, `Array<Integer>`, `Hash{String => Integer}`) in the dialect.
pub fn yard_to_ts(types: &str) -> String {
    let parts = split_top(types, ',');
    if parts.len() > 1 {
        let mut mapped = Vec::new();
        for p in &parts {
            let t = yard_to_ts(p);
            if !mapped.contains(&t) {
                mapped.push(t);
            }
        }
        return mapped.join(" | ");
    }
    let t = types.trim();
    if let Some(inner) = t.strip_prefix("Array<").and_then(|r| r.strip_suffix('>')) {
        let inner = yard_to_ts(inner);
        return if inner.contains(' ') {
            format!("({inner})[]")
        } else {
            format!("{inner}[]")
        };
    }
    if let Some((k, v)) = hash_types(t) {
        let key = yard_to_ts(&k);
        return if key == "string" {
            format!("Record<string, {}>", yard_to_ts(&v))
        } else {
            "unknown".into()
        };
    }
    match t {
        "String" => "string".into(),
        "Integer" | "Fixnum" | "Bignum" => "int".into(),
        "Float" | "Numeric" => "number".into(),
        "Boolean" | "TrueClass" | "FalseClass" | "true" | "false" | "Bool" => "boolean".into(),
        "nil" | "NilClass" | "void" => "undefined".into(),
        "Array" => "unknown[]".into(),
        "Hash" => "Record<string, unknown>".into(),
        "Symbol" => "string".into(),
        _ => "unknown".into(),
    }
}

/// The key and value types of `Hash{String => Integer}` or `Hash<String, Integer>`: YARD
/// documents both.
fn hash_types(t: &str) -> Option<(String, String)> {
    if let Some(inner) = t.strip_prefix("Hash{").and_then(|r| r.strip_suffix('}')) {
        let (k, v) = inner.split_once("=>")?;
        return Some((k.to_string(), v.to_string()));
    }

    let inner = t.strip_prefix("Hash<")?.strip_suffix('>')?;
    match split_top(inner, ',').as_slice() {
        [k, v] => Some((k.clone(), v.clone())),
        _ => None,
    }
}

fn split_top(text: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    let mut prev = '\0';
    for c in text.chars() {
        match c {
            '<' | '{' | '(' | '[' => depth += 1,
            '>' if prev == '=' => {}
            '>' | '}' | ')' | ']' => depth -= 1,
            _ if c == sep && depth == 0 => {
                out.push(current.trim().to_string());
                current.clear();
                prev = c;
                continue;
            }
            _ => {}
        }
        current.push(c);
        prev = c;
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

/// The comment lines right above line `row` (0-based), top to bottom.
fn doc_above(lines: &[&str], row: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = row;
    while i > 0 {
        i -= 1;
        let l = lines[i].trim();
        if let Some(c) = l.strip_prefix('#') {
            out.push(c.trim().to_string());
        } else {
            break;
        }
    }
    out.reverse();
    out
}

/// The first constant a default reads (`SEP`, `Core::SEP`, the `DEFAULTS` of `DEFAULTS[:sep]`),
/// written as in the source.
fn first_constant<'a>(node: Node, source: &'a str) -> Option<&'a str> {
    if matches!(node.kind(), "constant" | "scope_resolution") {
        return Some(text(node, source));
    }
    let mut cursor = node.walk();
    let children: Vec<Node> = node.named_children(&mut cursor).collect();
    children.into_iter().find_map(|c| first_constant(c, source))
}

/// The dialect type of a literal default (`"-"`, `0`, `1_000`, `0xff`, `1.5`, `true`, `[]`).
fn literal_type(value: &str) -> Option<&'static str> {
    let v = value.trim();
    if v.starts_with('"') || v.starts_with('\'') {
        Some("string")
    } else if v == "true" || v == "false" {
        Some("boolean")
    } else {
        super::numeric_literal_type(v)
    }
}

fn tag_rest<'a>(line: &'a str, tag: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(tag)?;
    rest.chars()
        .next()
        .is_some_and(char::is_whitespace)
        .then(|| rest.trim_start())
}

fn method_fn(
    path: &str,
    module: &str,
    node: Node,
    source: &str,
    lines: &[&str],
) -> Option<ExportedFn> {
    let name = text(node.child_by_field_name("name")?, source).to_string();
    let doc = doc_above(lines, node.start_position().row);
    let yard_param = |p: &str| {
        doc.iter().find_map(|l| {
            let rest = tag_rest(l, "@param")?;
            // YARD takes the name and the type in either order: `@param name [Type]` and
            // `@param [Type] name`.
            let (pname, types) = if let Some(after_open) = rest.strip_prefix('[') {
                let (types, after) = after_open.split_once(']')?;
                let pname = after.split_whitespace().next()?;
                (pname, types)
            } else {
                let split = rest.find(char::is_whitespace)?;
                let (pname, rest) = rest.split_at(split);
                let (types, _) = rest.trim_start().strip_prefix('[')?.split_once(']')?;
                (pname, types)
            };
            if pname.trim_start_matches(':').trim_end_matches(':') != p {
                return None;
            }
            Some(yard_to_ts(types))
        })
    };
    let returns = doc
        .iter()
        .find_map(|l| {
            let (types, _) = tag_rest(l, "@return")?.strip_prefix('[')?.split_once(']')?;
            Some(yard_to_ts(types))
        })
        .unwrap_or_else(|| "unknown".into());
    let mut blocker = None;
    if name.ends_with('=')
        || name.ends_with('!')
        || !name
            .chars()
            .next()
            .is_some_and(|c| c.is_lowercase() || c == '_')
    {
        blocker = Some(format!("`{name}` is not a plain method name"));
    }
    let mut params = Vec::new();
    let mut signature = String::new();
    if let Some(list) = node.child_by_field_name("parameters") {
        let list_text = syntax::text_without_comments(list, source);
        signature = list_text
            .as_str()
            .strip_prefix('(')
            .and_then(|t| t.strip_suffix(')'))
            .unwrap_or(list_text.as_str())
            .to_string();
        for p in named_children(list) {
            if p.kind() == "comment" {
                continue;
            }
            let pname = p.child_by_field_name("name").map_or_else(
                || text(p, source).to_string(),
                |n| text(n, source).to_string(),
            );
            let value_node = p.child_by_field_name("value");
            // The wrapper and the shadow define the method outside the original's module, so a
            // constant the default reads is not found there.
            if let Some(constant) = value_node.and_then(|v| first_constant(v, source)) {
                blocker.get_or_insert_with(|| {
                    format!("has a default that names a constant (`{constant}`)")
                });
            }
            let value = value_node.map(|v| text(v, source).to_string());
            let (keyword_only, optional) = match p.kind() {
                "identifier" => (false, false),
                "optional_parameter" => (false, true),
                "keyword_parameter" => (true, value.is_some()),
                "splat_parameter" => {
                    blocker.get_or_insert_with(|| "takes `*args`".into());
                    (false, true)
                }
                "hash_splat_parameter" => {
                    blocker.get_or_insert_with(|| "takes `**options`".into());
                    (false, true)
                }
                "block_parameter" => {
                    blocker.get_or_insert_with(|| "takes a block".into());
                    continue;
                }
                _ => {
                    blocker.get_or_insert_with(|| format!("parameter `{}`", text(p, source)));
                    continue;
                }
            };
            let mut ts_type = yard_param(&pname)
                .or_else(|| value.as_deref().and_then(literal_type).map(str::to_string))
                .unwrap_or_else(|| "unknown".into());
            if value.as_deref() == Some("nil") && !ts_type.contains("undefined") {
                ts_type = format!("{ts_type} | undefined");
            }
            params.push(Param {
                name: pname,
                ts_type,
                optional,
                default: value,
                keyword_only,
                ..Default::default()
            });
        }
    }
    infer_numbers(&mut params, node, source);
    // A method that yields takes a block, even without `&block`.
    if let Some(body) = node.child_by_field_name("body") {
        let mut yields = false;
        syntax::walk(body, |n| yields |= n.kind() == "yield");
        if yields {
            blocker.get_or_insert_with(|| "yields to a block".into());
        }
    }
    // The type table maps `Symbol` to `string`, so the original would only ever be called with
    // Strings, and a Symbol result would be compared as a String.
    if blocker.is_none()
        && doc
            .iter()
            .any(|l| (l.starts_with("@param") || l.starts_with("@return")) && l.contains("Symbol"))
    {
        blocker = Some("takes or returns a Symbol: the recording would use Strings".into());
    }
    if blocker.is_none() {
        let names: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
        blocker = super::effects::function_reason(super::Lang::Ruby, &names, text(node, source));
    }
    let (mutates, prints) =
        crate::ts::exports::observed_effects(super::Lang::Ruby, &params, text(node, source));
    Some(ExportedFn {
        mutates,
        prints,
        name,
        file: path.to_string(),
        line: syntax::line(node),
        params,
        returns,
        prototype: Some(format!(
            "{module}.{}({signature})",
            text(node.child_by_field_name("name")?, source)
        )),
        blocker,
        ..Default::default()
    })
}

/// Parameters without a YARD type that the body uses in arithmetic become `number`.
fn infer_numbers(params: &mut [Param], node: Node, source: &str) {
    let Some(body) = node.child_by_field_name("body") else {
        return;
    };
    let mut numeric: Vec<String> = Vec::new();
    syntax::walk(body, |n| {
        if n.kind() != "binary" {
            return;
        }
        let op = n
            .child_by_field_name("operator")
            .map_or("", |o| text(o, source));
        let (Some(l), Some(r)) = (
            n.child_by_field_name("left"),
            n.child_by_field_name("right"),
        ) else {
            return;
        };
        let literal = |x: Node| matches!(x.kind(), "integer" | "float");
        if matches!(op, "-" | "*" | "/" | "**")
            || (matches!(op, "+" | "<" | ">" | "<=" | ">=") && (literal(l) || literal(r)))
            || (op == "%" && literal(l))
        {
            for side in [l, r] {
                if side.kind() == "identifier" {
                    numeric.push(text(side, source).to_string());
                }
            }
        }
    });
    for p in params
        .iter_mut()
        .filter(|p| p.ts_type == "unknown" && numeric.contains(&p.name))
    {
        p.ts_type = "number".into();
    }
}

/// Keep one method table per receiver across reopenings. A direct singleton
/// shadows the module's instance method, even if that singleton is private.
#[derive(Default)]
struct Methods<'t> {
    direct: HashMap<String, Node<'t>>,
    instance: HashMap<String, Node<'t>>,
    private: HashSet<String>,
    extends_self: bool,
    // A visibility override on the singleton class survives changes to the
    // instance method. An undef entry also blocks lookup through extend self.
    singleton_private: HashMap<String, bool>,
}

impl<'t> Methods<'t> {
    fn define(&mut self, node: Node<'t>, source: &str, private: bool) {
        if let Some(name) = node.child_by_field_name("name") {
            let name = text(name, source);
            self.direct.insert(name.into(), node);
            self.singleton_private.insert(name.into(), private);
        }
    }

    fn visibility(&mut self, args: &[Node<'t>], source: &str, private: bool) {
        for name in visibility_names(args, source) {
            self.singleton_private.insert(name, private);
        }
    }

    /// Both class << M and class << self edit the same singleton table.
    fn singleton_class(&mut self, node: Node<'t>, source: &str) {
        let mut private = false;
        for item in node
            .child_by_field_name("body")
            .map(named_children)
            .unwrap_or_default()
        {
            match item.kind() {
                "identifier" => match text(item, source) {
                    "private" | "protected" => private = true,
                    "public" => private = false,
                    _ => {}
                },
                "method" => self.define(item, source, private),
                "call" if changes_default_visibility(item, source) => {
                    private = bare_method(item, source) != Some("public");
                }
                "call" => match bare_method(item, source) {
                    Some(remove @ ("remove_method" | "undef_method")) => {
                        for name in visibility_names(&visibility_arguments(item), source) {
                            self.direct.remove(&name);
                            if remove == "undef_method" {
                                self.singleton_private.insert(name, true);
                            } else {
                                self.singleton_private.remove(&name);
                            }
                        }
                    }
                    Some(change @ ("private" | "protected" | "public")) => {
                        let args = visibility_arguments(item);
                        for &arg in &args {
                            if arg.kind() == "method" {
                                self.define(arg, source, change != "public");
                            }
                        }
                        self.visibility(&args, source, change != "public");
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }
}

/// Module functions: `def self.name` in a module or class, and methods after `module_function`,
/// in a module that calls `extend self`, or inside `class << self`. The receiver goes into
/// `prototype` as `Module::Path.name(...)`.
pub fn exports(path: &str, source: &str) -> Vec<ExportedFn> {
    if !path.ends_with(".rb") {
        return Vec::new();
    }
    let Some(tree) = syntax::parse(&language(), source) else {
        return Vec::new();
    };
    let lines: Vec<&str> = source.lines().collect();
    let mut receivers = HashMap::<String, Methods>::new();
    let objects = object_constants(tree.root_node(), source);
    for child in named_children(tree.root_node()) {
        match child.kind() {
            "module" | "class" => namespace(child, source, "", &mut receivers),
            "singleton_method" | "singleton_class" => {
                let field = if child.kind() == "singleton_method" {
                    "object"
                } else {
                    "value"
                };
                if let Some(owner) = child
                    .child_by_field_name(field)
                    .and_then(|object| constant_receiver(object, source))
                    .filter(|constant| !objects.contains(constant))
                {
                    let methods = receivers.entry(owner).or_default();
                    if child.kind() == "singleton_method" {
                        methods.define(child, source, false);
                    } else {
                        methods.singleton_class(child, source);
                    }
                }
            }
            "call" => {
                if let Some(method @ ("private_class_method" | "public_class_method")) =
                    child.child_by_field_name("method").map(|n| text(n, source))
                    && let Some(owner) = child
                        .child_by_field_name("receiver")
                        .and_then(|receiver| constant_receiver(receiver, source))
                {
                    receivers.entry(owner).or_default().visibility(
                        &visibility_arguments(child),
                        source,
                        method == "private_class_method",
                    );
                }
            }
            _ => {}
        }
    }
    let mut public = Vec::new();
    for (owner, methods) in &receivers {
        for (name, &node) in &methods.direct {
            if !methods
                .singleton_private
                .get(name)
                .copied()
                .unwrap_or(false)
            {
                public.push((owner, node));
            }
        }
        if methods.extends_self {
            for (name, &node) in &methods.instance {
                if !methods.direct.contains_key(name)
                    && !methods
                        .singleton_private
                        .get(name)
                        .copied()
                        .unwrap_or_else(|| methods.private.contains(name))
                {
                    public.push((owner, node));
                }
            }
        }
    }
    public.sort_by_key(|(_, node)| node.start_byte());
    public
        .into_iter()
        .filter_map(|(owner, node)| method_fn(path, owner, node, source, &lines))
        .collect()
}

fn object_constants(root: Node<'_>, source: &str) -> HashSet<String> {
    named_children(root)
        .into_iter()
        .filter(|node| matches!(node.kind(), "assignment" | "operator_assignment"))
        .filter_map(|node| {
            let left = node.child_by_field_name("left")?;
            let right = node.child_by_field_name("right")?;
            (left.kind() == "constant" && !makes_namespace(right, source))
                .then(|| text(left, source).to_string())
        })
        .collect()
}

fn makes_namespace(value: Node<'_>, source: &str) -> bool {
    let field = |name| {
        value
            .child_by_field_name(name)
            .map_or("", |node| text(node, source))
    };
    match value.kind() {
        "constant" | "scope_resolution" => true,
        "call" => matches!(
            (field("receiver"), field("method")),
            ("Class" | "Module" | "Struct", "new") | ("Data", "define")
        ),
        _ => false,
    }
}

/// The name of a constant receiver, unwrapping parentheses: `Calculator` in `def Calculator.add`
/// or `def (Calculator).add`. A root-qualified `::Calculator` names the same constant. A local
/// variable or `self` receiver names no exported module.
fn constant_receiver(mut node: Node<'_>, source: &str) -> Option<String> {
    while node.kind() == "parenthesized_statements" {
        node = single_expression(node)?;
    }
    if node.kind() == "constant" {
        return Some(text(node, source).to_string());
    }
    let name = text(node, source);
    (node.kind() == "scope_resolution" && name.starts_with("::"))
        .then(|| name.trim_start_matches("::").to_string())
}

/// Walk namespace bodies in source order. A root-qualified name temporarily
/// ignores the enclosing namespace without changing it for later siblings.
fn namespace<'t>(
    node: Node<'t>,
    source: &str,
    parent: &str,
    receivers: &mut HashMap<String, Methods<'t>>,
) {
    let Some(name) = node.child_by_field_name("name") else {
        return;
    };
    let name = text(name, source);
    let receiver = if parent.is_empty() || name.starts_with("::") {
        name.trim_start_matches("::").to_owned()
    } else {
        format!("{parent}::{name}")
    };
    let is_module = node.kind() == "module";
    let mut module_function = false;
    let mut private = false;
    for item in node
        .child_by_field_name("body")
        .map(named_children)
        .unwrap_or_default()
    {
        if matches!(item.kind(), "module" | "class") {
            namespace(item, source, &receiver, receivers);
            continue;
        }
        let methods = receivers.entry(receiver.clone()).or_default();
        match item.kind() {
            "identifier" if text(item, source) == "module_function" && is_module => {
                module_function = true;
                private = false;
            }
            "identifier" if matches!(text(item, source), "private" | "protected" | "public") => {
                private = text(item, source) != "public";
                module_function = false;
            }
            "singleton_class" if item.child_by_field_name("value").is_some_and(is_self) => {
                methods.singleton_class(item, source);
            }
            "singleton_method" if item.child_by_field_name("object").is_some_and(is_self) => {
                methods.define(item, source, false);
            }
            "method" if is_module => {
                if let Some(name) = item.child_by_field_name("name") {
                    let name = text(name, source);
                    methods.instance.insert(name.into(), item);
                    set_visibility(
                        &mut methods.private,
                        vec![name.into()],
                        private || module_function,
                    );
                    if module_function {
                        methods.define(item, source, false);
                    }
                }
            }
            "call" if is_module && is_extend_self(item, source) => methods.extends_self = true,
            "call" if changes_default_visibility(item, source) => {
                private = bare_method(item, source) != Some("public");
                module_function = false;
            }
            "call" => match bare_method(item, source) {
                Some(change @ ("private_class_method" | "public_class_method")) => {
                    let hide = change == "private_class_method";
                    let args = visibility_arguments(item);
                    for &arg in &args {
                        if arg.kind() == "singleton_method"
                            && arg.child_by_field_name("object").is_some_and(is_self)
                        {
                            methods.define(arg, source, hide);
                        }
                    }
                    methods.visibility(&args, source, hide);
                }
                Some(change @ ("private" | "protected" | "public" | "module_function"))
                    if is_module =>
                {
                    let args = visibility_arguments(item);
                    for &arg in &args {
                        if arg.kind() == "method"
                            && let Some(name) = arg.child_by_field_name("name")
                        {
                            methods.instance.insert(text(name, source).into(), arg);
                            methods.private.remove(text(name, source));
                        }
                    }
                    let names = visibility_names(&args, source);
                    if change == "module_function" {
                        for name in &names {
                            if let Some(&method) = methods.instance.get(name)
                                && (methods.extends_self || !methods.private.contains(name))
                            {
                                methods.define(method, source, false);
                            }
                        }
                    }
                    set_visibility(&mut methods.private, names, change != "public");
                }
                _ => {}
            },
            _ => {}
        }
    }
}

fn changes_default_visibility(call: Node, source: &str) -> bool {
    matches!(
        bare_method(call, source),
        Some("private" | "protected" | "public")
    ) && call
        .child_by_field_name("arguments")
        .is_some_and(|args| named_children(args).iter().all(|n| n.is_extra()))
}

fn bare_method<'a>(call: Node<'_>, source: &'a str) -> Option<&'a str> {
    if call.child_by_field_name("receiver").is_some() {
        return None;
    }
    call.child_by_field_name("method").map(|m| text(m, source))
}

/// Visibility calls name only their arguments. Blocks and method bodies
/// can contain unrelated symbols, even names of other private methods.
fn visibility_arguments(call: Node<'_>) -> Vec<Node<'_>> {
    let mut pending = call
        .child_by_field_name("arguments")
        .map(named_children)
        .unwrap_or_default();
    let mut args = Vec::new();
    while let Some(arg) = pending.pop() {
        match arg.kind() {
            "array" | "symbol_array" | "string_array" => pending.extend(named_children(arg)),
            "splat_argument" | "parenthesized_statements" => pending.extend(single_expression(arg)),
            _ => args.push(arg),
        }
    }
    args.reverse();
    args
}

fn visibility_names(args: &[Node<'_>], source: &str) -> Vec<String> {
    let mut names = Vec::new();
    for &arg in args {
        match arg.kind() {
            "simple_symbol" => names.extend(symbols(text(arg, source))),
            "method" | "singleton_method" => {
                if let Some(name) = arg.child_by_field_name("name") {
                    names.push(text(name, source).to_owned());
                }
            }
            "string" | "delimited_symbol" | "bare_symbol" | "bare_string" => {
                if let Some(content) =
                    single_expression(arg).filter(|c| c.kind() == "string_content")
                {
                    names.push(text(content, source).to_owned());
                }
            }
            _ => {}
        }
    }
    names
}

fn set_visibility(hidden: &mut HashSet<String>, names: Vec<String>, private: bool) {
    if private {
        hidden.extend(names);
    } else {
        for name in names {
            hidden.remove(&name);
        }
    }
}

/// Ruby's operator method names, longest first so `:[]=` is not read as `[]`.
const OPERATORS: [&str; 28] = [
    "[]=", "===", "<=>", "[]", "==", "=~", "!=", "!~", "<=", ">=", "<<", ">>", "**", "+@", "-@",
    "+", "-", "*", "/", "%", "<", ">", "!", "~", "&", "|", "^", "`",
];

/// The symbol literals a call names (`private :a, :b`), with a method name's `?`, `!` or `=`
/// suffix kept (`:save!` is `save!`) and operator names whole (`:+`, `:[]=`). Skips `Foo::Bar`
/// and `key:`, and a hash rocket (`:a=>1`) ends at `a`.
fn symbols(call: &str) -> Vec<String> {
    let word = |c: char| c.is_alphanumeric() || c == '_' || !c.is_ascii();
    let chars: Vec<char> = call.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let colon = chars[i] == ':' && (i == 0 || !(chars[i - 1] == ':' || word(chars[i - 1])));
        if !colon {
            i += 1;
            continue;
        }
        if !chars
            .get(i + 1)
            .is_some_and(|&c| c.is_alphabetic() || c == '_' || !c.is_ascii())
        {
            let rest: String = chars[i + 1..].iter().take(3).collect();
            match OPERATORS.iter().find(|op| rest.starts_with(**op)) {
                Some(op) => {
                    out.push((*op).to_string());
                    i += 1 + op.chars().count();
                }
                None => i += 1,
            }
            continue;
        }
        let mut end = i + 1;
        while chars.get(end).is_some_and(|&c| word(c)) {
            end += 1;
        }
        let suffix = match chars.get(end) {
            Some('?' | '!') => true,
            Some('=') => !matches!(chars.get(end + 1), Some('>' | '=' | '~')),
            _ => false,
        };
        if suffix {
            end += 1;
        }
        out.push(chars[i + 1..end].iter().collect());
        i = end;
    }
    out
}

/// A grouping or argument list must contain just one expression. For
/// example, `(self; helper)` evaluates to the helper, not the module.
fn single_expression(node: Node<'_>) -> Option<Node<'_>> {
    let mut expressions = named_children(node)
        .into_iter()
        .filter(|n| !matches!(n.kind(), "comment" | "empty_statement"));
    let first = expressions.next()?;
    expressions.next().is_none().then_some(first)
}

fn is_self(mut node: Node<'_>) -> bool {
    while node.kind() == "parenthesized_statements" {
        let Some(inner) = single_expression(node) else {
            return false;
        };
        node = inner;
    }
    node.kind() == "self"
}

/// A bare `extend` call with `self` as its only argument.
fn is_extend_self(call: Node<'_>, source: &str) -> bool {
    call.child_by_field_name("receiver").is_none()
        && call.child_by_field_name("block").is_none()
        && call
            .child_by_field_name("method")
            .is_some_and(|m| text(m, source) == "extend")
        && call
            .child_by_field_name("arguments")
            .and_then(single_expression)
            .is_some_and(is_self)
}

/// The receiver and method name of an export: `("Textkit::Words", "slugify")`.
pub fn receiver(f: &ExportedFn) -> (String, String) {
    let proto = f.prototype.as_deref().unwrap_or(&f.name);
    let head = proto.split('(').next().unwrap_or(proto);
    match head.rsplit_once('.') {
        Some((recv, name)) => (recv.to_string(), name.to_string()),
        None => ("Object".into(), f.name.clone()),
    }
}

/// The parameter list as written: `text, sep = "-", max: nil`.
pub fn signature(f: &ExportedFn) -> String {
    let proto = f.prototype.as_deref().unwrap_or("");
    proto
        .split_once('(')
        .map(|(_, rest)| rest.strip_suffix(')').unwrap_or(rest).to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_library_is_not_a_gem() {
        let ws = Workspace {
            packages: Vec::new(),
            files: Vec::new(),
        };
        let resolved = |spec| resolve("a.rb", spec, &HashMap::new(), &ws);
        for spec in [
            "delegate",
            "find",
            "io/wait",
            "ipaddr",
            "net/https",
            "resolv",
            "tsort",
        ] {
            assert!(
                matches!(resolved(spec), crate::lang::Resolution::Stdlib),
                "{spec}"
            );
        }
        // Gems that share a first segment with a library stay gems, and so does `prime`, which
        // Ruby bundles as a gem that a Gemfile has to name.
        for spec in ["net/ssh", "io/event", "prime", "rack"] {
            assert!(
                matches!(resolved(spec), crate::lang::Resolution::External(_)),
                "{spec}"
            );
        }
    }

    #[test]
    fn production_gems_and_parenthesized_visibility() {
        let (deps, dev) = gem_names(
            "group :production do\ngem(\n 'rack'\n)\nend\ngroup :test do\ngem(\n 'rspec'\n)\nend",
        );
        assert_eq!(deps, ["rack"]);
        assert_eq!(dev, ["rspec"]);
        let f = exports(
            "m.rb",
            "module Demo\nextend self\nprivate()\ndef hidden(v); v; end\npublic()\ndef visible(v); v; end\nend",
        );
        assert_eq!(f.len(), 1);
        assert!(f[0].name.contains("visible"));
    }

    #[test]
    fn inline_groups_belong_to_their_own_gem_call() {
        let (deps, dev) = gem_names(
            r#"gem "rspec", group: :test; gem "pg", group: "production"
gem("db", groups: ['staging', 'default']); gem "mock", group: :production?
gem "server", groups: %w[test production]
gem "tool", groups: %w[test production-like]
gem "foo", require: "group: 'production'", group: :test
gem "bar", group: :test, require: "production"
"#,
        );
        assert_eq!(deps, ["pg", "db", "server"]);
        assert_eq!(dev, ["rspec", "mock", "tool", "foo", "bar"]);
    }

    #[test]
    fn an_inline_production_group_is_a_runtime_dependency() {
        let (deps, dev) = gem_names(
            r#"gem "pg", group: :production
gem "puma", "~> 6.0", groups: [:staging, :production]
gem "redis", :group => :default
gem "newrelic", group: %i[production staging]
gem "rspec", group: :test
gem "pry", groups: [:development, :test], require: :production
gem "mock", group: :production_like
"#,
        );
        assert_eq!(deps, ["pg", "puma", "redis", "newrelic"]);
        assert_eq!(dev, ["rspec", "pry", "mock"]);
    }

    #[test]
    fn gemspec_dependencies_only_come_from_calls() {
        let source = r#"
Gem::Specification.new do |spec|
  # spec.add_dependency "comment"
  spec.description = "docs can say add_dependency 'example'"
  spec.add_dependency(
    "rack"
  )
  spec.add_runtime_dependency("webrick".freeze); spec.add_development_dependency "rake".freeze()
  spec.add_dependency("computed".reverse)
  spec.add_dependency("with_block".freeze { "returned" })
end
"#;
        let (deps, dev) = gem_names(source);
        assert_eq!(deps, ["rack", "webrick"]);
        assert_eq!(dev, ["rake"]);
    }

    #[test]
    fn a_production_group_is_read_in_any_position() {
        let (deps, dev) = gem_names(
            r#"group :staging, :production do
  gem "redis"
end
group(:staging, "production") { gem "pg" }
group :staging, :production? do
  gem "debug"
end
group :staging, :default! do
  gem "mock"
end
group :development, :test do
  gem "rspec"
end
"#,
        );
        assert_eq!(deps, ["redis", "pg"]);
        assert_eq!(dev, ["debug", "mock", "rspec"]);
    }

    #[test]
    fn grouped_gems_in_parenthesized_group_go_to_dev_deps() {
        let gemfile = r#"source "https://rubygems.org"
gem "rake"
group(:test) do
  gem "rspec"
end
group(:development, :test) do
  gem "factory_bot"
end
group :test do
  gem "minitest"
end
gem "rack"
"#;
        let (deps, dev) = gem_names(gemfile);
        assert_eq!(deps, ["rake", "rack"]);
        assert_eq!(dev, ["rspec", "factory_bot", "minitest"]);
    }

    #[test]
    fn inline_group_options_go_to_dev_deps() {
        let gemfile = r#"source "https://rubygems.org"
gem "rack"
gem "rspec", group: :test
gem "debug", "~> 1.9", groups: [:development, :test]
gem "rubocop", :group => :development
gem "minitest", :groups => [:test]
gem("pry", :group=>:development)
gem "my_group"
gem "sinatra", require: "group: :test"
gem "puma" # group: :test
gem "faraday", my_group: :test
"#;
        let (deps, dev) = gem_names(gemfile);
        assert_eq!(deps, ["rack", "my_group", "sinatra", "puma", "faraday"]);
        assert_eq!(dev, ["rspec", "debug", "rubocop", "minitest", "pry"]);
    }

    #[test]
    fn one_line_group_do_blocks_keep_their_gems_in_dev() {
        let gemfile = r#"source "https://rubygems.org"
group :test do gem "rspec" end
group(:development) do |g| gem "rubocop" end
group :test do gem "minitest" end; gem "rack"
group :test do gem "ci_only" if ENV["CI"] end
gem "puma"
"#;
        let (deps, dev) = gem_names(gemfile);
        assert_eq!(deps, ["rack", "puma"]);
        assert_eq!(dev, ["rspec", "rubocop", "minitest", "ci_only"]);
    }

    #[test]
    fn grouped_gems_in_brace_group_go_to_dev_deps() {
        let gemfile = r#"source "https://rubygems.org"
group :test {
  gem "rspec"
}
gem "rake"
group(:test) {
  gem "minitest" # }
  gem "strung", path: "vendor/{strung}"
}
group(:test) { gem "inline" }
group(:test) { puts "gem \"decoy\""; gem "real" }
group(:test) { gem "noted" } # gem "fake"
group :test, { require: false } do
  gem "hashdo"
end
group(:test) do # test tools
  gem "commented"
end
group :test {
  group(:development) {
    gem "nested"
  }
  gem "outer"
}
gem "rack"
"#;
        let (deps, dev) = gem_names(gemfile);
        assert_eq!(deps, ["rake", "rack"]);
        assert_eq!(
            dev,
            [
                "rspec",
                "minitest",
                "strung",
                "inline",
                "real",
                "noted",
                "hashdo",
                "commented",
                "nested",
                "outer"
            ]
        );
    }

    #[test]
    fn inline_group_body_stops_at_its_brace_and_later_statements_are_runtime() {
        let gemfile = r#"source "https://rubygems.org"
group(:test) { gem "inline" } gem "rack"
group(:a) { gem "a" } group(:b) { gem "b" } gem "rack2"
group :test {
  gem "first"
} group :dev { gem "second" } gem "rack3"
"#;
        let (deps, dev) = gem_names(gemfile);
        assert_eq!(deps, ["rack", "rack2", "rack3"]);
        assert_eq!(dev, ["inline", "a", "b", "first", "second"]);
    }

    #[test]
    fn yard_takes_the_name_and_the_type_in_either_order() {
        let src = "module Pad\n  # @param text [String] the text\n  # @param width [Integer] the width\n  # @return [String]\n  def self.left(text, width) = text.rjust(width)\n\n  # @param [String] text the text\n  # @param [Integer] width the width\n  # @return [String]\n  def self.right(text, width) = text.ljust(width)\nend\n";
        let fns = exports("pad.rb", src);
        assert_eq!(fns.len(), 2, "{fns:?}");
        for f in &fns {
            let types: Vec<&str> = f.params.iter().map(|p| p.ts_type.as_str()).collect();
            assert_eq!(types, ["string", "int"], "{}: {:?}", f.name, f.params);
            assert_eq!(f.returns, "string", "{}", f.name);
        }
    }

    #[test]
    fn maps_yard_types() {
        assert_eq!(yard_to_ts("String, nil"), "string | undefined");
        assert_eq!(yard_to_ts("Array<Integer>"), "int[]");
        assert_eq!(yard_to_ts("Hash"), "Record<string, unknown>");
        assert_eq!(yard_to_ts("Hash{String => Integer}"), "Record<string, int>");
        assert_eq!(
            yard_to_ts("Hash{String => Integer}, nil"),
            "Record<string, int> | undefined"
        );
        assert_eq!(yard_to_ts("true, false"), "boolean");
        assert_eq!(yard_to_ts("TrueClass, FalseClass"), "boolean");
        assert_eq!(yard_to_ts("Boolean, nil"), "boolean | undefined");
        assert_eq!(yard_to_ts("true, false, nil"), "boolean | undefined");
    }

    #[test]
    fn maps_both_yard_hash_forms() {
        assert_eq!(yard_to_ts("Hash<String, Integer>"), "Record<string, int>");
        assert_eq!(
            yard_to_ts("Hash<Symbol, Array<Integer>>, nil"),
            "Record<string, int[]> | undefined"
        );
        assert_eq!(
            yard_to_ts("Hash<String, Hash<String, Float>>"),
            "Record<string, Record<string, number>>"
        );
        assert_eq!(yard_to_ts("Hash<Integer, String>"), "unknown");
        assert_eq!(yard_to_ts("Hash<String>"), "unknown");
        assert_eq!(yard_to_ts("Hash{Symbol => Integer}"), "Record<string, int>");
    }

    #[test]
    fn finds_module_functions() {
        let src = "module Textkit\n  # Slug.\n  # @param text [String]\n  # @return [String]\n  \
                   def self.slugify(text, sep = \"-\", max: nil)\n    text\n  end\n\n  \
                   def self.each_word(text)\n    yield text\n  end\n\n  \
                   module Nums\n    module_function\n\n    def clamp(v, lo = 0, hi = 10) = v\n\n    private\n\n    def helper = 1\n  end\n\n  \
                   class Stack\n    def push(x) = x\n  end\nend\n";
        let fns = exports("lib/textkit.rb", src);
        let names: Vec<(String, String)> = fns.iter().map(receiver).collect();
        assert_eq!(
            names,
            [
                ("Textkit".to_string(), "slugify".to_string()),
                ("Textkit".to_string(), "each_word".to_string()),
                ("Textkit::Nums".to_string(), "clamp".to_string()),
            ]
        );
        let slug = &fns[0];
        assert_eq!(slug.params[0].ts_type, "string");
        assert_eq!(slug.params[1].ts_type, "string");
        assert!(slug.params[2].keyword_only);
        assert_eq!(slug.params[2].ts_type, "unknown | undefined");
        assert_eq!(slug.returns, "string");
        assert_eq!(signature(slug), "text, sep = \"-\", max: nil");
        assert!(fns[1].blocker.is_some());
        assert_eq!(fns[2].params[1].ts_type, "int");
    }

    #[test]
    fn comments_inside_the_parameter_list_are_not_parameters() {
        let src = "module Calc\n  module_function\n\n  # @param v [Integer]\n  # @param lo [Integer]\n  # @param hi [Integer]\n  # @return [Integer]\n  \
                   def clamp(v, # value to clamp\n            lo, hi)\n    [[v, lo].max, hi].min\n  end\nend\n";
        let fns = exports("lib/calc.rb", src);
        assert_eq!(fns.len(), 1, "{fns:?}");
        assert!(fns[0].blocker.is_none(), "{:?}", fns[0].blocker);
        let params: Vec<(&str, &str)> = fns[0]
            .params
            .iter()
            .map(|p| (p.name.as_str(), p.ts_type.as_str()))
            .collect();
        assert_eq!(params, [("v", "int"), ("lo", "int"), ("hi", "int")]);
        // The signature is pasted into the wrapper: a `#` left in it would comment out the rest.
        let prototype = fns[0].prototype.as_deref().unwrap();
        assert!(!prototype.contains('#'), "{prototype}");
    }

    #[test]
    fn module_function_with_names_and_inferred_numbers() {
        let src = "module Shellwords\n  def shellsplit(line)\n    line\n  end\n  module_function :shellsplit\n\n  \
                   def helper(x) = x\n\n  def scale(x, factor)\n    x * factor\n  end\n  module_function :scale\nend\n";
        let fns = exports("lib/shellwords.rb", src);
        let names: Vec<&str> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["shellsplit", "scale"]);
        assert_eq!(fns[0].params[0].ts_type, "unknown");
        assert_eq!(fns[1].params[0].ts_type, "number");
    }

    #[test]
    fn module_function_symbol_that_extends_another_name_is_not_a_second_export() {
        // text gem's soundex.rb: `:soundex_str` used to match `soundex` as a substring.
        let src = "module Soundex\n  def soundex(s)\n    s\n  end\n  module_function :soundex\n\n  \
                   private\n\n  def soundex_str(s)\n    s\n  end\n  module_function :soundex_str\nend\n";
        let fns = exports("lib/soundex.rb", src);
        let names: Vec<&str> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["soundex"]);
    }

    #[test]
    fn module_function_with_an_inline_definition_exports_it() {
        let src = r#"
module Shapes
  module_function def area(width, height)
    width * height
  end

  module_function def perimeter(width, height) = width * 2 + height * 2
end
"#;
        let fns = exports("lib/shapes.rb", src);
        let names: Vec<&str> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["area", "perimeter"]);
    }

    #[test]
    fn module_function_with_a_second_inline_definition_exports_the_last_one() {
        let src = "module Sums\n  module_function def add(x) = x\n  module_function def add(x, y) = x + y\nend\n";
        let fns = exports("lib/sums.rb", src);
        assert_eq!(fns.len(), 1);
        assert_eq!(fns[0].params.len(), 2);
    }

    #[test]
    fn module_function_symbols_keep_their_bang_and_setter_suffixes() {
        // `:save!` names `save!`, not `save`: exporting `save` again would stop `bridge`.
        let src = "module Store\n  def save(x)\n    x\n  end\n  module_function :save\n\n  \
                   def save!(x)\n    x\n  end\n  module_function :save!\nend\n";
        let fns = exports("lib/store.rb", src);
        let names: Vec<&str> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["save", "save!"]);
        assert_eq!(
            symbols("module_function :a, :b?, :c!, :d=, :e"),
            ["a", "b?", "c!", "d=", "e"]
        );
        assert_eq!(symbols("private :x=>1, Foo::Bar, key: :y"), ["x", "y"]);
    }

    #[test]
    fn module_function_operator_symbols_stay_listed() {
        // `def +(x)` exported with `module_function :+` is listed (and kept in Ruby by
        // `method_fn`'s name check), not dropped because `:+` is not a word.
        let src = "module Ops\n  def +(x)\n    x\n  end\n  module_function :+\n\n  \
                   def [](i)\n    i\n  end\n  module_function :[]\nend\n";
        let fns = exports("lib/ops.rb", src);
        let names: Vec<&str> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["+", "[]"]);
        assert_eq!(
            symbols("module_function :+, :[]=, :<=>, :-@, :==, :!, :a"),
            ["+", "[]=", "<=>", "-@", "==", "!", "a"]
        );
    }

    #[test]
    fn extend_self_exports_the_public_methods() {
        let src = "module Slug\n  def size(text) = text.length\n\n  extend self\n\n  \
                   # @param text [String]\n  # @return [String]\n  \
                   def make(text) = text.downcase.gsub(/\\s+/, \"-\")\n\n  \
                   def tidy(text) = text\n  private_class_method :tidy\n\n  \
                   private\n\n  def helper(text) = text\nend\n";
        let fns = exports("lib/slug.rb", src);
        let names: Vec<(String, String)> = fns.iter().map(receiver).collect();
        assert_eq!(
            names,
            [
                ("Slug".to_string(), "size".to_string()),
                ("Slug".to_string(), "make".to_string()),
            ]
        );
        assert_eq!(fns[1].params[0].ts_type, "string");
        assert_eq!(fns[1].returns, "string");
    }

    #[test]
    fn private_class_method_symbol_that_extends_another_name_does_not_hide_it() {
        let src = "module Clamp\n  def self.clamp(v) = v\n  def self.clamp_all(v) = v\n  \
                   def self.continued(v) = v\n  def self.a\u{0301}(v) = v\n  \
                   private_class_method :clamp_all\n  \
                   private_class_method\\\n    :continued\n  \
                   private_class_method :a\u{0301}\nend\n";
        let names: Vec<String> = exports("lib/clamp.rb", src)
            .into_iter()
            .map(|f| f.name)
            .collect();
        assert_eq!(names, ["clamp"]);
    }

    #[test]
    fn extend_of_another_module_exports_nothing() {
        let src = "module Slug\n  extend Helpers\n\n  def make(text) = text\nend\n\n\
                   class Box\n  extend self\n\n  def make(text) = text\nend\n";
        assert!(exports("lib/slug.rb", src).is_empty());
    }

    #[test]
    fn a_default_in_parentheses_keeps_its_parentheses() {
        let src = "module Pad\n  def self.left(text, width = (4 * 2))\n    text.rjust(width)\n  end\n  \
                   def self.right text, width = (4 * 2)\n    text.ljust(width)\n  end\nend\n";
        let fns = exports("lib/pad.rb", src);
        assert_eq!(signature(&fns[0]), "text, width = (4 * 2)");
        assert_eq!(signature(&fns[1]), "text, width = (4 * 2)");
    }

    #[test]
    fn a_default_that_names_a_constant_stays_in_ruby() {
        let src = "module Dd\n  module Core\n    SEP = \"-\"\n    DEFAULTS = { sep: \"-\" }\n\
                   def self.slug(text, sep = SEP)\n      text.split(\" \").join(sep)\n    end\n\
                   def self.scoped(text, sep = Core::SEP)\n      text.split(\" \").join(sep)\n    end\n\
                   def self.table(text, sep = DEFAULTS[:sep])\n      text.split(\" \").join(sep)\n    end\n\
                   def self.keyword(text, sep: SEP)\n      text.split(\" \").join(sep)\n    end\n\
                   def self.plain(text, sep = \"-\")\n      text.split(\" \").join(sep)\n    end\n\
                   def self.many(text, n = 0, w = (4 * 2), xs = [], on = true, x = nil)\n      text * n\n    end\n\
                   end\nend\n";
        let fns = exports("lib/dd/core.rb", src);
        let blocker = |name: &str| {
            fns.iter()
                .find(|f| f.name == name)
                .unwrap_or_else(|| panic!("{name} not in {fns:?}"))
                .blocker
                .clone()
        };
        assert_eq!(
            blocker("slug").as_deref(),
            Some("has a default that names a constant (`SEP`)")
        );
        assert_eq!(
            blocker("scoped").as_deref(),
            Some("has a default that names a constant (`Core::SEP`)")
        );
        assert_eq!(
            blocker("table").as_deref(),
            Some("has a default that names a constant (`DEFAULTS`)")
        );
        assert_eq!(
            blocker("keyword").as_deref(),
            Some("has a default that names a constant (`SEP`)")
        );
        assert_eq!(blocker("plain"), None);
        assert_eq!(blocker("many"), None);
    }

    #[test]
    fn gemfile_blocks_that_open_and_close_on_one_line_or_with_begin_keep_the_group() {
        let one_line = "source \"https://rubygems.org\"\ngroup :test do\n  if ENV[\"CI\"] then gem \"ci_reporter\" end\n  gem \"rspec\"\nend\ngem \"rack\"\n";
        let (deps, dev) = gem_names(one_line);
        assert_eq!(deps, ["rack"]);
        assert_eq!(dev, ["ci_reporter", "rspec"]);
        let begin = "source \"https://rubygems.org\"\ngroup :development do\n  begin\n    gem \"pry\"\n  rescue LoadError\n  end\n  gem \"rubocop\"\nend\ngem \"rack\"\n";
        let (deps, dev) = gem_names(begin);
        assert_eq!(deps, ["rack"]);
        assert_eq!(dev, ["pry", "rubocop"]);
        let nested = "group :test do\n  if true then if false then gem \"optional\" end\n  end\n  gem \"rspec\"\nend\ngem \"rack\"\n";
        let (deps, dev) = gem_names(nested);
        assert_eq!(deps, ["rack"]);
        assert_eq!(dev, ["optional", "rspec"]);
        let same_line = "group :test do\n  begin gem \"pry\"; end\nend\ngem \"rack\"\n";
        let (deps, dev) = gem_names(same_line);
        assert_eq!(deps, ["rack"]);
        assert_eq!(dev, ["pry"]);
    }

    #[test]
    fn private_with_a_name_hides_it_and_public_ends_a_private_section() {
        let src = "module Slug\n  extend self\n\n  def make(text) = text\n\n  def helper(text) = text\n  private :helper\n\n  \
                   private\n\n  def hidden(text) = text\n\n  public\n\n  def shown(text) = text\nend\n";
        let fns = exports("lib/slug.rb", src);
        let names: Vec<&str> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["make", "shown"]);
        let src = "module Slug\n  extend self\n\n  def helper(text) = text\n  private :helper\n  public :helper\nend\n";
        let fns = exports("lib/slug.rb", src);
        assert_eq!(fns.len(), 1, "public :helper makes it public again");
        let src =
            "module Slug\n  module_function\n  private\n  public\n\n  def make(text) = text\nend\n";
        assert!(
            exports("lib/slug.rb", src).is_empty(),
            "an instance method after `public` is no module function"
        );
    }

    #[test]
    fn a_format_string_is_not_typed_as_a_number() {
        let src = "module Fmt\n  def self.show(fmt)\n    fmt % 3\n  end\n\n  def self.half(n)\n    10 % n\n  end\nend\n";
        let fns = exports("lib/fmt.rb", src);
        assert_eq!(fns[0].params[0].ts_type, "unknown");
        assert_eq!(fns[1].params[0].ts_type, "number");
    }

    #[test]
    fn a_literal_default_names_its_dialect_type() {
        assert_eq!(literal_type("\"-\""), Some("string"));
        assert_eq!(literal_type("'0'"), Some("string"));
        assert_eq!(literal_type("true"), Some("boolean"));
        assert_eq!(literal_type("false"), Some("boolean"));
        assert_eq!(literal_type("0"), Some("int"));
        assert_eq!(literal_type("-3"), Some("int"));
        assert_eq!(literal_type("1_000"), Some("int"));
        assert_eq!(literal_type("-1_000"), Some("int"));
        assert_eq!(literal_type("0xff"), Some("int"));
        assert_eq!(literal_type("0xFF_00"), Some("int"));
        assert_eq!(literal_type("-0b11"), Some("int"));
        assert_eq!(literal_type("0o17"), Some("int"));
        assert_eq!(literal_type("1.5"), Some("number"));
        assert_eq!(literal_type("1_000.5"), Some("number"));
        assert_eq!(literal_type("-1_000.5"), Some("number"));
        assert_eq!(literal_type("SEP"), None);
        assert_eq!(literal_type("_100"), None);
        assert_eq!(literal_type("100_"), None);
        assert_eq!(literal_type("0x_ff"), None);
        assert_eq!(literal_type("1__0"), None);
        assert_eq!(literal_type("inf"), None);
    }

    #[test]
    fn autoloaded_files_are_imports() {
        let facts = scan(
            "module Mygem\n  autoload :Parser, \"mygem/parser\"\n  autoload(:Fmt, 'mygem/fmt')\n  autoload :Bare\nend\nMygem.autoload :Late, \"mygem/late\"\nautoload :Built, \"#{dir}/built\"\n",
        );
        let specs: Vec<&str> = facts.imports.iter().map(|i| i.specifier.as_str()).collect();
        assert_eq!(specs, ["mygem/parser", "mygem/fmt", "mygem/late"]);
    }

    #[test]
    fn scans_division_and_integer_operator_assignments() {
        let facts = scan("x = a / b\nx /= 2\nx %= 3\ny = a ** b\ny **= 2\ny <<= 1\n");
        assert_eq!(
            facts.risks.get(&Risk::DivisionSemantics).map(Vec::as_slice),
            Some(&[1, 2, 3][..])
        );
        assert_eq!(
            facts.risks.get(&Risk::IntegerSemantics).map(Vec::as_slice),
            Some(&[4, 5, 6][..])
        );
    }

    #[test]
    fn a_require_from_the_files_own_folder_is_an_import() {
        let facts = scan(
            r#"
require File.expand_path("../mygem/util", __FILE__)
require File.expand_path("mygem/more", __dir__)
require File.expand_path("../other", File.dirname(__FILE__))
require File.join(File.dirname(__FILE__), "mygem", "extra")
require File.dirname(__FILE__) + "/mygem/old"
require File.expand_path(File.dirname(__FILE__) + "/mygem/older")
"#,
        );
        let specs: Vec<&str> = facts.imports.iter().map(|i| i.specifier.as_str()).collect();
        assert_eq!(
            specs,
            [
                "./mygem/util",
                "./mygem/more",
                "./../other",
                "./mygem/extra",
                "./mygem/old",
                "./mygem/older"
            ]
        );
        assert!(!facts.risks.contains_key(&Risk::DynamicCode));

        let computed = scan(
            r##"
require File.join(__dir__, name)
require File.join(root, "a")
require File.expand_path("#{name}", __dir__)
require File.expand_path("a", __FILE__)
require File.expand_path("/tmp/a", __dir__)
require File.join(__dir__, "u\x74il")
require(__dir__ || "/a")
require name
"##,
        );
        assert!(computed.imports.is_empty(), "{:?}", computed.imports);
        assert_eq!(
            computed.risks.get(&Risk::DynamicCode).map(Vec::len),
            Some(8)
        );
    }

    #[test]
    fn resolves_parent_relative_requires_without_treating_dots_as_gem() {
        let ws = Workspace {
            packages: vec![Package {
                name: "app".into(),
                dir: String::new(),
                src_root: "lib".into(),
                deps: Vec::new(),
                dev_deps: Vec::new(),
                namespaces: Vec::new(),
            }],
            files: Vec::new(),
        };
        let index = HashMap::from([("lib/helper.rb", 0usize), ("lib/sub/local.rb", 1usize)]);
        assert!(matches!(
            resolve("lib/sub/app.rb", "../helper", &index, &ws),
            crate::lang::Resolution::File(0)
        ));
        assert!(matches!(
            resolve("lib/sub/app.rb", "../../outside", &index, &ws),
            crate::lang::Resolution::Unresolved
        ));
        assert!(matches!(
            resolve("lib/sub/app.rb", "./local", &index, &ws),
            crate::lang::Resolution::File(1)
        ));
    }

    #[test]
    fn gemfile_with_utf8_bom_keeps_first_group_as_dev_deps() {
        let (deps, dev) = gem_names("\u{feff}group :test do\n  gem \"rspec\"\nend\ngem \"rack\"\n");
        assert_eq!(deps, ["rack"]);
        assert_eq!(dev, ["rspec"]);
    }

    #[test]
    fn grouped_self_is_the_same_receiver_but_other_objects_are_not() {
        let src = r#"
module Demo
  helper = Object.new
  class << self
    def bare(x) = x
  end
  class << (self)
    def grouped(x) = x
  end
  class << ( # a comment is not a second receiver
    ((self))
  )
    def nested(x) = x
  end
  class << (helper)
    def other(x) = x
  end
  class << (self; helper)
    def sequence(x) = x
  end
  def ((self)).direct(x) = x
  def ((helper)).excluded(x) = x
end
module Extra
  extend((self))
  def inherited(x) = x
end
module Other
  Object.new.extend((self))
  def unrelated(x) = x
end
"#;
        let fns = exports("lib/demo.rb", src);
        let names: Vec<_> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["bare", "grouped", "nested", "direct", "inherited"]);
    }

    #[test]
    fn singleton_class_and_module_function_visibility() {
        let src = r#"
module Demo
  class << helper_obj
    def leaked(x)
      x
    end
  end

  class << self
    def open_one(x)
      x
    end

    private

    def hidden_priv(x)
      x
    end

    public

    def reopened(x)
      x
    end

    protected

    def hidden_prot(x)
      x
    end

    def restored_by_public(x)
      x
    end
    public :restored_by_public

    public

    def hidden_by_sym(x)
      x
    end
    private :hidden_by_sym

    def redefined_public(x)
      x
    end
    private :redefined_public
    def redefined_public(x)
      x + 1
    end

    def still_public(x)
      x
    end
    def self.still_public(x)
      x
    end
    private_class_method :still_public
  end

  def not_exported(x)
    x
  end
  module_function_setup :not_exported
end
"#;
        let names: Vec<String> = exports("lib/demo.rb", src)
            .into_iter()
            .map(|f| f.name)
            .collect();
        assert_eq!(
            names,
            vec![
                "open_one",
                "reopened",
                "restored_by_public",
                "redefined_public",
                "still_public"
            ]
        );
    }

    #[test]
    fn visibility_ignores_symbols_in_bodies_and_blocks() {
        let src = r#"
module Demo
  def self.other(x) = x
  def self.secret(x) = x
  def self.shown(x) = x
  private_class_method :secret, :shown
  public_class_method(:shown) { :secret }
  private_class_method def self.outer(x)
    :other
  end
  class << self
    private def helper
      :other
    end
    private def restored(x)
      :other
    end
    public :restored
    def hidden(x) = x
    def promoted(x) = x
    private [:hidden, :promoted]
    public(:promoted) { :hidden }
  end
end
"#;
        let fns = exports("lib/demo.rb", src);
        let names: Vec<_> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["other", "shown", "restored", "promoted"]);
    }

    #[test]
    fn singleton_visibility_tracks_the_latest_definition_across_blocks() {
        let src = r#"
module Demo
  def self.outer(x) = x
  def self.restored(x) = x
  private_class_method :restored
  class << self
    private :outer
    public :restored
    protected
    def named(x) = x
    public :named
    def still_protected(x) = x
    private
    def promoted(x) = x
    public :promoted
    public
    def replaced(old) = old
    private :replaced
    def replaced(current) = current
    def demoted(x) = x
    private
    def demoted(other) = other
  end
  class << self
    def hidden(x) = x
  end
  private_class_method :hidden
end
"#;
        let fns = exports("lib/demo.rb", src);
        let names: Vec<_> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["restored", "named", "promoted", "replaced"]);
        assert_eq!(signature(&fns[3]), "current");
    }

    #[test]
    fn singleton_definition_shadows_an_extended_method_even_when_private() {
        let src = r#"
module Demo
  extend self
  def shown(inherited) = inherited
  def hidden(inherited) = inherited
  private :shown
  class << self
    def shown(direct) = direct
    private
    def hidden(direct) = direct
  end
  private_class_method :shown
  public_class_method :shown
end
"#;
        let fns = exports("lib/demo.rb", src);
        assert_eq!(fns.len(), 1);
        assert_eq!(fns[0].name, "shown");
        assert_eq!(signature(&fns[0]), "direct");
    }

    #[test]
    fn discover_reads_gems_rb_and_deduplicates_manifest_deps() {
        let root = crate::app::temp_dir("ruby-gems-rb").unwrap();
        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::create_dir_all(root.join("svc")).unwrap();
        std::fs::write(
            root.join("lib/gems.rb"),
            "source = :local\nmodule Gems; end\n",
        )
        .unwrap();
        std::fs::write(
            root.join("gems.rb"),
            "gem \"puma\"\ngem \"rack\"\ngroup :test do\n  gem \"rspec\"\nend\n",
        )
        .unwrap();
        std::fs::write(
            root.join("svc/gems.rb"),
            "source \"https://rubygems.org\"\ngem \"sinatra\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("demo.gemspec"),
            "Gem::Specification.new do |s|\n  s.add_dependency \"rack\"\n  s.add_dependency \"rack\"\n  s.add_development_dependency \"rspec\"\nend\n",
        )
        .unwrap();
        let ws = discover(&root).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(ws.packages.len(), 2);
        let root_pkg = ws.packages.iter().find(|p| p.dir.is_empty()).unwrap();
        assert_eq!(root_pkg.name, "demo");
        assert!(root_pkg.deps.contains(&"puma".to_string()));
        assert!(root_pkg.deps.contains(&"rack".to_string()));
        assert_eq!(root_pkg.deps.len(), 2);
        assert_eq!(root_pkg.dev_deps, vec!["rspec"]);
        let svc_pkg = ws.packages.iter().find(|p| p.dir == "svc").unwrap();
        assert_eq!(svc_pkg.deps, vec!["sinatra"]);
        assert!(ws.files.iter().any(|f| f.path == "lib/gems.rb"));
        assert!(!ws.files.iter().any(|f| f.path == "svc/gems.rb"));
    }

    #[test]
    fn discover_keeps_ordinary_root_gems_rb_as_source() {
        let root = crate::app::temp_dir("ruby-root-gems-source").unwrap();
        std::fs::write(root.join("Gemfile"), "gem \"rack\"\n").unwrap();
        std::fs::write(root.join("gems.rb"), "module Gems; end\n").unwrap();
        let ws = discover(&root).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(ws.packages.len(), 1);
        assert_eq!(ws.packages[0].deps, vec!["rack"]);
        assert!(ws.files.iter().any(|f| f.path == "gems.rb"));
    }

    #[test]
    fn discover_strips_only_one_gemspec_suffix() {
        let root = crate::app::temp_dir("ruby-double-gemspec").unwrap();
        std::fs::write(root.join("Gemfile"), "gem \"rack\"\n").unwrap();
        std::fs::write(
            root.join("foo.gemspec.gemspec"),
            "Gem::Specification.new {}\n",
        )
        .unwrap();
        let ws = discover(&root).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(ws.packages.len(), 1);
        assert_eq!(ws.packages[0].name, "foo.gemspec");
    }

    #[test]
    fn discover_recognizes_utf8_bom_gems_rb_manifest() {
        let root = crate::app::temp_dir("ruby-bom-gems-rb").unwrap();
        std::fs::create_dir_all(root.join("svc")).unwrap();
        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::write(
            root.join("svc/gems.rb"),
            "\u{feff}source \"https://rubygems.org\"\n",
        )
        .unwrap();
        std::fs::write(root.join("lib/gems.rb"), "\u{feff}source ||= :local\n").unwrap();
        let ws = discover(&root).unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert!(ws.packages.iter().any(|p| p.dir == "svc"));
        assert!(!ws.packages.iter().any(|p| p.dir == "lib"));
        assert!(!ws.files.iter().any(|f| f.path == "svc/gems.rb"));
        assert!(ws.files.iter().any(|f| f.path == "lib/gems.rb"));
    }

    #[test]
    fn gem_names_closes_group_block_on_end_with_comment_or_semicolon() {
        let gemfile = r#"
group :test do
  gem "rspec"
  endpoint = 1
  gem "factory_bot"
end# close test group
gem "rack"
group :development do
  gem "minitest"
end; gem "puma"
"#;
        let (deps, dev) = gem_names(gemfile);
        assert_eq!(deps, vec!["rack", "puma"]);
        assert_eq!(dev, vec!["rspec", "factory_bot", "minitest"]);
    }

    #[test]
    fn a_top_level_singleton_definition_on_a_constant_is_an_export() {
        let root = crate::app::temp_dir("ruby-constant-receiver").unwrap();
        std::fs::create_dir_all(root.join("lib")).unwrap();
        let source = "class Calculator\n  def self.double(x)\n    x * 2\n  end\nend\n\ndef Calculator.triple(x)\n  x * 3\nend\n";
        std::fs::write(root.join("lib/calculator.rb"), source).unwrap();

        let fns = exports("lib/calculator.rb", source);
        let names: Vec<&str> = fns.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["double", "triple"], "{fns:?}");
        assert_eq!(fns[1].prototype.as_deref(), Some("Calculator.triple(x)"));

        let report = crate::analyze::analyze_lang(&root, crate::lang::Lang::Ruby).unwrap();
        let unit = report
            .units
            .iter()
            .find(|unit| unit.files.iter().any(|file| file == "lib/calculator.rb"))
            .unwrap();
        assert_eq!((unit.exports, unit.bridgeable), (2, 2), "{unit:?}");

        let out = root.join("out");
        let outcome = crate::bridge::bridge(&crate::bridge::Options {
            root: &root,
            unit: "lib/calculator.rb",
            kind: None,
            out: Some(out.clone()),
            name: Some("calculator-rs".into()),
            force: false,
            lang: None,
            keep: vec![],
            batch: vec![],
            allocator: crate::bridge::Allocator::default(),
            as_json: vec![],
        })
        .unwrap();
        assert_eq!(outcome.exports, ["double", "triple"]);
        let wrapper = std::fs::read_dir(out.join("ruby"))
            .unwrap()
            .filter_map(|entry| std::fs::read_to_string(entry.ok()?.path()).ok())
            .find(|text| text.contains("class << Calculator"))
            .expect("generated Ruby wrapper");
        assert!(wrapper.contains("def triple"), "{wrapper}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn singleton_methods_of_a_plain_object_are_not_exports() {
        let src = r#"
MISSING = Object.new
def MISSING.inspect
  "MISSING"
end
MISSING.freeze

ROUTES = {}
def ROUTES.add(path, handler)
  self[path] = handler
end

LOG = Struct.new(:lines).new([])
class << LOG
  def push(line) = lines << line
end

Point = Struct.new(:x, :y)
def Point.parse(text) = text

Shape = Class.new(Base) do
  def area = 1
end
def Shape.unit(n) = n

Alias = Point
def Alias.zero(n) = n

module Lookup
  def self.find(h, key) = h[key]
end
"#;
        let names: Vec<String> = exports("lib/lookup.rb", src)
            .into_iter()
            .map(|f| f.name)
            .collect();
        assert_eq!(names, ["parse", "unit", "zero", "find"]);
    }

    #[test]
    fn a_top_level_singleton_definition_replaces_the_class_definition() {
        let src = "class Calculator\n  def self.scale(x)\n    x * 2\n  end\nend\n\ndef Calculator.scale(x, factor)\n  x * factor\nend\n";
        let fns = exports("lib/calculator.rb", src);
        assert_eq!(fns.len(), 1, "{fns:?}");
        assert_eq!(fns[0].name, "scale");
        assert_eq!(signature(&fns[0]), "x, factor");
        assert_eq!(fns[0].line, 7);
    }

    #[test]
    fn the_last_top_level_singleton_definition_is_exported_once() {
        let src = "def Calculator.scale(x) = x * 2\ndef Calculator.scale(x, y) = x * y\n";
        let fns = exports("lib/calculator.rb", src);
        assert_eq!(fns.len(), 1, "{fns:?}");
        assert_eq!(signature(&fns[0]), "x, y");
    }

    #[test]
    fn private_class_method_in_a_reopening_hides_an_earlier_top_level_definition() {
        let src = "def Calculator.triple(x) = x * 3\n\nclass Calculator\n  private_class_method :triple\nend\n";
        let fns = exports("lib/calculator.rb", src);
        assert!(fns.is_empty(), "{fns:?}");
    }

    #[test]
    fn singleton_methods_with_the_same_name_on_different_receivers_are_kept() {
        let src =
            "class First\n  def self.run(x) = x\nend\n\nclass Second\n  def self.run(x) = x\nend\n";
        let fns = exports("lib/calculator.rb", src);
        let keys: Vec<(String, String)> = fns.iter().map(receiver).collect();
        assert_eq!(
            keys,
            vec![
                ("First".to_string(), "run".to_string()),
                ("Second".to_string(), "run".to_string()),
            ]
        );
    }

    #[test]
    fn top_level_singleton_definitions_on_different_receivers_are_both_kept() {
        let src = "def A.f(x) = x\n\ndef B.f(x) = x\n";
        let fns = exports("lib/calculator.rb", src);
        let keys: Vec<(String, String)> = fns.iter().map(receiver).collect();
        assert_eq!(
            keys,
            vec![
                ("A".to_string(), "f".to_string()),
                ("B".to_string(), "f".to_string()),
            ]
        );
    }

    #[test]
    fn a_top_level_singleton_class_hides_a_named_singleton_method() {
        let src = "class Calculator; end\ndef Calculator.triple(x) = x * 3\n\
                   class << Calculator\n  private :triple\nend\n";
        assert!(exports("lib/calculator.rb", src).is_empty());

        let src = "class Calculator; end\ndef Calculator.triple(x) = x * 3\n\
                   class << Calculator\n  private :triple\n  public :triple\nend\n";
        let fns = exports("lib/calculator.rb", src);
        assert_eq!(fns.len(), 1, "{fns:?}");
        assert_eq!(fns[0].name, "triple");
    }

    #[test]
    fn extend_self_does_not_replace_a_top_level_singleton_definition() {
        let src = "module M\nend\n\ndef M.f(a) = a\n\n\
                   module M\n  extend self\n  def f(a, b) = a + b\nend\n";
        let fns = exports("lib/m.rb", src);
        assert_eq!(fns.len(), 1, "{fns:?}");
        assert_eq!(signature(&fns[0]), "a");
        assert_eq!(fns[0].line, 4);
    }

    #[test]
    fn a_top_level_singleton_definition_beats_a_same_line_extended_method() {
        let src = "module M; end\n\
                   def M.f(a); a; end; module M; extend self; def f(a, b); a + b; end; end\n";
        let fns = exports("lib/m.rb", src);
        assert_eq!(fns.len(), 1, "{fns:?}");
        assert_eq!(signature(&fns[0]), "a");
        assert_eq!(fns[0].line, 2);
    }

    #[test]
    fn a_top_level_singleton_class_definition_replaces_a_previous_definition() {
        let src = "class Calculator; end\n\
                   def Calculator.triple(x); x * 3; end\n\
                   class << Calculator\n  def triple(x, y); x * y; end\nend\n";
        let fns = exports("lib/calculator.rb", src);
        assert_eq!(fns.len(), 1, "{fns:?}");
        assert_eq!(signature(&fns[0]), "x, y");
        assert_eq!(fns[0].line, 4);
    }

    #[test]
    fn yard_tags_handle_aligned_spaces_and_tabs() {
        let src = "\
module Demo
  # @param  text   [String]
  # @param\tcount\t[Integer]
  # @param\t[Boolean]\tflag
  # @return\t[String]
  def self.format(text, count, flag)
    text
  end

  # @parameter text [String]
  # @returns [Integer]
  def self.ignored(text)
    text
  end
end
";
        let fns = exports("demo.rb", src);
        let fmt = fns.iter().find(|f| f.name == "format").unwrap();
        assert_eq!(fmt.params[0].ts_type, "string");
        assert_eq!(fmt.params[1].ts_type, "int");
        assert_eq!(fmt.params[2].ts_type, "boolean");
        assert_eq!(fmt.returns, "string");

        let ign = fns.iter().find(|f| f.name == "ignored").unwrap();
        assert_eq!(ign.params[0].ts_type, "unknown");
        assert_eq!(ign.returns, "unknown");
    }

    #[test]
    fn yard_tags_require_closing_bracket() {
        let src = "\
module Demo
  # @param count [String
  # @param count [Integer]
  # @return\t[String
  # @return [Integer]
  def self.recover(count)
    count
  end

  # @param text [String
  # @return [Boolean
  def self.unclosed(text)
    text
  end
end
";
        let fns = exports("demo.rb", src);
        let rec = fns.iter().find(|f| f.name == "recover").unwrap();
        assert_eq!(rec.params[0].ts_type, "int");
        assert_eq!(rec.returns, "int");

        let unc = fns.iter().find(|f| f.name == "unclosed").unwrap();
        assert_eq!(unc.params[0].ts_type, "unknown");
        assert_eq!(unc.returns, "unknown");
    }

    #[test]
    fn a_top_level_private_class_method_call_hides_the_singleton_method() {
        let src = "class Calculator\n  def self.triple(x) = x * 3\nend\n\n\
                   Calculator.private_class_method :triple\n";
        assert!(exports("lib/calculator.rb", src).is_empty());

        let src = "class Calculator\n  def self.triple(x) = x * 3\n  def self.quad(x) = x * 4\nend\n\n\
                   Calculator.private_class_method [:triple, :quad]\n";
        assert!(exports("lib/calculator.rb", src).is_empty());

        let src = "class Calculator\n  def self.triple(x) = x * 3\nend\n\n\
                   Calculator.private_class_method :triple\nCalculator.public_class_method :triple\n";
        assert_eq!(exports("lib/calculator.rb", src).len(), 1);
    }

    #[test]
    fn a_top_level_singleton_class_removal_discards_an_earlier_definition() {
        let src = "class Calculator; end\ndef Calculator.triple(x) = x * 3\n\
                   class << Calculator\n  undef_method :triple\nend\n";
        assert!(exports("lib/calculator.rb", src).is_empty());

        let src = "class Calculator; end\ndef Calculator.triple(x) = x * 3\n\
                   class << Calculator\n  remove_method :triple\nend\n";
        assert!(exports("lib/calculator.rb", src).is_empty());
    }

    #[test]
    fn a_root_qualified_singleton_class_hides_the_discovered_method() {
        let src = "class Calculator; end\ndef Calculator.triple(x) = x * 3\n\
                   class << ::Calculator\n  private :triple\nend\n";
        assert!(exports("lib/calculator.rb", src).is_empty());
    }

    #[test]
    fn a_removal_after_a_definition_in_the_singleton_class_removes_it() {
        let src = "class Calculator; end\n\
                   class << Calculator\n  def triple(x) = x * 3\n  remove_method :triple\nend\n";
        assert!(exports("lib/calculator.rb", src).is_empty());

        let src = "class Calculator\n  class << self\n    def triple(x) = x * 3\n    undef_method :triple\n  end\nend\n";
        assert!(exports("lib/calculator.rb", src).is_empty());
    }

    #[test]
    fn a_reopening_hides_an_extend_self_method_made_private() {
        let src = "module M\n  extend self\n  def helper(x) = x\nend\n\n\
                   module M\n  private :helper\nend\n";
        assert!(exports("lib/m.rb", src).is_empty());

        let src = "module M\n  extend self\n  def helper(x) = x\nend\n\n\
                   module M\n  private :helper\n  public :helper\nend\n";
        assert_eq!(exports("lib/m.rb", src).len(), 1);
    }

    #[test]
    fn an_instance_private_call_does_not_hide_a_direct_singleton_method() {
        let src = "module M\n  extend self\n  def self.helper(x) = x\n  def helper(x) = x\nend\n\n\
                   module M\n  private :helper\nend\n";
        let fns = exports("lib/m.rb", src);
        assert_eq!(fns.len(), 1, "{fns:?}");
        assert_eq!(fns[0].name, "helper");
    }

    #[test]
    fn redefining_an_extended_method_after_making_it_private_exports_the_new_public_one() {
        let src = "module M\n  extend self\n  def helper(x) = x\n  private :helper\n  def helper(x, y) = x + y\nend\n";
        let fns = exports("lib/m.rb", src);
        assert_eq!(fns.len(), 1, "{fns:?}");
        assert_eq!(signature(&fns[0]), "x, y");
    }
    #[test]
    fn a_root_qualified_reopening_preserves_the_enclosing_namespace() {
        let src = "class Box; end\ndef Box.x(a) = a\nmodule Outer\nclass ::Box; private_class_method :x; end\nclass Child; def self.y(a) = a; end\nend";
        let functions = exports("lib/box.rb", src);
        assert_eq!(functions.len(), 1);
        assert_eq!(receiver(&functions[0]), ("Outer::Child".into(), "y".into()));
    }

    #[test]
    fn reopened_extended_methods_keep_the_latest_signature_and_visibility() {
        let src =
            "module M; extend self; def f(x) = x; end\nmodule M; private; def f(x, y) = y; end";
        assert!(exports("lib/m.rb", src).is_empty());
        for expose in [
            "M.public_class_method :f",
            "module M; public :f; end",
            "module M; module_function :f; end",
        ] {
            let methods = exports("lib/m.rb", &format!("{src}\n{expose}"));
            assert_eq!(methods.len(), 1, "{expose}");
            assert_eq!(signature(&methods[0]), "x, y");
        }
    }

    #[test]
    fn module_function_copies_the_extended_method_at_the_time_of_the_call() {
        let src = "module M; extend self; def f(x) = x; module_function :f; end\nmodule M; def f(x,y) = y; private :f; end";
        let methods = exports("lib/m.rb", src);
        assert_eq!(methods.len(), 1);
        assert_eq!(signature(&methods[0]), "x");
    }

    #[test]
    fn removing_the_singleton_exposes_the_inherited_method_but_undef_blocks_it() {
        let src = "module M; extend self; def f(x) = x; def self.f(x,y) = y; end";
        for scope in [
            "class << M; ACTION :f; end",
            "module M; class << self; ACTION :f; end; end",
        ] {
            let check = |action| {
                exports(
                    "lib/m.rb",
                    &format!("{src}\n{}", scope.replace("ACTION", action)),
                )
            };
            let inherited = check("remove_method");
            assert_eq!(inherited.len(), 1);
            assert_eq!(signature(&inherited[0]), "x");
            assert!(check("undef_method").is_empty());
        }
    }

    #[test]
    fn interpolation_checks_use_ast_nodes_for_require_and_autoload() {
        for src in ["require 'foo#{bar}'", "autoload :Foo, 'foo#{bar}'"] {
            let facts = scan(src);
            assert_eq!(facts.imports.len(), 1, "{src}");
            assert_eq!(facts.imports[0].specifier, "foo#{bar}", "{src}");
            assert!(!facts.risks.contains_key(&Risk::DynamicCode), "{src}");
        }

        for src in [
            r##"require "#@lib""##,
            r##"require "#$lib""##,
            r##"require "#@@lib""##,
            r##"require File.expand_path("#@name", __dir__)"##,
        ] {
            let facts = scan(src);
            assert!(facts.imports.is_empty(), "{src}");
            assert_eq!(
                facts.risks.get(&Risk::DynamicCode).map(Vec::as_slice),
                Some(&[1][..]),
                "{src}"
            );
        }

        let autoload_dynamic = scan(r##"autoload :Foo, "#@path""##);
        assert!(autoload_dynamic.imports.is_empty());
    }
}
