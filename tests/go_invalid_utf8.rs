//! Go strings are arbitrary bytes, not guaranteed UTF-8 (#2922).
//!
//! 1. When a Go port keeps `String`, invalid UTF-8 bytes must decode as one U+FFFD per invalid
//!    byte (matching Go's `range`, `utf8.DecodeRuneInString` and `encoding/json`), rather than
//!    Rust's `String::from_utf8_lossy` maximal-subpart collapse.
//! 2. When a Go port opts into `Vec<u8>` for a Go `string`, arbitrary non-UTF-8 bytes must
//!    round-trip untouched across typed cgo calls, the binary wire, the JSON fallback, and
//!    `record`/`diff`.
//! 3. A string inside a struct or a `serde_json::Value` argument stays text, decoded as in 1.

mod common;

use std::process::Command;

use rust_anything::{
    bridge,
    harness::{self, DiffOptions, RecordOptions},
    process,
};

const SOURCE: &str = r#"package pystr

import "strings"

type Label string

type Row struct {
	Text string `json:"text"`
}

type FloatRow struct {
	Text string  `json:"text"`
	N    float64 `json:"n"`
}

type MixedRow struct {
	Text string         `json:"text"`
	Meta map[string]int `json:"meta"`
}

func Lower(s string) string {
	return strings.ToLower(s)
}

func LowerSlice(xs []string) []string {
	out := make([]string, len(xs))
	for i, s := range xs {
		out[i] = strings.ToLower(s)
	}
	return out
}

func LowerASCII(s string) string {
	b := []byte(s)
	for i, c := range b {
		if c >= 'A' && c <= 'Z' {
			b[i] = c + ('a' - 'A')
		}
	}
	return string(b)
}

func Strip(s string) string {
	start, end := 0, len(s)
	for start < end && (s[start] == ' ' || s[start] == '\t') {
		start++
	}
	for end > start && (s[end-1] == ' ' || s[end-1] == '\t') {
		end--
	}
	return s[start:end]
}

func Prefix(s string, n int) string {
	if n < 0 {
		n = 0
	}
	if n > len(s) {
		n = len(s)
	}
	return s[:n]
}

func EchoSlice(xs []string) []string {
	out := make([]string, len(xs))
	copy(out, xs)
	return out
}

func SplitRaw(s string) (string, string) {
	mid := len(s) / 2
	return s[:mid], s[mid:]
}

func EchoRow(r Row) Row {
	return r
}

func RowLabel(r Row) string {
	if r.Text == "" {
		return "unnamed"
	}
	return "x:" + strings.ToLower(r.Text)
}

func RowLabelWithUint(r Row, id uint64) string {
	if id == 0 {
		return RowLabel(r)
	}
	return RowLabel(r)
}

func TagWithUint(s string, id uint64) string {
	if id == 0 {
		return s
	}
	return s
}

func LowerWithUint(s string, id uint64) string {
	if id == 0 {
		return strings.ToLower(s)
	}
	return strings.ToLower(s)
}

func TagRowWithUint(r Row, id uint64) Row {
	if id == 0 {
		return r
	}
	return r
}

func TagValueWithUint(s string, id uint64) string {
	if id == 0 {
		return s
	}
	return s
}

func EchoLabel(l Label) Label {
	return l
}

func EchoPairArray(xs [2]string) [2]string {
	return xs
}

func EchoOptSlice(xs []string, id uint64) []string {
	if id == 0 {
		return xs
	}
	return xs
}

func FlipPairBytes(b [2]byte) [2]byte {
	return [2]byte{b[1], b[0]}
}

func MutateSlice(xs []string) {
	if len(xs) > 0 {
		xs[0] = LowerASCII(xs[0])
	}
}

func TagFloatRowsWithUint(rows []FloatRow, id uint64) []FloatRow {
	if id == 0 {
		return rows
	}
	return rows
}

func TagFloatArrayWithUint(rows [2]FloatRow, id uint64) [2]FloatRow {
	if id == 0 {
		return rows
	}
	return rows
}

func TagNestedFloatRowsWithUint(rows [][]FloatRow, id uint64) [][]FloatRow {
	if id == 0 {
		return rows
	}
	return rows
}

func EchoMixedRow(r MixedRow) MixedRow {
	return r
}

func EchoMixedRowWithUint(r MixedRow, id uint64) MixedRow {
	if id == 0 {
		return r
	}
	return r
}
"#;

