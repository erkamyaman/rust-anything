//! `cases`: what a recording holds, per function. Count, how many threw, the kinds of value each
//! parameter took and the kinds of result, so nobody has to script over `cases.jsonl` to see
//! what the generator drew or which markers (`$utf16`, `$bigint`, `$date`) the recording uses.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::Value;

use crate::harness::{CASES, parse_deep};

/// How often each kind of value was recorded: `string`, `number`, `bool`, `null`, `array`,
/// `array<string|number>`, `object`, or a marker such as `$utf16`.
pub type Kinds = BTreeMap<String, usize>;

#[derive(Debug, Default, Clone, Serialize, PartialEq)]
pub struct FunctionStats {
    /// A function, a class (its constructor arguments are the parameters) or a method, `Class.method`.
    pub name: String,
    pub cases: usize,
    /// Calls that ended in an error or a panic. For a class entry that is a constructor that
    /// threw; a method that threw counts under `Class.method`.
    pub threw: usize,
    /// One map per parameter position, in order.
    pub params: Vec<Kinds>,
    pub results: Kinds,
}

#[derive(Debug, Serialize)]
pub struct Stats {
    pub file: String,
    /// Recorded lines (a class scenario is one, however many calls it makes).
    pub cases: usize,
    /// The last line did not parse, as when a recording is in progress, and was skipped.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub torn: bool,
    pub functions: Vec<FunctionStats>,
}

/// The markers the encoders write (`$object` is not one: it wraps a plain object that looks like
/// a marker). Shortcut: a list kept by hand, so a marker added to an encoder reads as `object`
/// here until it is added.
const MARKERS: [&str; 35] = [
    "$undefined",
    "$utf16",
    "$num",
    "$bigint",
    "$date",
    "$bytes",
    "$buffer",
    "$map",
    "$set",
    "$typed",
    "$function",
    "$symbol",
    "$regexp",
    "$error",
    "$resource",
    "$tuple",
    "$int",
    "$dict",
    "$path",
    "$codepoints",
    "$cycle",
    "$sym",
    "$hash",
    "$repr",
    "$sha256",
    "$float",
    "$uuid",
    "$timedelta",
    "$time",
    "$range",
    "$numpy",
    "$fraction",
    "$decimal",
    "$datetime",
    "$complex",
];

/// The kind of one recorded value: a marker is an object with one key from [`MARKERS`].
fn kind(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(_) => "bool".into(),
        Value::Number(_) => "number".into(),
        Value::String(_) => "string".into(),
        Value::Object(o) => match o.keys().next() {
            Some(k) if o.len() == 1 && MARKERS.contains(&k.as_str()) => k.clone(),
            _ => "object".into(),
        },
        Value::Array(items) => {
            let mut inner: Vec<String> = items
                .iter()
                .map(|i| match i {
                    Value::Array(_) => "array".to_string(),
                    other => kind(other),
                })
                .collect();
            inner.sort();
            inner.dedup();
            if inner.is_empty() {
                "array".into()
            } else {
                format!("array<{}>", inner.join("|"))
            }
        }
    }
}

/// Counts one call: its arguments by position, whether it threw, and the kind of what it returned.
fn count(s: &mut FunctionStats, args: Option<&Vec<Value>>, outcome: &Value) {
    s.cases += 1;
    for (n, arg) in args.into_iter().flatten().enumerate() {
        if s.params.len() <= n {
            s.params.resize_with(n + 1, Kinds::new);
        }
        *s.params[n].entry(kind(arg)).or_default() += 1;
    }
    if outcome.get("error").is_some() || outcome.get("panic").is_some() {
        s.threw += 1;
    }
    if let Some(ok) = outcome.get("ok") {
        *s.results.entry(kind(ok)).or_default() += 1;
    }
}

/// Statistics over the lines of a `cases.jsonl`, by function. A class is one entry for its
/// constructor (`results[0]`), and each method is its own entry, `Class.method`, from `calls`
/// and the steps after the constructor. A last line that does not parse is a recording in
/// progress and is skipped.
pub fn stats(text: &str) -> Result<Vec<FunctionStats>> {
    Ok(scan(text)?.0)
}

