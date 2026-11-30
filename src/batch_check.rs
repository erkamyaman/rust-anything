//! Checks custom batch indexes (`port::<Fn>Index`) against the crate's recorded cases.
//!
//! `diff` and `gate` only call the per-item exports, so a port whose `<Fn>Index::run` or `rank`
//! diverges from the recording (or from `run`'s sorted results) would otherwise pass. When a crate
//! defines a custom `<Fn>Index`, this module groups the recorded cases of `<fn>` by the other
//! parameters, generates `tests/rust_anything_batch.rs`, and runs it with `cargo test`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::bridge::{Manifest, snake_case};
use crate::codegen::{PortApi, PortFn, Wire, wire};
use crate::codegen_batch::{Batch, Spec, fixed, rank_body, spec_with};
use crate::harness::CASES;
use crate::lang::Lang;
use crate::ts::exports::ExportedFn;

pub const TEST_FILE: &str = "tests/rust_anything_batch.rs";
const TEST_NAME: &str = "rust_anything_batch";
const RESULT_PREFIX: &str = "RUST_ANYTHING_BATCH_RESULT:";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BatchDiff {
    pub function: String,
    pub index: String,
    pub groups: usize,
    pub cases: usize,
    pub passed: usize,
    pub failed: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rank_checks: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rank_passed: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rank_failed: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mismatches: Vec<Value>,
}

impl BatchDiff {
    pub fn ok(&self) -> bool {
        self.failed == 0 && self.rank_failed == 0
    }
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

pub fn is_generated_test(crate_dir: &Path, path: &Path) -> bool {
    path == crate_dir.join(TEST_FILE)
        || path
            .strip_prefix(crate_dir)
            .ok()
            .is_some_and(|rel| rel == Path::new(TEST_FILE))
}

struct CustomBatch<'a> {
    batch: &'a Batch,
    spec: Spec<'a>,
    export: Option<&'a ExportedFn>,
}

fn custom_batches<'a>(manifest: &'a Manifest, api: &'a PortApi) -> Vec<CustomBatch<'a>> {
    let dynamic = manifest.language == Lang::Ruby;
    manifest
        .batches
        .iter()
        .filter_map(|batch| {
            let spec = spec_with(batch, api, dynamic).ok()?;
            if !spec.custom {
                return None;
            }
            let export = manifest.exports.iter().find(|e| e.name == batch.function);
            Some(CustomBatch {
                batch,
                spec,
                export,
            })
        })
        .collect()
}

fn crate_ident(crate_dir: &Path, manifest: &Manifest) -> String {
    if let Ok(cargo) = std::fs::read_to_string(crate_dir.join("Cargo.toml"))
        && let Ok(doc) = cargo.parse::<toml_edit::DocumentMut>()
    {
        if let Some(name) = doc
            .get("lib")
            .and_then(|l| l.get("name"))
            .and_then(|n| n.as_str())
        {
            return name.replace('-', "_");
        }
        if let Some(name) = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(|n| n.as_str())
        {
            return name.replace('-', "_");
        }
    }
    manifest.lib_name()
}

fn crate_edition(crate_dir: &Path) -> String {
    if let Ok(cargo) = std::fs::read_to_string(crate_dir.join("Cargo.toml"))
        && let Ok(doc) = cargo.parse::<toml_edit::DocumentMut>()
        && let Some(ed) = doc
            .get("package")
            .and_then(|p| p.get("edition"))
            .and_then(|e| e.as_str())
    {
        return ed.to_string();
    }
    "2024".into()
}

fn option_inner(ty: &str) -> Option<&str> {
    let rest = ty.trim().strip_prefix("Option")?.trim_start();
    rest.strip_prefix('<')?.strip_suffix('>').map(str::trim)
}

fn vec_inner(ty: &str) -> Option<&str> {
    let rest = ty.trim().strip_prefix("Vec")?.trim_start();
    rest.strip_prefix('<')?.strip_suffix('>').map(str::trim)
}

fn is_option_ty(ty: &str) -> bool {
    option_inner(ty).is_some()
}

fn is_undefined(v: &Value) -> bool {
    v.as_object()
        .is_some_and(|o| o.len() == 1 && o.get("$undefined") == Some(&Value::Bool(true)))
}

fn decode_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Object(o) if o.len() == 1 => {
            let arr = o.get("$utf16")?.as_array()?;
            let units: Option<Vec<u16>> = arr
                .iter()
                .map(|u| u.as_u64().and_then(|n| u16::try_from(n).ok()))
                .collect();
            Some(String::from_utf16_lossy(&units?))
        }
        _ => None,
    }
}

fn decode_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::Object(o) if o.len() == 1 => match o.get("$num")?.as_str()? {
            "NaN" => Some(f64::NAN),
            "Infinity" => Some(f64::INFINITY),
            "-Infinity" => Some(f64::NEG_INFINITY),
            "-0" => Some(-0.0),
            _ => None,
        },
        _ => None,
    }
}

fn decode_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::Object(o) if o.len() == 1 => o.get("$int")?.as_str()?.parse::<i64>().ok(),
        _ => None,
    }
}

fn f64_literal(f: f64) -> String {
    if f.is_nan() {
        "f64::NAN".into()
    } else if f == f64::INFINITY {
        "f64::INFINITY".into()
    } else if f == f64::NEG_INFINITY {
        "f64::NEG_INFINITY".into()
    } else if f == 0.0 && f.is_sign_negative() {
        "-0.0_f64".into()
    } else {
        format!("{f:?}_f64")
    }
}

