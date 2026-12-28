---
title: 安装 Rust Anything
description: 从 crates.io、npm、Homebrew、Scoop、.deb 包、Nix 或发布的二进制文件安装 rust-anything，以及每种语言所需的运行时。
---

# 安装

## 桌面应用

[![适用于 Apple Silicon 的 Rustify](/brand/rustify-mac.svg){width=197 height=28}](/docs/guides/rustify)

[打开 Rustify 指南](/docs/guides/rustify)，用 Rustify 0.4.1 移植一个函数、CLI 或 HTTP 服务端，或者评估是否值得用 Rust。Rustify 目前运行在 Apple Silicon Mac 上。Windows 和 Linux 版本已在计划中。

## 从 crates.io、npm 或发布文件安装

::: tabs
== cargo
```sh
cargo install rust-anything
rust-anything setup
```
== npm
```sh
npm install -g rust-anything
rust-anything setup
```
:::

npm 安装的是同一个二进制文件，方便 JavaScript 项目使用。

macOS、Linux 和 Windows 的文件，见下面的[下载与校验和](#release-evidence)。在 Claude Code 中，你也可以安装插件（MCP 服务器和技能要求 CLI 位于 `PATH` 中）。

```text
/plugin marketplace add erkamyaman/rust-anything
/plugin install rust-anything@rust-anything
```

## 下载与校验和 {#release-evidence}

以下内容为英文，随每个版本更新。下载后请用文件的完整 SHA-256 与校验和文件比对，表中的前缀仅供识别。

<!-- include: docs/install.md#release-evidence -->

## 包管理器

```sh
brew install erkamyaman/tap/rust-anything                              # Homebrew（macOS、Linux）
scoop bucket add erkamyaman https://github.com/erkamyaman/scoop-bucket  # Scoop（Windows）
scoop install erkamyaman/rust-anything
nix run github:erkamyaman/rust-anything -- --version                    # Nix，只运行一次
nix profile install github:erkamyaman/rust-anything                     # Nix，安装到 PATH
```

Homebrew 和 Scoop 安装的是 GitHub release 中的预编译二进制文件。Nix 则用 nixpkgs-unstable 中的 Rust 工具链从源码构建。

在 Debian 和 Ubuntu 上，先从上面的表格中下载对应架构的 `.deb`，然后运行

```sh
sudo apt install ./rust-anything_*_amd64.deb   # 或 ./rust-anything_*_arm64.deb
```

目前还没有 apt 仓库，所以 `apt upgrade` 不会更新它；请用同样的方法安装下一个版本的 `.deb`。

## 从源码安装

要用本地检出的代码构建 CLI，请在仓库根目录运行：

```sh
cargo install --path .
```

插件会从 `PATH` 中启动 `rust-anything mcp`。如果云端环境里没有这个二进制文件，请在该环境的初始化脚本中加上安装命令。npm 包自带 macOS（arm64、x64）、使用 glibc 的 Linux（arm64、x64）和 Windows x64 的预编译二进制文件。从 6.4.1 开始，还提供使用 musl 的 Linux（arm64、x64，包括 Alpine）的二进制文件：npm 包中就有，GitHub 上也有静态的 `x86_64-unknown-linux-musl` 和 `aarch64-unknown-linux-musl` tar 包。它们可以在 glibc 太旧、运行不了 glibc 版的系统上运行，但 musl 版生成的 `package` 产物不含本机的原生构建，还会跳过 anneal 检查，所以只要 glibc 版能运行，就优先用 glibc 版。在 musl 系统上，启动器会选用 musl 二进制文件；如果系统的 glibc 太旧，运行不了 glibc 版，设置 `RUST_ANYTHING_LIBC=musl` 也可以使用它。在 musl 系统上使用 6.4.0 或更早的版本时，以及在其他任何平台上，请用 `cargo install rust-anything`。在 Windows 上，插件无法启动 npm 的 `.cmd` 启动脚本，请改用 Scoop 或 Cargo。

`record`、`diff` 和 `bench` 会在原实现自己的运行时中运行它：TS 需要 Node 22.6+（直接运行 `.ts` 源码，在 22.6 到 22.17 上会加上 `--experimental-strip-types`），Python 和 C（ctypes）需要 Python 3.9+，Go 需要 1.22+，Ruby 需要 3+，Java 需要 JDK 17+（`javac` 和 `java`），Kotlin 需要 `kotlinc`，PHP 需要 8+ 和 FFI 扩展，C# 需要 .NET SDK（`dotnet`），PowerShell 需要 7.4+（`pwsh`），Swift 需要 5.9+（`swiftc`，来自 Xcode 或 Swift 工具链）。如果 Node 拒绝在 `NODE_OPTIONS` 中使用 `--cpu-prof`（22.14 就是这样），`profile` 会把它作为参数传给 `node` 命令；如果隔着 `npx` 或 `npm run` 这样的包装命令，则需要一个允许在那里使用它的 Node（24 允许）。C 还需要 C 编译器。wasm 桥接层还需要 `rustup target add wasm32-unknown-unknown` 和 `cargo install wasm-bindgen-cli --version <the crate's wasm-bindgen version> --locked`；`build` 会给出确切的版本号。

## Windows

原生 Windows CI 使用 `x86_64-pc-windows-msvc` Rust target。请安装稳定版 MSVC 工具链，以及带有 **Desktop development with C++** 工作负载的 Visual Studio Build Tools；C 桥接层和原生 Rust 扩展需要其中的 C 编译器和链接器。再安装你要迁移的源语言的运行时。Python 的命令名可能是 `python3` 或 `python`，rust-anything 两者都能识别。CI 不测试 GNU Windows target。C 单元只能在 Linux 或 macOS 上运行 record 和 diff（在 Windows 上请用 WSL）：C 驱动会在 fork 出的进程中运行每条用例，而 Windows 没有 fork。

在 Developer PowerShell 提示符下运行原生桥接层的集成测试：

```powershell
rustup default stable-x86_64-pc-windows-msvc
cargo test --locked --test native -- --nocapture
```

这组测试会构建并加载真实的、基于 DLL 的 Node 和 Python 扩展，以及 `PATH` 中每种运行时所支持的原生桥接层。缺少的可选运行时会报告为已跳过；Cargo、当前使用的 Rust 标准库和 MSVC 链接器则是必需的。如果 Cargo 报告找不到 `std`，请先运行 `rustup target remove x86_64-pc-windows-msvc`，再运行 `rustup target add x86_64-pc-windows-msvc`，重新安装当前的 target。如果链接失败，请在 Visual Studio Developer PowerShell 中运行，并确认 `where.exe link` 能找到 MSVC 链接器。测试使用临时文件夹，其中包括带空格和 Unicode 字符的路径，并在成功运行之后删除生成的产物。

## 更新或卸载

```sh
cargo install rust-anything                                    # 更新（Cargo）
npm install -g rust-anything@latest                            # 更新（npm）
brew upgrade rust-anything                                     # 更新（Homebrew）
scoop update rust-anything                                     # 更新（Scoop）
rust-anything setup                                            # 刷新智能体配置
rust-anything setup --remove && cargo uninstall rust-anything  # 卸载（Cargo）
rust-anything setup --remove && npm uninstall -g rust-anything # 卸载（npm）
rust-anything setup --remove && brew uninstall rust-anything   # 卸载（Homebrew）
rust-anything setup --remove && scoop uninstall rust-anything  # 卸载（Scoop）
rust-anything setup --remove && sudo apt remove rust-anything  # 卸载（.deb）
```

`setup --remove` 只会移除 rust-anything 写入的条目；它保存的备份（`<file>.rust-anything.bak`）会一直保留，直到你手动删除。