/// [`stats`], the number of recorded lines, and whether a torn last line was skipped.
fn scan(text: &str) -> Result<(Vec<FunctionStats>, usize, bool)> {
    let (mut recorded, mut torn) = (0, false);
    let mut by_name: BTreeMap<String, FunctionStats> = BTreeMap::new();
    let lines: Vec<(usize, &str)> = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .collect();
    for (at, &(i, line)) in lines.iter().enumerate() {
        let case = match parse_deep(line) {
            Ok(case) => case,
            Err(_) if at + 1 == lines.len() => {
                torn = true;
                break;
            }
            Err(e) => return Err(e).with_context(|| format!("{CASES} line {}", i + 1)),
        };
        recorded += 1;
        if let Some(name) = case["fn"].as_str() {
            let s = by_name.entry(name.to_string()).or_default();
            s.name = name.to_string();
            count(s, case["args"].as_array(), &case);
        } else if let Some(class) = case["class"].as_str() {
            let steps = case["results"].as_array();
            let step = |n: usize| steps.and_then(|r| r.get(n)).unwrap_or(&Value::Null);
            let s = by_name.entry(class.to_string()).or_default();
            s.name = class.to_string();
            let ctor = step(0);
            count(s, case["ctor"].as_array(), ctor);
            // The constructor's `{ok: true}` is no result worth a kind.
            s.results.clear();
            for (n, call) in case["calls"].as_array().into_iter().flatten().enumerate() {
                let (Some(method), Some(outcome)) =
                    (call["method"].as_str(), steps.and_then(|r| r.get(n + 1)))
                else {
                    continue;
                };
                let name = format!("{class}.{method}");
                let m = by_name.entry(name.clone()).or_default();
                m.name = name;
                count(m, call["args"].as_array(), outcome);
            }
        }
    }
    Ok((by_name.into_values().collect(), recorded, torn))
}

pub fn read(crate_dir: &Path) -> Result<Stats> {
    if !crate_dir.is_dir() {
        bail!(
            "no folder {} (run `rust-anything bridge` first)",
            crate_dir.display()
        );
    }
    let path = crate_dir.join(CASES);
    if !path.exists() {
        bail!(
            "no {CASES} in {} (run `rust-anything record` first)",
            crate_dir.display()
        );
    }
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let (functions, cases, torn) = scan(&text)?;
    Ok(Stats {
        file: path.display().to_string(),
        cases,
        torn,
        functions,
    })
}