fn rust_expr(v: &Value, ty: &str, uses_serde: &mut bool) -> Option<(String, String)> {
    let ty = ty.trim();
    match ty {
        "String" | "&str" => {
            let s = decode_string(v)?;
            Some((format!("String::from({s:?})"), format!("S:{s:?}")))
        }
        "f64" => {
            let f = decode_f64(v)?;
            let key = if f.is_nan() {
                "F:NaN".to_string()
            } else {
                format!("F:{}", f.to_bits())
            };
            Some((f64_literal(f), key))
        }
        "i64" => {
            let n = decode_i64(v)?;
            let expr = if n == i64::MIN {
                "i64::MIN".into()
            } else {
                format!("{n}_i64")
            };
            Some((expr, format!("I:{n}")))
        }
        "bool" => {
            let b = v.as_bool()?;
            Some((b.to_string(), format!("B:{b}")))
        }
        _ if option_inner(ty).is_some() => {
            let inner = option_inner(ty)?;
            if v.is_null() || is_undefined(v) {
                Some(("None".into(), "O:None".into()))
            } else {
                let (expr, key) = rust_expr(v, inner, uses_serde)?;
                Some((format!("Some({expr})"), format!("O:Some({key})")))
            }
        }
        _ if vec_inner(ty).is_some() => {
            let inner = vec_inner(ty)?;
            let arr = v.as_array()?;
            let mut exprs = Vec::with_capacity(arr.len());
            let mut keys = Vec::with_capacity(arr.len());
            for item in arr {
                let (e, k) = rust_expr(item, inner, uses_serde)?;
                exprs.push(e);
                keys.push(k);
            }
            Some((
                format!("vec![{}]", exprs.join(", ")),
                format!("V:[{}]", keys.join(",")),
            ))
        }
        _ => {
            *uses_serde = true;
            let json = serde_json::to_string(v).ok()?;
            if matches!(ty, "serde_json::Value" | "Value") {
                Some((
                    format!("parse_deep_json::<serde_json::Value>({json:?})"),
                    format!("J:{json}"),
                ))
            } else if wire(ty) == Wire::Json {
                Some((format!("from_json({json:?})"), format!("J:{json}")))
            } else {
                None
            }
        }
    }
}

fn extract_case_args(case: &Value, f: &PortFn, export: Option<&ExportedFn>) -> Option<Vec<Value>> {
    let args = case.get("args")?.as_array()?;
    let kwargs = case.get("kwargs").and_then(Value::as_object);
    let mut out = Vec::with_capacity(f.params.len());
    for (i, (rust_name, ty)) in f.params.iter().enumerate() {
        if let Some(val) = args.get(i) {
            out.push(val.clone());
            continue;
        }
        let orig_name = export
            .and_then(|e| e.params.get(i))
            .map(|p| p.name.as_str());
        let kw_val = kwargs.and_then(|kw| {
            orig_name
                .and_then(|n| kw.get(n))
                .or_else(|| kw.get(rust_name.trim_start_matches("r#")))
        });
        if let Some(val) = kw_val {
            out.push(val.clone());
        } else if is_option_ty(ty) {
            out.push(Value::Null);
        } else {
            return None;
        }
    }
    Some(out)
}

struct OkCase {
    item_expr: String,
    item_display: String,
    expected_exprs: Vec<String>,
    expected_display: String,
}

struct OkGroup {
    fixed_exprs: Vec<String>,
    fixed_display: String,
    cases: Vec<OkCase>,
}

struct ErrorCase {
    item_expr: String,
    item_display: String,
    fixed_exprs: Vec<String>,
    fixed_display: String,
}

fn format_display(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "<value>".into())
}

struct EmitContext<'a> {
    crate_ident: &'a str,
    cases: &'a [Value],
    known_diffs: &'a [Value],
    tol: Option<f64>,
    sort_keys: bool,
}

#[derive(Default)]
struct KnownMatch {
    ok_exprs: Vec<(String, String)>,
    allows_error: bool,
}

fn known_alternatives(
    known: &[Value],
    fn_name: &str,
    raw_args: &Value,
    ret_ty: &str,
    uses_serde: &mut bool,
) -> KnownMatch {
    let mut out = KnownMatch::default();
    for entry in known {
        if entry["fn"].as_str() == Some(fn_name) && &entry["args"] == raw_args {
            if entry["actual"].get("error").is_some() {
                out.allows_error = true;
            }
            if let Some(ok_val) = entry["actual"].get("ok")
                && let Some((expr, _)) = rust_expr(ok_val, ret_ty, uses_serde)
            {
                out.ok_exprs.push((expr, format_display(ok_val)));
            }
        }
    }
    out
}

