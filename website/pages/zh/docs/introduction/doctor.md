---
title: 环境诊断
description: rust-anything doctor 检查语言运行时、智能体配置和 MCP 服务器，并给出修复每个问题的命令。
---

# 环境诊断

```sh
rust-anything doctor
rust-anything doctor --json
```

`doctor` 会检查语言运行时、智能体配置和 MCP 服务器，并打印修复每个问题的命令。缺少必需的组件时，它以状态码 1 退出，最后一行会列出未通过的必需检查。`--json` 把同样的结论写在 `"ok"` 中，与 `"checks"` 并列。

当某一步因为运行时、智能体配置或 MCP 服务器缺失或过旧而失败时，请运行它。工作流技能也会让智能体这样做。

必需的组件：cargo 1.97+，以及 rustfmt 和 clippy；macOS 和 Linux 上的 C 链接器 `cc`（cargo 的每次构建都用它来链接）；MCP 服务器；在这台机器上找到的每个智能体的配置。没有 rustup 时（Rust 由 Homebrew 或发行版安装），rustfmt、clippy 和 wasm 的修复提示会说明该安装什么，而不是给出 `rustup` 命令。

## 每种语言需要什么

`record`、`diff` 和 `bench` 会在原实现自己的运行时中运行它：TS 需要 Node 22.6+（直接运行 `.ts` 源码，在 22.6 到 22.17 上会加上 `--experimental-strip-types`），Python 和 C（ctypes）需要 Python 3.9+，Go 需要 1.22+，Ruby 需要 3+，Java 需要 JDK 17+（`javac` 和 `java`），Kotlin 需要 `kotlinc`，PHP 需要 8+ 和 FFI 扩展，C# 需要 .NET SDK（`dotnet`），PowerShell 需要 7.4+（`pwsh`），Swift 需要 5.9+（`swiftc`，来自 Xcode 或 Swift 工具链）。如果 Node 拒绝在 `NODE_OPTIONS` 中使用 `--cpu-prof`（22.14 就是这样），`profile` 会把它作为参数传给 `node` 命令；如果隔着 `npx` 或 `npm run` 这样的包装命令，则需要一个允许在那里使用它的 Node（24 允许）。C 还需要 C 编译器。wasm 桥接层还需要 `rustup target add wasm32-unknown-unknown` 和 `cargo install wasm-bindgen-cli --version <the crate's wasm-bindgen version> --locked`；`build` 会给出确切的版本号。

## 可选检查

这些检查不会让 `doctor` 以状态码 1 退出；有问题时，会显示为 `warn`、`missing` 或 `unknown`，并附上修复方法。

- `mcp on PATH`：`rust-anything` 是否在 PATH 中，以及它是不是正在运行 `doctor` 的那个二进制文件。如果 MCP 配置按名称启动 `rust-anything mcp`（Claude Code 插件的配置就是这样），PATH 中没有它就无法启动服务器。在云端环境中，可以让初始化脚本运行 `cargo install rust-anything`。
- `node for this project`：PATH 中的第一个 `node`，也就是 `record`、`diff`、`gate` 和 `bench` 启动的那个，是否符合当前文件夹或上级文件夹在 `engines.node`（`package.json`）、`.nvmrc`、`.node-version` 或 `mise.toml` 中的要求。
- `test environment`：哪些情况会让 rust-anything 自己的测试失败或跳过：以 root 身份运行，设置了 `JAVA_TOOL_OPTIONS`、`_JAVA_OPTIONS` 或 `JDK_JAVA_OPTIONS`，以及在 Linux 上使用 `C` 或 `POSIX` 区域设置（locale）。
- `jfr`：对 Java 运行 `profile` 时，用来读取 JFR 记录的 JDK 工具。在 macOS 上，如果它不在 PATH 中，`profile` 会使用 `/usr/libexec/java_home` 所指的 JDK 中的那一个。
- `claude CLI` 和 `codex CLI`：`go --agent claude` 和 `go --agent codex` 所启动的智能体，在 PATH 中查找。
- `ps, kill`（Linux）：`record --http` 用它们来停止服务端及其子进程（`procps`）。
- 各运行时那几行下面的检查：在 Linux 上，`ruby` 还需要 Ruby 的头文件和 libclang（`ruby-dev`、`libclang-dev`）；`wasm-bindgen` 必须与当前文件夹的 `Cargo.lock` 所锁定的版本一致；在 Linux 上，如果 cgo 会去找 `gcc`，而系统中只有 `cc`，`go` 会给出警告；设置了 `RUBY` 和 `SWIFTC` 时，`ruby` 和 `swiftc` 会检查它们所指的程序，`python3` 对 `RUST_ANYTHING_PYTHON` 也是如此。

## 面向贡献者

`cargo run -- doctor` 会列出你已安装的运行时、它们的版本，以及安装或更新每一项的命令。见[参与贡献](/docs/project/contributing)。
