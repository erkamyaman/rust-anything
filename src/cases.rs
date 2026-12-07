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
    /// A function, or a class (its constructor arguments are the parameters).
    pub name: String,
    pub cases: usize,
    /// Cases that ended in an error or a panic, a class scenario counting once.
    pub threw: usize,
    /// One map per parameter position, in order.
    pub params: Vec<Kinds>,
    pub results: Kinds,
}

#[derive(Debug, Serialize)]
pub struct Stats {
    pub file: String,
    pub cases: usize,
    pub functions: Vec<FunctionStats>,
}

/// The kind of one recorded value. A marker is an object with one `$` key.
fn kind(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(_) => "bool".into(),
        Value::Number(_) => "number".into(),
        Value::String(_) => "string".into(),
        Value::Object(o) => match o.keys().next() {
            Some(k) if o.len() == 1 && k.starts_with('$') => k.clone(),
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

/// Statistics over the lines of a `cases.jsonl`, by function or class name.
pub fn stats(text: &str) -> Result<Vec<FunctionStats>> {
    let mut by_name: BTreeMap<String, FunctionStats> = BTreeMap::new();
    for (i, line) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let case = parse_deep(line).with_context(|| format!("{CASES} line {}", i + 1))?;
        let Some(name) = case["fn"].as_str().or_else(|| case["class"].as_str()) else {
            continue;
        };
        let s = by_name.entry(name.to_string()).or_default();
        s.name = name.to_string();
        s.cases += 1;
        let args = case["args"].as_array().or_else(|| case["ctor"].as_array());
        for (n, arg) in args.into_iter().flatten().enumerate() {
            if s.params.len() <= n {
                s.params.resize_with(n + 1, Kinds::new);
            }
            *s.params[n].entry(kind(arg)).or_default() += 1;
        }
        let steps = case["results"].as_array();
        let outcomes: Vec<&Value> = steps.map_or_else(|| vec![&case], |r| r.iter().collect());
        if outcomes.iter().any(|o| o.get("error").is_some()) || case.get("panic").is_some() {
            s.threw += 1;
        }
        for ok in outcomes.iter().filter_map(|o| o.get("ok")) {
            *s.results.entry(kind(ok)).or_default() += 1;
        }
    }
    Ok(by_name.into_values().collect())
}

pub fn read(crate_dir: &Path) -> Result<Stats> {
    let path = crate_dir.join(CASES);
    if !path.exists() {
        bail!(
            "no {CASES} in {} (run `rust-anything record` first)",
            crate_dir.display()
        );
    }
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let functions = stats(&text)?;
    Ok(Stats {
        file: path.display().to_string(),
        cases: functions.iter().map(|f| f.cases).sum(),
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
    let mut out = format!("{}: {} cases\n", s.file, s.cases);
    for f in &s.functions {
        let share = f.threw * 100 / f.cases.max(1);
        let _ = writeln!(
            out,
            "\n{}: {} cases, {} threw ({share}%)",
            f.name, f.cases, f.threw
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

    const LINES: &str = concat!(
        r#"{"fn":"f","args":["a",1,[1,"x"]],"ok":-1}"#,
        "\n",
        r#"{"fn":"f","args":[{"$utf16":[55357]},null,[]],"error":"boom"}"#,
        "\n",
        r#"{"fn":"f","args":["b",{"$bigint":"1"},{"k":1}],"ok":{"$date":"x"}}"#,
        "\n",
        r#"{"class":"C","ctor":[true],"calls":[],"results":[{"ok":1},{"error":"e"}]}"#,
        "\n",
    );

    #[test]
    fn counts_throws_and_kinds_per_parameter() {
        let all = stats(LINES).unwrap();
        let f = &all[1];
        assert_eq!((f.name.as_str(), f.cases, f.threw), ("f", 3, 1));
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
    fn a_class_scenario_counts_once_when_any_step_threw() {
        let c = &stats(LINES).unwrap()[0];
        assert_eq!((c.name.as_str(), c.cases, c.threw), ("C", 1, 1));
        assert_eq!(c.params[0].get("bool"), Some(&1));
        assert_eq!(c.results.get("number"), Some(&1));
    }

    #[test]
    fn text_shows_the_share_that_threw() {
        let s = Stats {
            file: "cases.jsonl".into(),
            cases: 3,
            functions: stats(LINES).unwrap(),
        };
        assert!(
            text(&s).contains("f: 3 cases, 1 threw (33%)"),
            "{}",
            text(&s)
        );
    }
}