fn build_batch_test_body(
    ctx: &EmitContext<'_>,
    cb: &CustomBatch<'_>,
    uses_serde: &mut bool,
    uses_rank: &mut bool,
) -> (String, String) {
    let crate_ident = ctx.crate_ident;
    let s = &cb.spec;
    let index_name = s.index.strip_prefix("port::").unwrap_or(&s.index);
    let ret_ty = s.f.ret.trim();
    let fixed_params = fixed(s);
    let fixed_indices: Vec<usize> = (0..s.f.params.len()).filter(|i| *i != s.item).collect();
    let has_rank = s.custom_rank && rank_body(ret_ty).is_some();
    if has_rank {
        *uses_rank = true;
    }

    let mut groups: BTreeMap<String, OkGroup> = BTreeMap::new();
    let mut error_cases: Vec<ErrorCase> = Vec::new();

    for case in ctx.cases {
        if case["fn"].as_str() != Some(cb.batch.function.as_str()) {
            continue;
        }
        let Some(full_args) = extract_case_args(case, s.f, cb.export) else {
            continue;
        };
        let Some((item_expr, _)) = rust_expr(&full_args[s.item], &s.item_ty, uses_serde) else {
            continue;
        };
        let mut fixed_exprs = Vec::with_capacity(fixed_indices.len());
        let mut fixed_keys = Vec::with_capacity(fixed_indices.len());
        let mut fixed_disp = Vec::with_capacity(fixed_indices.len());
        let mut valid_fixed = true;
        for (idx, (_, fty)) in fixed_indices.iter().zip(&fixed_params) {
            match rust_expr(&full_args[*idx], fty, uses_serde) {
                Some((expr, key)) => {
                    fixed_exprs.push(expr);
                    fixed_keys.push(key);
                    fixed_disp.push(format_display(&full_args[*idx]));
                }
                None => {
                    valid_fixed = false;
                    break;
                }
            }
        }
        if !valid_fixed {
            continue;
        }
        let group_key = fixed_keys.join("\x1f");
        let fixed_display = fixed_disp.join(", ");
        let raw_args = &case["args"];
        let alts = known_alternatives(
            ctx.known_diffs,
            &cb.batch.function,
            raw_args,
            ret_ty,
            uses_serde,
        );

        if let Some(ok_val) = case.get("ok") {
            if alts.allows_error && alts.ok_exprs.is_empty() {
                continue;
            }
            let Some((ok_expr, _)) = rust_expr(ok_val, ret_ty, uses_serde) else {
                continue;
            };
            let mut expected_exprs = vec![ok_expr];
            let mut disp_parts = vec![format_display(ok_val)];
            for (alt_expr, alt_disp) in alts.ok_exprs {
                if !expected_exprs.contains(&alt_expr) {
                    expected_exprs.push(alt_expr);
                    disp_parts.push(alt_disp);
                }
            }
            let entry = groups.entry(group_key).or_insert_with(|| OkGroup {
                fixed_exprs,
                fixed_display,
                cases: Vec::new(),
            });
            entry.cases.push(OkCase {
                item_expr,
                item_display: format_display(&full_args[s.item]),
                expected_exprs,
                expected_display: disp_parts.join(" or "),
            });
        } else if case.get("error").is_some() && alts.ok_exprs.is_empty() {
            error_cases.push(ErrorCase {
                item_expr,
                item_display: format_display(&full_args[s.item]),
                fixed_exprs,
                fixed_display,
            });
        }
    }

    let test_fn = format!("{}_batch_index", snake_case(&cb.batch.function));
    let mut out = String::new();
    let _ = writeln!(out, "#[test]\nfn {test_fn}() {{");
    let _ = writeln!(out, "    let mut passed: usize = 0;");
    let _ = writeln!(out, "    let mut failed: usize = 0;");
    let rank_mut = if has_rank { "mut " } else { "" };
    let _ = writeln!(out, "    let {rank_mut}rank_checks: usize = 0;");
    let _ = writeln!(out, "    let {rank_mut}rank_passed: usize = 0;");
    let _ = writeln!(out, "    let {rank_mut}rank_failed: usize = 0;");
    let _ = writeln!(out, "    let mut mismatches: Vec<String> = Vec::new();");

    let mut total_cases = 0usize;
    let total_groups = groups.len() + usize::from(!error_cases.is_empty());

    let tol_expr = match ctx.tol {
        Some(t) => format!("Some({t:?}_f64)"),
        None => "None".to_string(),
    };

    let fn_lit = format!("{:?}", cb.batch.function);
    let idx_lit = format!("{:?}", index_name);

    for (g_idx, group) in groups.values().enumerate() {
        total_cases += group.cases.len();
        let fixed_lit = format!("{:?}", group.fixed_display);
        let _ = writeln!(out, "    {{");
        for (p_idx, fexpr) in group.fixed_exprs.iter().enumerate() {
            let _ = writeln!(out, "        let p_{p_idx} = {fexpr};");
        }
        let call_args: Vec<String> = (0..group.fixed_exprs.len())
            .map(|p_idx| {
                if has_rank {
                    format!("p_{p_idx}.clone()")
                } else {
                    format!("p_{p_idx}")
                }
            })
            .collect();
        let call_args_str = call_args.join(", ");
        let _ = writeln!(out, "        let items = vec![");
        for c in &group.cases {
            let _ = writeln!(out, "            {},", c.item_expr);
        }
        let _ = writeln!(out, "        ];");
        let _ = writeln!(
            out,
            "        let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {crate_ident}::port::{index_name}::new(items)));"
        );
        let _ = writeln!(out, "        match built {{");
        let _ = writeln!(out, "            Err(_) => {{");
        let _ = writeln!(out, "                failed += {};", group.cases.len());
        let _ = writeln!(
            out,
            "                mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"group\", {g_idx}.to_string()), (\"other_args\", json_string({fixed_lit})), (\"expected\", json_string(\"index build\")), (\"actual\", json_string(\"Rust panic in new\"))]));"
        );
        let _ = writeln!(out, "            }}");
        let _ = writeln!(out, "            Ok(index) => {{");
        let _ = writeln!(
            out,
            "                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| index.run({call_args_str})));"
        );
        let _ = writeln!(out, "                match ran {{");
        let _ = writeln!(out, "                    Err(_) => {{");
        let _ = writeln!(
            out,
            "                        failed += {};",
            group.cases.len()
        );
        let _ = writeln!(
            out,
            "                        mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"group\", {g_idx}.to_string()), (\"other_args\", json_string({fixed_lit})), (\"expected\", json_string(\"Ok(...)\")), (\"actual\", json_string(\"Rust panic in run\"))]));"
        );
        let _ = writeln!(out, "                    }}");
        let _ = writeln!(out, "                    Ok(Err(err)) => {{");
        let _ = writeln!(
            out,
            "                        failed += {};",
            group.cases.len()
        );
        let _ = writeln!(
            out,
            "                        mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"group\", {g_idx}.to_string()), (\"other_args\", json_string({fixed_lit})), (\"expected\", json_string(\"Ok(...)\")), (\"actual\", json_string(&format!(\"Err({{err}})\")))]));"
        );
        let _ = writeln!(out, "                    }}");
        let _ = writeln!(out, "                    Ok(Ok(actual_vec)) => {{");
        let _ = writeln!(
            out,
            "                        if actual_vec.len() != {} {{",
            group.cases.len()
        );
        let _ = writeln!(
            out,
            "                            failed += {};",
            group.cases.len()
        );
        let _ = writeln!(
            out,
            "                            mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"group\", {g_idx}.to_string()), (\"other_args\", json_string({fixed_lit})), (\"expected\", json_string(\"{} results\")), (\"actual\", json_string(&format!(\"{{}} results\", actual_vec.len())))]));",
            group.cases.len()
        );
        let _ = writeln!(out, "                        }} else {{");
        for (i, c) in group.cases.iter().enumerate() {
            let cmp_checks: Vec<String> = c
                .expected_exprs
                .iter()
                .map(|exp| {
                    compare_expr(
                        ret_ty,
                        exp,
                        &format!("&actual_vec[{i}]"),
                        &tol_expr,
                        ctx.sort_keys,
                    )
                })
                .collect();
            let item_lit = format!("{:?}", c.item_display);
            let exp_lit = format!("{:?}", c.expected_display);
            let _ = writeln!(
                out,
                "                            if {} {{",
                cmp_checks.join(" || ")
            );
            let _ = writeln!(out, "                                passed += 1;");
            let _ = writeln!(out, "                            }} else {{");
            let _ = writeln!(out, "                                failed += 1;");
            let _ = writeln!(
                out,
                "                                mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"group\", {g_idx}.to_string()), (\"item\", json_string({item_lit})), (\"other_args\", json_string({fixed_lit})), (\"expected\", json_string({exp_lit})), (\"actual\", json_string(&format!(\"{{:?}}\", &actual_vec[{i}])))]));"
            );
            let _ = writeln!(out, "                            }}");
        }
        if has_rank {
            let sep = if call_args_str.is_empty() { "" } else { ", " };
            let _ = writeln!(
                out,
                "                            let scores: Vec<f64> = actual_vec.iter().map(|r| *r as f64).collect();"
            );
            let _ = writeln!(
                out,
                "                            for min in rank_mins(&scores) {{"
            );
            let _ = writeln!(out, "                                rank_checks += 1;");
            let _ = writeln!(
                out,
                "                                let expected_order = rank_expected(&scores, min);"
            );
            let _ = writeln!(
                out,
                "                                let got_rank = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| index.rank({call_args_str}{sep}min)));"
            );
            let _ = writeln!(out, "                                match got_rank {{");
            let _ = writeln!(
                out,
                "                                    Ok(Ok(got)) if got == expected_order => rank_passed += 1,"
            );
            let _ = writeln!(out, "                                    Ok(Ok(got)) => {{");
            let _ = writeln!(
                out,
                "                                        rank_failed += 1;"
            );
            let _ = writeln!(
                out,
                "                                        mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"kind\", json_string(\"rank\")), (\"group\", {g_idx}.to_string()), (\"min\", json_string(&format!(\"{{min:?}}\"))), (\"expected\", json_string(&format!(\"{{expected_order:?}}\"))), (\"actual\", json_string(&format!(\"{{got:?}}\")))]));"
            );
            let _ = writeln!(out, "                                    }}");
            let _ = writeln!(
                out,
                "                                    Ok(Err(err)) => {{"
            );
            let _ = writeln!(
                out,
                "                                        rank_failed += 1;"
            );
            let _ = writeln!(
                out,
                "                                        mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"kind\", json_string(\"rank\")), (\"group\", {g_idx}.to_string()), (\"min\", json_string(&format!(\"{{min:?}}\"))), (\"expected\", json_string(&format!(\"{{expected_order:?}}\"))), (\"actual\", json_string(&format!(\"Err({{err}})\")))]));"
            );
            let _ = writeln!(out, "                                    }}");
            let _ = writeln!(out, "                                    Err(_) => {{");
            let _ = writeln!(
                out,
                "                                        rank_failed += 1;"
            );
            let _ = writeln!(
                out,
                "                                        mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"kind\", json_string(\"rank\")), (\"group\", {g_idx}.to_string()), (\"min\", json_string(&format!(\"{{min:?}}\"))), (\"expected\", json_string(&format!(\"{{expected_order:?}}\"))), (\"actual\", json_string(\"Rust panic in rank\"))]));"
            );
            let _ = writeln!(out, "                                    }}");
            let _ = writeln!(out, "                                }}");
            let _ = writeln!(out, "                            }}");
        }
        let _ = writeln!(out, "                        }}");

        let _ = writeln!(out, "                    }}");
        let _ = writeln!(out, "                }}");
        let _ = writeln!(out, "            }}");
        let _ = writeln!(out, "        }}");
        let _ = writeln!(out, "    }}");
    }

    for (e_idx, ec) in error_cases.iter().enumerate() {
        total_cases += 1;
        let item_lit = format!("{:?}", ec.item_display);
        let fixed_lit = format!("{:?}", ec.fixed_display);
        let _ = writeln!(out, "    {{");
        for (p_idx, fexpr) in ec.fixed_exprs.iter().enumerate() {
            let _ = writeln!(out, "        let p_{p_idx} = {fexpr};");
        }
        let call_args: Vec<String> = (0..ec.fixed_exprs.len())
            .map(|p_idx| format!("p_{p_idx}"))
            .collect();
        let _ = writeln!(out, "        let items = vec![{}];", ec.item_expr);
        let _ = writeln!(
            out,
            "        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {crate_ident}::port::{index_name}::new(items).run({})));",
            call_args.join(", ")
        );
        let _ = writeln!(out, "        match ran {{");
        let _ = writeln!(out, "            Ok(Err(_)) => passed += 1,");
        let _ = writeln!(out, "            Ok(Ok(got)) => {{");
        let _ = writeln!(out, "                failed += 1;");
        let _ = writeln!(
            out,
            "                mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"error_case\", {e_idx}.to_string()), (\"item\", json_string({item_lit})), (\"other_args\", json_string({fixed_lit})), (\"expected\", json_string(\"Err(...)\")), (\"actual\", json_string(&format!(\"Ok({{got:?}})\")))]));"
        );
        let _ = writeln!(out, "            }}");
        let _ = writeln!(out, "            Err(_) => {{");
        let _ = writeln!(out, "                failed += 1;");
        let _ = writeln!(
            out,
            "                mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"error_case\", {e_idx}.to_string()), (\"item\", json_string({item_lit})), (\"other_args\", json_string({fixed_lit})), (\"expected\", json_string(\"Err(...)\")), (\"actual\", json_string(\"Rust panic\"))]));"
        );
        let _ = writeln!(out, "            }}");
        let _ = writeln!(out, "        }}");
        let _ = writeln!(out, "    }}");
    }

    if total_cases == 0 {
        let _ = writeln!(out, "    failed = 1;");
        let _ = writeln!(
            out,
            "    mismatches.push(json_object(&[(\"fn\", json_string({fn_lit})), (\"index\", json_string({idx_lit})), (\"expected\", json_string(\">= 1 recorded case\")), (\"actual\", json_string(\"0 recorded cases matched\"))]));"
        );
    }

    let _ = writeln!(
        out,
        "    let shown: Vec<String> = mismatches.iter().take(20).cloned().collect();"
    );
    let _ = writeln!(
        out,
        "    let report = json_object(&[\n\
         \x20       (\"function\", json_string({fn_lit})),\n\
         \x20       (\"index\", json_string({idx_lit})),\n\
         \x20       (\"groups\", {total_groups}.to_string()),\n\
         \x20       (\"cases\", {total_cases}.to_string()),\n\
         \x20       (\"passed\", passed.to_string()),\n\
         \x20       (\"failed\", failed.to_string()),\n\
         \x20       (\"rank_checks\", rank_checks.to_string()),\n\
         \x20       (\"rank_passed\", rank_passed.to_string()),\n\
         \x20       (\"rank_failed\", rank_failed.to_string()),\n\
         \x20       (\"mismatches\", format!(\"[{{}}]\", shown.join(\",\"))),\n\
         \x20   ]);"
    );
    let _ = writeln!(out, "    println!(\"{RESULT_PREFIX}{{report}}\");");
    let _ = writeln!(
        out,
        "    assert!(failed == 0 && rank_failed == 0, \"{index_name} batch index mismatch: {{}}/{{}} cases matched ({{failed}} failed), {{rank_passed}}/{{rank_checks}} rank checks matched ({{rank_failed}} failed); first: {{}}\", passed, {total_cases}, mismatches.first().map(String::as_str).unwrap_or(\"\"));"
    );
    let _ = writeln!(out, "}}");

    (test_fn, out)
}

