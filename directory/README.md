# Rust Anything

Move an app to Rust one piece at a time, and check every piece against the original.

The plugin teaches Claude the Rust Anything workflow. Claude measures which function is slow, records what the original returns, writes the Rust version and compares both on every recorded input. A port counts as done only when `rust-anything gate` passes.

It works with TypeScript, JavaScript, Python, Go, Ruby, Java, Kotlin, C, PHP, C#, PowerShell and Swift.

## What you need

- The free command line tool, which you install yourself: `npm install -g rust-anything` or `cargo install rust-anything`. The plugin never installs it for you.
- Rust, from [rustup.rs](https://rustup.rs), to build the ports
- Whatever your app already needs to run, for example Node or Python

## Try it

Ask Claude one of these:

- "Is Rust worth it for this project? Check it with rust-anything."
- "Find the slowest function in this project and move it to Rust with rust-anything."
- "Port this command line tool to Rust and prove that it behaves the same."

If Rust would not help, the answer is to keep the original.

## Your code and data

The plugin contains instructions only: no server, no hooks, no scripts. The tool runs on your computer, needs no account and collects no telemetry. Recorded inputs are saved in your repository, so read them before you commit. More in the [privacy notes](https://github.com/erkamyaman/rust-anything/blob/main/docs/privacy.md).

## Help

[Quick start](https://rustanything.ai/docs/introduction/quick-start) · [Source code](https://github.com/erkamyaman/rust-anything) · [Report a problem](https://github.com/erkamyaman/rust-anything/issues) · hello@rustanything.ai

MIT license.
