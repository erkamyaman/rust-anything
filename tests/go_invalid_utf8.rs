mod common;

use std::process::Command;

use rust_anything::{bridge, harness, process};

const SOURCE: &str = "package text

func Keep(s string) string { return s }

func KeepAll(xs []string) []string { return xs }

func KeepPair(p [2]string) [2]string { return p }

func KeepKeys(m map[string]string) map[string]string { return m }
";

const PORT: &str = "#![forbid(unsafe_code)]

pub fn keep(s: String) -> Result<String, String> {
    Ok(s)
}

pub fn keep_all(xs: Vec<String>) -> Result<Vec<String>, String> {
    Ok(xs)
}

pub fn keep_pair(p: Vec<String>) -> Result<Vec<String>, String> {
    Ok(p)
}

pub fn keep_keys(m: serde_json::Value) -> Result<serde_json::Value, String> {
    Ok(m)
}
";

/// Each call takes one string: through the typed call, a batch item, the binary wire (a list and a
/// map key) and the JSON dispatcher, which carries fixed-size arrays.
const APP: &str = "package main

import (
\t\"fmt\"
\t\"strings\"

\tport \"rust-anything.local/text_rs\"
)

var calls = []struct {
\tname string
\tcall func(string) string
}{
\t{\"typed\", port.Keep},
\t{\"batch\", func(s string) string {
\t\tb := port.NewKeepBatch([]string{\"first\", s})
\t\tdefer b.Close()
\t\treturn b.Run()[1]
\t}},
\t{\"list\", func(s string) string { return port.KeepAll([]string{\"first\", s})[1] }},
\t{\"json\", func(s string) string { return port.KeepPair([2]string{\"first\", s})[1] }},
\t{\"key\", func(s string) string {
\t\tfor k := range port.KeepKeys(map[string]string{s: \"v\"}) {
\t\t\treturn k
\t\t}
\t\treturn \"no key\"
\t}},
}

func answer(call func(string) string, s string) (out string) {
\tdefer func() {
\t\tif r := recover(); r != nil {
\t\t\tout = fmt.Sprint(r)
\t\t}
\t}()
\treturn call(s)
}

func main() {
\tfor _, c := range calls {
\t\tfor _, s := range []string{\"\", \"h\\u00e9\", \"kept \\ufffd\", \"nul \\x00\"} {
\t\t\tif got := answer(c.call, s); got != s {
\t\t\t\tfmt.Printf(\"%s: %q became %q\\n\", c.name, s, got)
\t\t\t}
\t\t}
\t\tfor _, s := range []string{\"\\xff\", \"a\\xe1\\x80\", \"\\ufffd\\xe0\\xa0b\"} {
\t\t\tif got := answer(c.call, s); !strings.Contains(got, \"not valid UTF-8\") {
\t\t\t\tfmt.Printf(\"%s: %q was not refused, it became %q\\n\", c.name, s, got)
\t\t\t}
\t\t}
\t}
\tfmt.Println(\"done\")
}
";

#[test]
fn a_go_string_that_is_not_utf8_is_refused_instead_of_changed() {
    let root = std::env::temp_dir().join(format!(
        "rust-anything-go-invalid-utf8-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("text")).unwrap();
    std::fs::write(root.join("go.mod"), "module example.com/text\n\ngo 1.21\n").unwrap();
    std::fs::write(root.join("text/text.go"), SOURCE).unwrap();
    let out = root.join("port");
    bridge::bridge(&bridge::Options {
        root: &root,
        unit: "text/",
        kind: None,
        out: Some(out.clone()),
        name: Some("text-rs".into()),
        force: false,
        keep: Vec::new(),
        lang: None,
        batch: vec!["Keep:s".into()],
        as_json: Vec::new(),
        allocator: Default::default(),
    })
    .unwrap();
    if !common::have("go") {
        let _ = std::fs::remove_dir_all(&root);
        return;
    }
    std::fs::write(out.join("src/port.rs"), PORT).unwrap();
    harness::build(&out).unwrap();
    let app = root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(
        app.join("go.mod"),
        format!(
            "module example.com/app\n\ngo 1.21\n\nrequire rust-anything.local/text_rs v0.0.0\n\n\
             replace rust-anything.local/text_rs => {:?}\n",
            out.join("go").display().to_string()
        ),
    )
    .unwrap();
    std::fs::write(app.join("main.go"), APP).unwrap();
    // Windows has no rpath: it finds the port's library through PATH.
    let mut path = vec![out.join("target/release")];
    path.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let run = process::output(
        Command::new("go")
            .args(["run", "."])
            .current_dir(&app)
            .env("GOWORK", "off")
            .env("GOFLAGS", "-mod=mod")
            .env("CGO_ENABLED", "1")
            .env("PATH", std::env::join_paths(path).unwrap()),
        process::TESTS,
    )
    .unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(stdout.trim_end(), "done");
    let _ = std::fs::remove_dir_all(&root);
}