fn compare_expr(
    ret_ty: &str,
    expected_expr: &str,
    actual_ref: &str,
    tol_expr: &str,
    sort_keys: bool,
) -> String {
    match ret_ty {
        "f64" => format!("f64_matches({expected_expr}, *{actual_ref}, {tol_expr})"),
        "i64" | "bool" => format!("*{actual_ref} == {expected_expr}"),
        "String" => format!("{actual_ref} == &{expected_expr}"),
        _ => format!("value_matches(&{expected_expr}, {actual_ref}, {tol_expr}, {sort_keys})"),
    }
}

fn format_with_rustfmt(source: &str, edition: &str) -> String {
    let Ok(mut child) = Command::new("rustfmt")
        .args(["--edition", edition])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return source.to_string();
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(source.as_bytes());
    }
    match child.wait_with_output() {
        Ok(out) if out.status.success() => {
            String::from_utf8(out.stdout).unwrap_or_else(|_| source.to_string())
        }
        _ => source.to_string(),
    }
}

fn remove_generated_test(crate_dir: &Path) {
    let test_path = crate_dir.join(TEST_FILE);
    if test_path.exists() {
        let _ = std::fs::remove_file(&test_path);
    }
    if let Some(tests_dir) = test_path.parent()
        && tests_dir.is_dir()
        && std::fs::read_dir(tests_dir).is_ok_and(|mut d| d.next().is_none())
    {
        let _ = std::fs::remove_dir(tests_dir);
    }
}

