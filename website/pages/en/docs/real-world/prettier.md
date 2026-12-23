---
title: Prettier rewritten in Rust
description: "Prettier ported to Rust with the same output byte for byte, about 18x faster from the command line. How it was checked and what to use today."
source: docs/real-world.md
---

# Prettier rewritten in Rust

**We ported Prettier 3.6.2 to Rust and compared it with the original on 17,224 recorded runs. Every output matched, byte for byte. Rust did 92.1% of the runs alone, and the other 7.9% went back to Prettier.** From the command line it is about 18x faster.

This is a test of Rust Anything on a large real program. It is not on npm and it is not an official Prettier project. If you need a fast formatter for your team today, see [what to use](#what-to-use-today).

## How fast is it?

| Test | Prettier | Rust port | Speedup |
| --- | ---: | ---: | ---: |
| 59 files from three real repositories, one process per file | 3.63 s | 0.20 s | 18x |
| 2,360 JavaScript and TypeScript files, one process per file | 128.6 s | 6.9 s | 18.8x |
| 2,004 CSS, SCSS and Less files, one process per file | 107.5 s | 12.7 s | 8.5x |
| 6,305 Markdown files, one process per file | 352.2 s | 22.5 s | 15.6x |
| The same 2,360 JavaScript and TypeScript files, already warmed up | 600 ms | 143 ms | 4.2x |

**Most of the command line gain is Node starting up**, about 55 ms per file against 3 ms. If you format many files in one Prettier run, Node starts only once, so expect something closer to the last row.

Measured on an Apple M4 with Node 24.15.0. The first of two runs is shown, and the second was close.

## Where the port was slower

The part that prints the layout was slower when JavaScript called it on its own: 134 µs a call against 65 µs. Each call had to turn the whole document into JSON and back. The finished port avoids this by doing the whole file in Rust.

## What runs in Rust

| Language | In Rust |
| --- | --- |
| JavaScript, TypeScript, JSX | Most files. New syntax proposals and embedded CSS, GraphQL, HTML or Markdown go to Prettier |
| JSON | 995 of the 1,019 cases Prettier formats |
| GraphQL | All 787 |
| YAML | 3,309 of 3,310 |
| Markdown | 6,305 of 6,350 |
| CSS, SCSS, Less | All 2,004 |
| HTML, Vue, Angular | None, they go to Prettier |

It reads `.prettierrc` files in JSON, `package.json`, `.editorconfig` and the ignore files. Settings written in YAML, TOML, JSON5 or JavaScript go to Prettier.

## How it was checked

1. **Record.** `rust-anything app record` ran the real Prettier on its own test files, on files from real repositories and on broken input, and saved the output, errors and exit codes.
2. **Forward.** A Rust program took over the command and sent every file to Prettier. Nothing had moved yet.
3. **Port.** One language at a time moved to Rust. When the port meets something it does not know, it hands the whole file to Prettier instead of guessing.
4. **Replay.** Every recorded run was compared again after each step.
5. **Attack.** About 6 million random runs looked for differences outside the recording. They found about 75. Each one is now fixed or handed to Prettier.

A match on 17,224 runs is strong evidence and not a proof. A file nobody recorded can still format differently.

You can use the same steps on your own tool: [port a whole app](/docs/whole-apps/overview).

## What to use today

These formatters are written in Rust and maintained for daily use:

| Tool | In short |
| --- | --- |
| [Biome](https://biomejs.dev/) | Formatter and linter in one. It states 97% compatibility with Prettier |
| [Oxfmt](https://oxc.rs/docs/guide/usage/formatter.html) | Formatter from the Oxc project that follows Prettier's command line |
| [dprint](https://dprint.dev/) | One tool with a plugin per language |

Try them on a copy of your repository and read the diff first. If you depend on Prettier plugins, stay with Prettier.

## Questions

### Is there an official Prettier in Rust?

Not this one. This port is an example by Rust Anything, and Prettier itself is written in JavaScript.

### Can Prettier format Rust code?

Not on its own. For Rust code use [rustfmt](https://github.com/rust-lang/rustfmt), the standard formatter: run `cargo fmt`.

### Can I try the port?

Yes, from source. The [code and build steps](https://github.com/erkamyaman/rust-anything/tree/main/demo/real-world/prettier-rs) are on GitHub, next to the scripts that rebuild the recordings.

### Why did you port it?

To find out where our own tool breaks. The port led to fixes in how Rust Anything reads deep data, names recorded cases and falls back to the original. The [full write-up](https://github.com/erkamyaman/rust-anything/blob/main/docs/real-world.md#prettier) has every number.

Next: [Rewrite in Rust guide](/docs/migrate/rewrite-in-rust) · [json-server in Rust](/docs/real-world/json-server) · [All real-world ports](/docs/real-world/overview)