const PORT: &str = r#"#![forbid(unsafe_code)]

use serde_json::{Value, json};

fn go_lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn go_lower_str(s: &str) -> String {
    s.chars().map(go_lower).collect()
}

pub fn lower(s: String) -> Result<String, String> {
    Ok(go_lower_str(&s))
}

pub fn lower_slice(xs: Vec<String>) -> Result<Vec<String>, String> {
    Ok(xs.into_iter().map(|s| go_lower_str(&s)).collect())
}

pub fn lower_ascii(mut s: Vec<u8>) -> Result<Vec<u8>, String> {
    s.make_ascii_lowercase();
    Ok(s)
}

pub fn strip(s: Vec<u8>) -> Result<Vec<u8>, String> {
    let start = s
        .iter()
        .position(|&b| b != b' ' && b != b'\t')
        .unwrap_or(s.len());
    let end = s
        .iter()
        .rposition(|&b| b != b' ' && b != b'\t')
        .map_or(start, |i| i + 1);
    Ok(s[start..end].to_vec())
}

pub fn prefix(s: Vec<u8>, n: i64) -> Result<Vec<u8>, String> {
    let n = if n <= 0 {
        0
    } else {
        (n as usize).min(s.len())
    };
    Ok(s[..n].to_vec())
}

pub fn echo_slice(xs: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>, String> {
    Ok(xs)
}

fn to_json_bytes(b: &[u8]) -> Value {
    match std::str::from_utf8(b) {
        Ok(s) => Value::String(s.to_owned()),
        Err(_) => json!({"$bytes": b}),
    }
}

pub fn split_raw(s: Vec<u8>) -> Result<Value, String> {
    let mid = s.len() / 2;
    Ok(json!([to_json_bytes(&s[..mid]), to_json_bytes(&s[mid..])]))
}

pub fn echo_row(r: Value) -> Result<Value, String> {
    Ok(r)
}

pub fn row_label(r: Value) -> Result<String, String> {
    let text = r["text"].as_str().unwrap_or_default();
    Ok(if text.is_empty() {
        "unnamed".into()
    } else {
        format!("x:{}", go_lower_str(text))
    })
}

pub fn row_label_with_uint(r: Value, _id: u64) -> Result<String, String> {
    row_label(r)
}

pub fn tag_with_uint(s: Vec<u8>, _id: u64) -> Result<Vec<u8>, String> {
    Ok(s)
}

pub fn lower_with_uint(s: String, _id: u64) -> Result<String, String> {
    Ok(go_lower_str(&s))
}

pub fn tag_row_with_uint(r: Value, _id: u64) -> Result<Value, String> {
    Ok(r)
}

pub fn tag_value_with_uint(s: Value, _id: u64) -> Result<Value, String> {
    Ok(s)
}

pub fn echo_label(l: Vec<u8>) -> Result<Vec<u8>, String> {
    Ok(l)
}

pub fn echo_pair_array(xs: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>, String> {
    Ok(xs)
}

pub fn echo_opt_slice(xs: Option<Vec<Vec<u8>>>, _id: u64) -> Result<Option<Vec<Vec<u8>>>, String> {
    Ok(xs)
}

pub fn flip_pair_bytes(b: Vec<u8>) -> Result<Vec<u8>, String> {
    if b.len() != 2 {
        return Err("expected 2 bytes".into());
    }
    Ok(vec![b[1], b[0]])
}

#[allow(clippy::ptr_arg)]
pub fn mutate_slice(xs: &mut Vec<Vec<u8>>) -> Result<(), String> {
    if let Some(first) = xs.first_mut() {
        first.make_ascii_lowercase();
    }
    Ok(())
}

pub fn tag_float_rows_with_uint(rows: Value, _id: u64) -> Result<Value, String> {
    Ok(rows)
}

pub fn tag_float_array_with_uint(rows: Value, _id: u64) -> Result<Value, String> {
    Ok(rows)
}

pub fn tag_nested_float_rows_with_uint(rows: Value, _id: u64) -> Result<Value, String> {
    Ok(rows)
}

#[derive(serde::Deserialize, serde::Serialize)]
pub struct MixedRow<T> {
    pub text: String,
    pub meta: T,
}

pub fn echo_mixed_row(
    r: crate::port::MixedRow<Value>,
) -> Result<crate::port::MixedRow<Value>, String> {
    Ok(r)
}

pub fn echo_mixed_row_with_uint(
    r: crate::port::MixedRow<Value>,
    _id: u64,
) -> Result<crate::port::MixedRow<Value>, String> {
    Ok(r)
}
"#;

const GO_TEST: &str = r#"package pystr

import (
	"bytes"
	"encoding/hex"
	"encoding/json"
	"math"
	"strings"
	"testing"
)

func TestInvalidUTF8AcrossBridgePaths(t *testing.T) {
	// Full UTF-8 edge-case matrix: Go's strings.ToLower emits one U+FFFD per invalid byte.
	longInvalid := strings.Repeat("A", 300) + "\xe1\x80\xf0\x90\x80"
	inputs := []struct {
		name string
		raw  string
	}{
		{"empty", ""},
		{"ascii", "Hello"},
		{"valid_utf8", "Héllo😀"},
		{"literal_marker_text", `{"$bytes":[1,2]}`},
		{"trunc_2", "\xc2"},
		{"trunc_3_1", "\xe1"},
		{"trunc_3_2", "\xe1\x80"},
		{"trunc_3_2_ascii", "\xe1\x80A"},
		{"trunc_3_e0_a0", "\xe0\xa0"},
		{"trunc_4_1", "\xf0"},
		{"trunc_4_2", "\xf0\x90"},
		{"trunc_4_3", "\xf0\x90\x80"},
		{"trunc_4_3_ascii", "\xf0\x90\x80A"},
		{"overlong_2", "\xc0\x80"},
		{"overlong_3", "\xe0\x80\x80"},
		{"surrogate", "\xed\xa0\x80"},
		{"over_max", "\xf4\x90\x80\x80"},
		{"lone_cont", "\x80\xbf"},
		{"fe_ff", "\xfe\xff"},
		{"long_over_stack_buf", longInvalid},
	}

	// 1) Default String ports: typed cgo, binary wire slice, JSON fallback.
	sliceIn := make([]string, len(inputs))
	for i, tc := range inputs {
		sliceIn[i] = tc.raw
		want := strings.ToLower(tc.raw)
		if got := Lower(tc.raw); got != want {
			t.Fatalf("Lower(%s): got %s, want %s", tc.name, hex.EncodeToString([]byte(got)), hex.EncodeToString([]byte(want)))
		}
		if got := LowerWithUint(tc.raw, 42); got != want {
			t.Fatalf("LowerWithUint(%s): got %s, want %s", tc.name, hex.EncodeToString([]byte(got)), hex.EncodeToString([]byte(want)))
		}
	}
	sliceGot := LowerSlice(sliceIn)
	if len(sliceGot) != len(inputs) {
		t.Fatalf("LowerSlice len = %d, want %d", len(sliceGot), len(inputs))
	}
	for i, tc := range inputs {
		want := strings.ToLower(tc.raw)
		if sliceGot[i] != want {
			t.Fatalf("LowerSlice[%s]: got %s, want %s", tc.name, hex.EncodeToString([]byte(sliceGot[i])), hex.EncodeToString([]byte(want)))
		}
	}

	// 2) Byte-exact Vec<u8> ports: all four #2922 measured cases + >256-byte buffer path.
	if got, want := LowerASCII("A\xe1\x80B"), "a\xe1\x80b"; got != want {
		t.Fatalf("LowerASCII: got %s, want %s", hex.EncodeToString([]byte(got)), hex.EncodeToString([]byte(want)))
	}
	if got, want := Strip(" \ta\xe0\xa0b\t "), "a\xe0\xa0b"; got != want {
		t.Fatalf("Strip: got %s, want %s", hex.EncodeToString([]byte(got)), hex.EncodeToString([]byte(want)))
	}
	if got, want := Prefix("a\xe1\x80", 2), "a\xe1"; got != want {
		t.Fatalf("Prefix: got %s, want %s", hex.EncodeToString([]byte(got)), hex.EncodeToString([]byte(want)))
	}
	if got := LowerASCII(""); got != "" {
		t.Fatalf("LowerASCII empty: got %q", got)
	}
	if got, want := LowerASCII(longInvalid), strings.Repeat("a", 300)+"\xe1\x80\xf0\x90\x80"; got != want {
		t.Fatalf("LowerASCII long: len %d vs %d", len(got), len(want))
	}

	// 3) Byte-exact binary wire slice, tuple, struct, and JSON fallback.
	echoed := EchoSlice([]string{"", "ok", `{"$bytes":[1]}`, "a\xe1\x80b", "\xf0\x90\x80"})
	wantEcho := []string{"", "ok", `{"$bytes":[1]}`, "a\xe1\x80b", "\xf0\x90\x80"}
	if len(echoed) != len(wantEcho) {
		t.Fatalf("EchoSlice len = %d", len(echoed))
	}
	for i := range wantEcho {
		if echoed[i] != wantEcho[i] {
			t.Fatalf("EchoSlice[%d]: got %s, want %s", i, hex.EncodeToString([]byte(echoed[i])), hex.EncodeToString([]byte(wantEcho[i])))
		}
	}

	left, right := SplitRaw("a\xe1\x80b")
	if !bytes.Equal([]byte(left), []byte{'a', 0xe1}) || !bytes.Equal([]byte(right), []byte{0x80, 'b'}) {
		t.Fatalf("SplitRaw: got (%s, %s)", hex.EncodeToString([]byte(left)), hex.EncodeToString([]byte(right)))
	}

	row := EchoRow(Row{Text: "x\xe0\xa0\xff"})
	if row.Text != "x\ufffd\ufffd\ufffd" {
		t.Fatalf("EchoRow: got %s", hex.EncodeToString([]byte(row.Text)))
	}
	for _, text := range []string{"", "Ok", "\xff", "A\xe1\x80"} {
		want := "unnamed"
		if text != "" {
			want = "x:" + strings.ToLower(text)
		}
		if got := RowLabel(Row{Text: text}); got != want {
			t.Fatalf("RowLabel(%q): got %q, want %q", text, got, want)
		}
		if got := RowLabelWithUint(Row{Text: text}, 9); got != want {
			t.Fatalf("RowLabelWithUint(%q): got %q, want %q", text, got, want)
		}
	}
	validRow := EchoRow(Row{Text: `{"$bytes":[1,2]}`})
	if validRow.Text != `{"$bytes":[1,2]}` {
		t.Fatalf("EchoRow valid literal marker text: got %q", validRow.Text)
	}

	if got, want := TagWithUint("A\xe1\x80B", 9007199254740993), "A\xe1\x80B"; got != want {
		t.Fatalf("TagWithUint invalid UTF-8: got %s, want %s", hex.EncodeToString([]byte(got)), hex.EncodeToString([]byte(want)))
	}
	if got, want := TagWithUint(`{"$bytes":[1]}`, 7), `{"$bytes":[1]}`; got != want {
		t.Fatalf("TagWithUint literal marker text: got %q, want %q", got, want)
	}

	// 4) JSON fallback struct, Value param, defined string, fixed [2]string, nil Option<Vec<Vec<u8>>>,
	//    mutating effects, and negative control [2]byte with Vec<u8> port.
	if got := TagRowWithUint(Row{Text: "x\xe0\xa0\xff"}, 9); got.Text != "x\ufffd\ufffd\ufffd" {
		t.Fatalf("TagRowWithUint: got %s", hex.EncodeToString([]byte(got.Text)))
	}
	if got := TagValueWithUint("A\xe1\x80B", 9); got != "A\ufffd\ufffdB" {
		t.Fatalf("TagValueWithUint: got %s", hex.EncodeToString([]byte(got)))
	}
	if got := EchoLabel(Label("L\xe1\x80")); got != Label("L\xe1\x80") {
		t.Fatalf("EchoLabel: got %s", hex.EncodeToString([]byte(got)))
	}
	pair := EchoPairArray([2]string{"a\xe1", "b\x80"})
	if pair[0] != "a\xe1" || pair[1] != "b\x80" {
		t.Fatalf("EchoPairArray: got %s, %s", hex.EncodeToString([]byte(pair[0])), hex.EncodeToString([]byte(pair[1])))
	}
	if got := EchoOptSlice(nil, 9); got != nil {
		t.Fatalf("EchoOptSlice(nil): got %#v, want nil", got)
	}
	opt := EchoOptSlice([]string{"a\xe1\x80", "ok"}, 9)
	if len(opt) != 2 || opt[0] != "a\xe1\x80" || opt[1] != "ok" {
		t.Fatalf("EchoOptSlice: got %#v", opt)
	}
	if got := FlipPairBytes([2]byte{1, 2}); got != ([2]byte{2, 1}) {
		t.Fatalf("FlipPairBytes: got %v, want [2 1]", got)
	}
	mut := []string{"A\xe1\x80B", "KEEP"}
	MutateSlice(mut)
	if mut[0] != "a\xe1\x80b" || mut[1] != "KEEP" {
		t.Fatalf("MutateSlice: got %s, %q", hex.EncodeToString([]byte(mut[0])), mut[1])
	}

	// 5) JSON fallback slices, fixed arrays, and nested slices carrying BOTH invalid UTF-8 and
	//    non-finite floats (NaN, +Inf, -Inf, -0) keep the floats and read the text per byte.
	fRows := []FloatRow{
		{Text: "a\xe1\x80", N: math.NaN()},
		{Text: "ok", N: math.Inf(1)},
		{Text: "z\xff", N: math.Copysign(0, -1)},
	}
	gotFRows := TagFloatRowsWithUint(fRows, 9)
	if len(gotFRows) != 3 ||
		gotFRows[0].Text != "a\ufffd\ufffd" || !math.IsNaN(gotFRows[0].N) ||
		gotFRows[1].Text != "ok" || !math.IsInf(gotFRows[1].N, 1) ||
		gotFRows[2].Text != "z\ufffd" || gotFRows[2].N != 0 || !math.Signbit(gotFRows[2].N) {
		t.Fatalf("TagFloatRowsWithUint: got %+v", gotFRows)
	}
	fArr := [2]FloatRow{
		{Text: "ok", N: math.NaN()},
		{Text: "b\xe0\xa0", N: math.Inf(-1)},
	}
	gotFArr := TagFloatArrayWithUint(fArr, 9)
	if gotFArr[0].Text != "ok" || !math.IsNaN(gotFArr[0].N) ||
		gotFArr[1].Text != "b\ufffd\ufffd" || !math.IsInf(gotFArr[1].N, -1) {
		t.Fatalf("TagFloatArrayWithUint: got %+v", gotFArr)
	}
	gotNested := TagNestedFloatRowsWithUint([][]FloatRow{fRows[:2]}, 9)
	if len(gotNested) != 1 || len(gotNested[0]) != 2 ||
		gotNested[0][0].Text != "a\ufffd\ufffd" || !math.IsNaN(gotNested[0][0].N) ||
		gotNested[0][1].Text != "ok" || !math.IsInf(gotNested[0][1].N, 1) {
		t.Fatalf("TagNestedFloatRowsWithUint: got %+v", gotNested)
	}

	// 6) Binary wire & JSON fallback mixed aggregates (`MixedRow<Value>` with typed `text: String`
	//    + `meta: Value`) must decode invalid UTF-8 in `text` via per-byte U+FFFD rather than
	//    failing serde deserialization.
	mixed := EchoMixedRow(MixedRow{Text: "a\xe1\x80", Meta: map[string]int{"k": 1}})
	if mixed.Text != "a\ufffd\ufffd" || mixed.Meta["k"] != 1 {
		t.Fatalf("EchoMixedRow: got text=%s meta=%v", hex.EncodeToString([]byte(mixed.Text)), mixed.Meta)
	}
	mixedJSON := EchoMixedRowWithUint(MixedRow{Text: "a\xe1\x80", Meta: map[string]int{"k": 2}}, 9)
	if mixedJSON.Text != "a\ufffd\ufffd" || mixedJSON.Meta["k"] != 2 {
		t.Fatalf("EchoMixedRowWithUint: got text=%s meta=%v", hex.EncodeToString([]byte(mixedJSON.Text)), mixedJSON.Meta)
	}

	// 7) Escaped JSON marker keys (`\u0024bytes`) must decode at top level and inside structs,
	//    while ordinary strings with unicode escapes keep their decoded text.
	var escapedStr string
	if err := rustAnythingDecode(json.RawMessage(`{"\u0024bytes":[225,128]}`), &escapedStr); err != nil || escapedStr != "\xe1\x80" {
		t.Fatalf("escaped top-level $bytes: err=%v got=%s", err, hex.EncodeToString([]byte(escapedStr)))
	}
	var escapedRow Row
	if err := rustAnythingDecode(json.RawMessage(`{"text":{"\u0024bytes":[120,255]}}`), &escapedRow); err != nil || escapedRow.Text != "x\xff" {
		t.Fatalf("escaped struct $bytes: err=%v got=%s", err, hex.EncodeToString([]byte(escapedRow.Text)))
	}
	var plainEscaped string
	if err := rustAnythingDecode(json.RawMessage(`"h\u00e9llo"`), &plainEscaped); err != nil || plainEscaped != "héllo" {
		t.Fatalf("plain unicode escape string: err=%v got=%q", err, plainEscaped)
	}
}
"#;

#[test]
fn go_string_ports_match_go_invalid_utf8_and_byte_exact_vec_u8() {
    if !common::have("go") {
        return;
    }
    let root = common::Scratch::unique("rust-anything-go-invalid-utf8");
    std::fs::write(root.join("go.mod"), "module example.com/pystr\n\ngo 1.22\n").unwrap();
    std::fs::write(root.join("pystr.go"), SOURCE).unwrap();
    let out = root.join("port");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "pystr.go",
        kind: None,
        out: Some(out.clone()),
        name: Some("pystr-rs".into()),
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: Vec::new(),
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    std::fs::write(out.join("src/port.rs"), PORT).unwrap();
    bridge::refresh(&out).unwrap();

    // Generated glue for both String and Vec<u8> ports must pass clippy -D warnings.
    if common::have("cargo") {
        let clippy = process::output(
            Command::new("cargo")
                .args(["clippy", "--all-targets", "--", "-D", "warnings"])
                .current_dir(&out),
            process::BUILD,
        )
        .unwrap();
        assert!(
            clippy.status.success(),
            "generated crate failed clippy:\n{}",
            clippy.stderr_text()
        );
    }

    // Record and diff with `{"$bytes": [...]}` inputs, including malformed markers that must be
    // rejected as invalid arguments rather than decoded.
    let inputs = root.join("inputs.jsonl");
    std::fs::write(
        &inputs,
        concat!(
            "{\"fn\":\"Lower\",\"args\":[{\"$bytes\":[225,128]}]}\n",
            "{\"fn\":\"Lower\",\"args\":[{\"\\u0024bytes\":[225,128]}]}\n",
            "{\"fn\":\"LowerASCII\",\"args\":[{\"$bytes\":[65,225,128,66]}]}\n",
            "{\"fn\":\"Strip\",\"args\":[{\"$bytes\":[32,97,224,160,98,9]}]}\n",
            "{\"fn\":\"Prefix\",\"args\":[{\"$bytes\":[97,225,128]},2]}\n",
            "{\"fn\":\"EchoSlice\",\"args\":[[{\"$bytes\":[97,225,128,98]},\"ok\"]]}\n",
            "{\"fn\":\"TagWithUint\",\"args\":[{\"$bytes\":[65,225,128,66]},9007199254740993]}\n",
            "{\"fn\":\"EchoLabel\",\"args\":[{\"$bytes\":[76,225,128]}]}\n",
            "{\"fn\":\"EchoPairArray\",\"args\":[[{\"$bytes\":[97,225]},{\"$bytes\":[98,128]}]]}\n",
            "{\"fn\":\"FlipPairBytes\",\"args\":[[1,2]]}\n",
            "{\"fn\":\"MutateSlice\",\"args\":[[{\"$bytes\":[65,225,128,66]},\"KEEP\"]]}\n",
            "{\"fn\":\"LowerASCII\",\"args\":[\"{\\\"$bytes\\\":[1]}\"]}\n",
            "{\"fn\":\"Lower\",\"args\":[{\"$bytes\":[97],\"extra\":1}]}\n",
            "{\"fn\":\"Lower\",\"args\":[{\"$bytes\":[97.5]}]}\n",
            "{\"fn\":\"Lower\",\"args\":[{\"$bytes\":[256]}]}\n",
            "{\"fn\":\"Lower\",\"args\":[{\"$bytes\":null}]}\n",
        ),
    )
    .unwrap();
    let recorded = harness::record(&RecordOptions {
        crate_dir: &out,
        count: 0,
        inputs: Some(&inputs),
        module: None,
        resolve_from: None,
        node_args: &[],
        sandbox: false,
    })
    .unwrap();
    assert_eq!(
        recorded.cases, 12,
        "expected 12 valid cases (4 malformed $bytes markers rejected): {recorded:?}"
    );
    let cases = std::fs::read_to_string(out.join(harness::CASES)).unwrap();
    let cases: Vec<serde_json::Value> = cases
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    for (i, line) in std::fs::read_to_string(&inputs)
        .unwrap()
        .lines()
        .enumerate()
    {
        let input: serde_json::Value = serde_json::from_str(line).unwrap();
        let found = cases
            .iter()
            .any(|case| case["fn"] == input["fn"] && case["args"] == input["args"]);
        assert_eq!(found, i < 12, "unexpected recording status for {input}");
    }

    harness::build(&out).unwrap();
    let diff = harness::diff(&DiffOptions {
        crate_dir: &out,
        module: None,
        ignore_key_order: false,
        float_tolerance: None,
        node_args: &[],
    })
    .unwrap();
    assert_eq!((diff.failed, diff.passed), (0, 12), "{diff:#?}");

    std::fs::write(out.join("go/pystr_test.go"), GO_TEST).unwrap();
    let go_test = process::output(
        Command::new("go")
            .args(["test", "-v", "."])
            .current_dir(out.join("go"))
            .env("GOTOOLCHAIN", "local")
            .env("GOWORK", "off")
            .env("CGO_ENABLED", "1"),
        process::TESTS,
    )
    .unwrap();
    assert!(
        go_test.status.success(),
        "{}{}",
        String::from_utf8_lossy(&go_test.stdout),
        String::from_utf8_lossy(&go_test.stderr)
    );
}

#[test]
fn go_batch_string_items_match_go_per_byte_replacement() {
    if !common::have("go") {
        return;
    }
    let root = common::Scratch::unique("rust-anything-go-batch-utf8");
    std::fs::write(
        root.join("go.mod"),
        "module example.com/batchstr\n\ngo 1.22\n",
    )
    .unwrap();
    std::fs::write(
        root.join("batchstr.go"),
        "package batchstr\n\nimport \"strings\"\n\n\
         func JoinLower(item string, sep string) string {\n\treturn strings.ToLower(item) + sep\n}\n\n\
         func HasRawSep(item string, sep string) bool {\n\treturn len(sep) == 2 && sep[0] == 0xe0 && sep[1] == 0xa0 && len(item) > 0\n}\n",
    )
    .unwrap();
    let out = root.join("port");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "batchstr.go",
        kind: None,
        out: Some(out.clone()),
        name: Some("batchstr-rs".into()),
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: vec!["JoinLower:item".into(), "HasRawSep:item".into()],
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    std::fs::write(
        out.join("src/port.rs"),
        "#![forbid(unsafe_code)]\n\n\
         pub fn join_lower(item: String, sep: String) -> Result<String, String> {\n    \
             Ok(format!(\"{}{}\", item.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect::<String>(), sep))\n\
         }\n\n\
         pub fn has_raw_sep(item: String, sep: Vec<u8>) -> Result<bool, String> {\n    \
             Ok(sep == [0xe0, 0xa0] && !item.is_empty())\n\
         }\n",
    )
    .unwrap();
    bridge::refresh(&out).unwrap();
    harness::build(&out).unwrap();
    std::fs::write(
        out.join("go/batchstr_test.go"),
        r#"package batchstr

import (
	"encoding/hex"
	"strings"
	"testing"
)

func TestBatchInvalidUTF8(t *testing.T) {
	items := []string{"A\xe1\x80", "\xf0\x90\x80B", "ok"}
	sep := "\xe0\xa0"
	batch := NewJoinLowerBatch(items)
	defer batch.Close()
	got := batch.Run(sep)
	wantSep := "\ufffd\ufffd"
	for i, item := range items {
		want := strings.ToLower(item) + wantSep
		if got[i] != want {
			t.Fatalf("item %d: got %s, want %s", i, hex.EncodeToString([]byte(got[i])), hex.EncodeToString([]byte(want)))
		}
	}

	rawBatch := NewHasRawSepBatch(items)
	defer rawBatch.Close()
	hits := rawBatch.Run(sep)
	if len(hits) != len(items) {
		t.Fatalf("HasRawSep returned %d results, want %d", len(hits), len(items))
	}
	for i, hit := range hits {
		if !hit {
			t.Fatalf("HasRawSep item %d: got false, want true", i)
		}
	}
}
"#,
    )
    .unwrap();
    let go_test = process::output(
        Command::new("go")
            .args(["test", "-v", "."])
            .current_dir(out.join("go"))
            .env("GOTOOLCHAIN", "local")
            .env("GOWORK", "off")
            .env("CGO_ENABLED", "1"),
        process::TESTS,
    )
    .unwrap();
    assert!(
        go_test.status.success(),
        "{}{}",
        String::from_utf8_lossy(&go_test.stdout),
        String::from_utf8_lossy(&go_test.stderr)
    );
}