/// Synchronizes `tests/rust_anything_batch.rs` for custom batch indexes when `cases.jsonl` exists.
/// Returns the generated test function names; empty when the crate has no custom index or no
/// recording.
pub fn sync_test(
    crate_dir: &Path,
    float_tolerance: Option<f64>,
    ignore_key_order: bool,
) -> Result<Vec<String>> {
    let manifest = Manifest::load(crate_dir)?;
    if manifest.batches.is_empty() {
        remove_generated_test(crate_dir);
        return Ok(Vec::new());
    }
    let cases_path = crate_dir.join(CASES);
    if !cases_path.is_file() {
        remove_generated_test(crate_dir);
        return Ok(Vec::new());
    }
    let Ok(port) = std::fs::read_to_string(crate_dir.join("src/port.rs")) else {
        remove_generated_test(crate_dir);
        return Ok(Vec::new());
    };
    let mut api = crate::codegen::parse_port(&port);
    crate::bridge::match_export_names(&manifest, &mut api);
    let custom = custom_batches(&manifest, &api);
    if custom.is_empty() {
        remove_generated_test(crate_dir);
        return Ok(Vec::new());
    }

    let text = std::fs::read_to_string(&cases_path)
        .with_context(|| format!("reading {}", cases_path.display()))?;
    let mut cases = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        cases.push(crate::harness::parse_deep(line)?);
    }
    let known = crate::recording::known_diffs(crate_dir)?;
    let tol = float_tolerance.or(manifest.float_tolerance);
    let sort_keys = ignore_key_order || manifest.ignore_key_order;
    let ident = crate_ident(crate_dir, &manifest);
    let edition = crate_edition(crate_dir);
    let ctx = EmitContext {
        crate_ident: &ident,
        cases: &cases,
        known_diffs: &known,
        tol,
        sort_keys,
    };

    let mut uses_serde = false;
    let mut uses_rank = false;
    let mut test_names = Vec::new();
    let mut test_bodies = String::new();
    for cb in &custom {
        let (_test_fn, body) = build_batch_test_body(&ctx, cb, &mut uses_serde, &mut uses_rank);
        test_names.push(cb.batch.function.clone());
        test_bodies.push('\n');
        test_bodies.push_str(&body);
    }

    let mut source = String::from(
        "//! Generated by rust-anything to check custom batch indexes against recorded cases.\n\n\
         #![allow(clippy::all, dead_code, unused_mut, unused_variables, trivial_numeric_casts)]\n\n",
    );
    source.push_str(COMMON_HELPERS);
    if uses_rank {
        source.push_str(RANK_HELPERS);
    }
    if uses_serde {
        source.push_str(SERDE_HELPERS);
    }
    source.push_str(&test_bodies);

    let formatted = format_with_rustfmt(&source, &edition);
    let test_path = crate_dir.join(TEST_FILE);
    if let Some(parent) = test_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let unchanged = std::fs::read_to_string(&test_path).is_ok_and(|old| old == formatted);
    if !unchanged {
        std::fs::write(&test_path, formatted)
            .with_context(|| format!("writing {}", test_path.display()))?;
    }
    Ok(test_names)
}