fn kinds_text(k: &Kinds) -> String {
    let mut sorted: Vec<_> = k.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    sorted
        .iter()
        .map(|(kind, n)| format!("{kind} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn text(s: &Stats) -> String {
    let mut out = format!(
        "{}: {} {}\n",
        s.file,
        s.cases,
        if s.cases == 1 { "case" } else { "cases" }
    );
    if s.torn {
        out.push_str("skipped a torn last line\n");
    }
    for f in &s.functions {
        let share = f.threw * 100 / f.cases.max(1);
        let _ = writeln!(
            out,
            "\n{}: {} {}, {} threw ({share}%)",
            f.name,
            f.cases,
            if f.cases == 1 { "case" } else { "cases" },
            f.threw
        );
        for (n, p) in f.params.iter().enumerate() {
            let _ = writeln!(out, "  arg {n}: {}", kinds_text(p));
        }
        if !f.results.is_empty() {
            let _ = writeln!(out, "  result: {}", kinds_text(&f.results));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // The shape `runScenario` records: `results[0]` is the constructor, then one step per call.
    const LINES: &str = concat!(
        r#"{"fn":"f","args":["a",1,[1,"x"]],"ok":-1}"#,
        "\n",
        r#"{"fn":"f","args":[{"$utf16":[55357]},null,[]],"error":"boom"}"#,
        "\n",
        r#"{"fn":"f","args":["b",{"$bigint":"1"},{"k":1}],"ok":{"$date":"x"}}"#,
        "\n",
        r#"{"class":"C","ctor":[true],"calls":[{"method":"inc","args":[2]},{"method":"inc","args":["x"]}],"results":[{"ok":true},{"ok":3},{"error":"e"}]}"#,
        "\n",
    );

    fn find<'a>(all: &'a [FunctionStats], name: &str) -> &'a FunctionStats {
        all.iter().find(|f| f.name == name).unwrap()
    }

    #[test]
    fn counts_throws_and_kinds_per_parameter() {
        let all = stats(LINES).unwrap();
        let f = find(&all, "f");
        assert_eq!((f.cases, f.threw), (3, 1));
        assert_eq!(
            f.params[0],
            Kinds::from([("string".into(), 2), ("$utf16".into(), 1)])
        );
        assert_eq!(f.params[1].get("$bigint"), Some(&1));
        assert_eq!(
            f.params[2],
            Kinds::from([
                ("array<number|string>".into(), 1),
                ("array".into(), 1),
                ("object".into(), 1)
            ])
        );
        assert_eq!(
            f.results,
            Kinds::from([("number".into(), 1), ("$date".into(), 1)])
        );
    }

    #[test]
    fn a_class_gets_its_constructor_and_one_entry_per_method() {
        let all = stats(LINES).unwrap();
        let c = find(&all, "C");
        assert_eq!((c.cases, c.threw), (1, 0));
        assert_eq!(c.params[0].get("bool"), Some(&1));
        assert!(c.results.is_empty(), "the constructor's ok is no result");
        let inc = find(&all, "C.inc");
        assert_eq!((inc.cases, inc.threw), (2, 1));
        assert_eq!(
            inc.params[0],
            Kinds::from([("number".into(), 1), ("string".into(), 1)])
        );
        assert_eq!(inc.results, Kinds::from([("number".into(), 1)]));
    }

    #[test]
    fn only_real_markers_are_markers() {
        assert_eq!(
            kind(&serde_json::json!({"$object": {"$utf16": 1}})),
            "object"
        );
        assert_eq!(kind(&serde_json::json!({"$ref": "#/a"})), "object");
        for m in ["$function", "$symbol", "$regexp", "$error", "$resource"] {
            assert_eq!(kind(&serde_json::json!({ m: "x" })), m);
        }
        assert_eq!(kind(&serde_json::json!({"$utf16": [1]})), "$utf16");
    }

    #[test]
    fn a_torn_last_line_is_skipped_but_an_earlier_one_is_an_error() {
        let torn = "{\"fn\":\"f\",\"args\":[],\"ok\":1}\n{\"fn\":\"f\",\"ar";
        assert_eq!(stats(torn).unwrap()[0].cases, 1);
        assert!(stats("{\"fn\":\"f\",\"ar\n{\"fn\":\"f\"}\n").is_err());
    }

    #[test]
    fn the_header_counts_recorded_lines_not_method_calls() {
        let (all, lines, torn) = scan(LINES).unwrap();
        assert_eq!((lines, torn), (4, false));
        assert!(all.iter().map(|f| f.cases).sum::<usize>() > lines);
        let (_, lines, torn) = scan(&format!("{LINES}{{\"fn\"")).unwrap();
        assert_eq!((lines, torn), (4, true));
        let s = Stats {
            file: "c".into(),
            cases: lines,
            torn,
            functions: all,
        };
        assert!(text(&s).starts_with("c: 4 cases\nskipped a torn last line\n"));
    }

    #[test]
    fn text_shows_the_share_that_threw() {
        let s = Stats {
            file: "cases.jsonl".into(),
            cases: 3,
            torn: false,
            functions: stats(LINES).unwrap(),
        };
        assert!(
            text(&s).contains("f: 3 cases, 1 threw (33%)"),
            "{}",
            text(&s)
        );
        assert!(text(&s).contains("C: 1 case, 0 threw (0%)"), "{}", text(&s));
    }
}