/// Synchronizes `tests/rust_anything_batch.rs` using the crate manifest's saved comparison flags.
pub fn sync_for_gate(crate_dir: &Path) -> Result<Vec<String>> {
    sync_test(crate_dir, None, false)
}

/// Runs the custom batch index checks and returns one [`BatchDiff`] per custom batch index.
pub fn run(
    crate_dir: &Path,
    float_tolerance: Option<f64>,
    ignore_key_order: bool,
) -> Result<Vec<BatchDiff>> {
    let tests = sync_test(crate_dir, float_tolerance, ignore_key_order)?;
    if tests.is_empty() {
        return Ok(Vec::new());
    }
    let target = crate::cache::target_for(crate_dir)?;
    let mut cmd = Command::new("cargo");
    cmd.args(["test", "--manifest-path"])
        .arg(crate_dir.join("Cargo.toml"))
        .args(["--test", TEST_NAME, "--", "--nocapture"])
        .env("CARGO_TARGET_DIR", &target.dir);
    let output = crate::process::output(&mut cmd, crate::process::BUILD).with_context(|| {
        format!(
            "running custom batch index check in {}",
            crate_dir.display()
        )
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut results = Vec::new();
    for line in stdout.lines() {
        if let Some(json) = line.strip_prefix(RESULT_PREFIX) {
            let parsed: BatchDiff = serde_json::from_str(json)
                .with_context(|| format!("parsing batch index result: {json}"))?;
            results.push(parsed);
        }
    }
    if results.len() != tests.len() && !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = stderr.lines().rev().take(25).collect();
        bail!(
            "batch index check failed to run ({}):\n{}",
            output.status,
            tail.into_iter().rev().collect::<Vec<_>>().join("\n")
        );
    }
    if results.len() != tests.len() {
        bail!(
            "batch index check reported {} of {} custom batch results",
            results.len(),
            tests.len()
        );
    }
    results.sort_by_key(|r| {
        tests
            .iter()
            .position(|f| f == &r.function)
            .unwrap_or(usize::MAX)
    });
    Ok(results)
}

pub fn diff_line(b: &BatchDiff) -> String {
    let group_word = if b.groups == 1 { "group" } else { "groups" };
    let mut line = format!(
        "Batch {} ({}): {}/{} cases match across {} {group_word}",
        b.index, b.function, b.passed, b.cases, b.groups
    );
    if b.failed > 0 {
        let _ = write!(line, " ({} failed)", b.failed);
    }
    if b.rank_checks > 0 {
        let _ = write!(
            line,
            ", {}/{} rank checks match",
            b.rank_passed, b.rank_checks
        );
        if b.rank_failed > 0 {
            let _ = write!(line, " ({} failed)", b.rank_failed);
        }
    }
    line
}

pub fn mismatch_line(m: &Value) -> String {
    if m.get("kind").and_then(Value::as_str) == Some("rank") {
        return format!(
            "{}::rank(min={}): expected {}, got {}",
            m["index"].as_str().unwrap_or("Index"),
            m["min"].as_str().unwrap_or("?"),
            m["expected"].as_str().unwrap_or("?"),
            m["actual"].as_str().unwrap_or("?")
        );
    }
    let index = m["index"].as_str().unwrap_or("Index");
    let other = m["other_args"].as_str().unwrap_or("");
    let expected = m["expected"].as_str().unwrap_or("?");
    let actual = m["actual"].as_str().unwrap_or("?");
    match m.get("item").and_then(Value::as_str) {
        Some(item) => format!("{index}({item} | {other}): expected {expected}, got {actual}"),
        None => format!(
            "{index}(group {} | {other}): expected {expected}, got {actual}",
            m["group"]
        ),
    }
}

pub fn gate_detail(batches: &[BatchDiff]) -> String {
    let lines: Vec<String> = batches
        .iter()
        .map(|b| {
            let mut s = diff_line(b);
            if !b.ok()
                && let Some(first) = b.mismatches.first()
            {
                let _ = write!(s, "; first: {}", mismatch_line(first));
            }
            s
        })
        .collect();
    lines.join("\n")
}

const COMMON_HELPERS: &str = r#"fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_object(fields: &[(&str, String)]) -> String {
    let mut out = String::from("{");
    for (i, (k, v)) in fields.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&json_string(k));
        out.push(':');
        out.push_str(v);
    }
    out.push('}');
    out
}

fn f64_matches(expected: f64, actual: f64, tol: Option<f64>) -> bool {
    if expected.is_nan() {
        return actual.is_nan();
    }
    if let Some(t) = tol {
        return expected == actual
            || (expected.is_finite()
                && actual.is_finite()
                && (expected - actual).abs() <= t * expected.abs().max(actual.abs()).max(1.0));
    }
    if expected == 0.0 {
        return actual == 0.0 && expected.is_sign_negative() == actual.is_sign_negative();
    }
    expected == actual
}
"#;

const RANK_HELPERS: &str = r#"
fn rank_expected(values: &[f64], min: f64) -> Vec<u32> {
    let mut hits: Vec<(f64, u32)> = values
        .iter()
        .enumerate()
        .map(|(i, &r)| (r, u32::try_from(i).unwrap_or(u32::MAX)))
        .filter(|(r, _)| *r >= min)
        .collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    hits.into_iter().map(|(_, i)| i).collect()
}

fn rank_mins(values: &[f64]) -> Vec<f64> {
    let mut finite: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if finite.is_empty() {
        return vec![f64::NEG_INFINITY, 0.0, f64::INFINITY];
    }
    finite.sort_by(f64::total_cmp);
    let below = if finite[0] > f64::MIN / 2.0 {
        finite[0] - 1.0
    } else {
        f64::NEG_INFINITY
    };
    let mid = finite[finite.len() / 2];
    let above = if finite[finite.len() - 1] < f64::MAX / 2.0 {
        finite[finite.len() - 1] + 1.0
    } else {
        f64::INFINITY
    };
    let mut out = Vec::new();
    for m in [below, mid, above] {
        if !out.iter().any(|x: &f64| x.to_bits() == m.to_bits()) {
            out.push(m);
        }
    }
    out
}
"#;

const SERDE_HELPERS: &str = r#"
fn parse_deep_json<T: serde::de::DeserializeOwned>(text: &str) -> T {
    let mut de = serde_json::Deserializer::from_str(text);
    de.disable_recursion_limit();
    <T as serde::Deserialize>::deserialize(&mut de).unwrap()
}

fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> T {
    if text == "{\"$undefined\":true}" {
        let mut de = serde_json::Deserializer::from_str(text);
        de.disable_recursion_limit();
        if let Ok(v) = <T as serde::Deserialize>::deserialize(&mut de) {
            return v;
        }
        return serde_json::from_str::<T>("null").unwrap();
    }
    parse_deep_json::<T>(text)
}

fn value_matches(
    expected: &serde_json::Value,
    actual: &serde_json::Value,
    tol: Option<f64>,
    ignore_key_order: bool,
) -> bool {
    match (expected, actual) {
        (serde_json::Value::Number(e), serde_json::Value::Number(a)) => {
            if e == a {
                return true;
            }
            let Some(t) = tol else { return false };
            if !e.is_f64() && !a.is_f64() {
                return false;
            }
            match (e.as_f64(), a.as_f64()) {
                (Some(x), Some(y)) => f64_matches(x, y, Some(t)),
                _ => false,
            }
        }
        (serde_json::Value::Array(e), serde_json::Value::Array(a)) => {
            e.len() == a.len()
                && e.iter()
                    .zip(a)
                    .all(|(x, y)| value_matches(x, y, tol, ignore_key_order))
        }
        (serde_json::Value::Object(e), serde_json::Value::Object(a)) => {
            e.len() == a.len()
                && (ignore_key_order || e.keys().eq(a.keys()))
                && e.iter().all(|(k, x)| {
                    a.get(k)
                        .is_some_and(|y| value_matches(x, y, tol, ignore_key_order))
                })
        }
        _ => expected == actual,
    }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn converts_special_values_and_options_to_rust_expressions() {
        let mut serde = false;
        assert_eq!(
            rust_expr(&json!({"$num": "-0"}), "f64", &mut serde),
            Some(("-0.0_f64".into(), format!("F:{}", (-0.0_f64).to_bits())))
        );
        assert_eq!(
            rust_expr(&json!({"$num": "NaN"}), "f64", &mut serde),
            Some(("f64::NAN".into(), "F:NaN".into()))
        );
        assert_eq!(
            rust_expr(&json!(i64::MIN), "i64", &mut serde),
            Some(("i64::MIN".into(), format!("I:{}", i64::MIN)))
        );
        assert_eq!(
            rust_expr(&json!({"$utf16": [97, 0xd800, 98]}), "&str", &mut serde),
            Some((
                format!("String::from({:?})", "a\u{fffd}b"),
                format!("S:{:?}", "a\u{fffd}b")
            ))
        );
        assert_eq!(
            rust_expr(&json!({"$undefined": true}), "Option<String>", &mut serde),
            Some(("None".into(), "O:None".into()))
        );
        assert_eq!(
            rust_expr(&json!(null), "Option<String>", &mut serde),
            Some(("None".into(), "O:None".into()))
        );
        assert!(!serde, "primitive/option types must not pull in serde_json");
        assert!(rust_expr(&json!(null), "String", &mut serde).is_none());
        assert!(rust_expr(&json!("bad"), "f64", &mut serde).is_none());

        assert!(
            rust_expr(
                &json!({"long": true}),
                "Option<serde_json::Value>",
                &mut serde
            )
            .is_some()
        );
        assert!(serde, "serde_json::Value parameters flag uses_serde");
    }

    #[test]
    fn extracts_kwargs_and_trailing_options_with_matching_group_keys() {
        let f = PortFn {
            js_name: "label".into(),
            rust_name: "label".into(),
            params: vec![
                ("n".into(), "f64".into()),
                ("sep".into(), "String".into()),
                ("opt".into(), "Option<String>".into()),
            ],
            ret: "String".into(),
            fallible: false,
            is_async: false,
        };
        let positional =
            extract_case_args(&json!({"fn": "label", "args": [1.0, "-"]}), &f, None).unwrap();
        assert_eq!(positional, vec![json!(1.0), json!("-"), json!(null)]);

        let keyword = extract_case_args(
            &json!({"fn": "label", "args": [2.0], "kwargs": {"sep": "-", "opt": null}}),
            &f,
            None,
        )
        .unwrap();
        assert_eq!(keyword, vec![json!(2.0), json!("-"), json!(null)]);

        // `$undefined` and omitted `None` share the same canonical grouping key.
        let mut serde = false;
        assert_eq!(
            rust_expr(&json!({"$undefined": true}), "Option<String>", &mut serde)
                .unwrap()
                .1,
            rust_expr(&json!(null), "Option<String>", &mut serde)
                .unwrap()
                .1,
        );
    }

    #[test]
    fn formats_diff_and_gate_lines() {
        let ok = BatchDiff {
            function: "count".into(),
            index: "CountIndex".into(),
            groups: 1,
            cases: 10,
            passed: 10,
            failed: 0,
            rank_checks: 3,
            rank_passed: 3,
            rank_failed: 0,
            mismatches: Vec::new(),
        };
        assert!(ok.ok());
        assert_eq!(
            diff_line(&ok),
            "Batch CountIndex (count): 10/10 cases match across 1 group, 3/3 rank checks match"
        );

        let bad = BatchDiff {
            function: "count".into(),
            index: "CountIndex".into(),
            groups: 2,
            cases: 4,
            passed: 2,
            failed: 2,
            rank_checks: 0,
            rank_passed: 0,
            rank_failed: 0,
            mismatches: vec![json!({
                "index": "CountIndex",
                "item": "\"a b\"",
                "other_args": "",
                "expected": "1",
                "actual": "2.0"
            })],
        };
        assert!(!bad.ok());
        assert_eq!(
            gate_detail(&[bad]),
            "Batch CountIndex (count): 2/4 cases match across 2 groups (2 failed); first: CountIndex(\"a b\" | ): expected 1, got 2.0"
        );
    }

    #[test]
    fn handles_known_diffs_and_empty_cases_without_rank_noise() {
        let f = PortFn {
            js_name: "count".into(),
            rust_name: "count".into(),
            params: vec![("text".into(), "String".into())],
            ret: "f64".into(),
            fallible: false,
            is_async: false,
        };
        let batch = Batch {
            function: "count".into(),
            param: "text".into(),
        };
        let api = PortApi {
            functions: vec![f],
            ..Default::default()
        };
        let mut spec = spec_with(&batch, &api, false).unwrap();
        spec.custom = true;
        spec.custom_rank = true;
        let cb = CustomBatch {
            batch: &batch,
            spec,
            export: None,
        };

        let cases = vec![json!({"fn": "unrelated", "args": ["x"], "ok": 1.0})];
        let known = vec![json!({
            "fn": "count",
            "args": ["a"],
            "actual": {"ok": 2.0}
        })];
        let mut uses_serde = false;
        let mut uses_rank = false;
        let empty_ctx = EmitContext {
            crate_ident: "demo",
            cases: &cases,
            known_diffs: &known,
            tol: None,
            sort_keys: false,
        };
        let (_name, empty_body) =
            build_batch_test_body(&empty_ctx, &cb, &mut uses_serde, &mut uses_rank);
        assert!(empty_body.contains("failed = 1;"));
        assert!(empty_body.contains("0 recorded cases matched"));
        assert!(uses_rank);

        let mut dummy_serde = false;
        let km = known_alternatives(&known, "count", &json!(["a"]), "f64", &mut dummy_serde);
        assert_eq!(km.ok_exprs.len(), 1);
        assert!(!km.allows_error);

        let err_known = vec![json!({
            "fn": "count",
            "args": ["b"],
            "actual": {"error": "boom"}
        })];
        let km_err =
            known_alternatives(&err_known, "count", &json!(["b"]), "f64", &mut dummy_serde);
        assert!(km_err.allows_error);
        assert!(km_err.ok_exprs.is_empty());

        let non_empty = vec![json!({"fn": "count", "args": ["hi"], "ok": 1.0})];
        let body_ctx = EmitContext {
            crate_ident: "demo",
            cases: &non_empty,
            known_diffs: &known,
            tol: None,
            sort_keys: false,
        };
        let (_name, body) = build_batch_test_body(&body_ctx, &cb, &mut uses_serde, &mut uses_rank);
        let else_pos = body.find("} else {").unwrap();
        let rank_pos = body.find("rank_checks += 1;").unwrap();
        assert!(
            rank_pos > else_pos,
            "rank must only run when run() length matches"
        );
    }
}
