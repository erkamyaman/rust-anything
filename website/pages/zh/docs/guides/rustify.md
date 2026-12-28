---
title: Rustify
description: "在 Apple Silicon 上把函数、CLI 或 HTTP 服务端移植到 Rust，并回放录制用例。"
---

# Rustify

[![适用于 Apple Silicon 的 Rustify](/brand/rustify-mac.svg){width=197 height=28}](https://github.com/erkamyaman/rustify/releases/tag/v0.4.1)

Rustify 把 Rust Anything 带到 Mac 桌面。选择一个 Git 项目和一条命令，你可以先准备一个任务供审阅，也可以让编程工具在项目副本中编写 Rust。

## 迁移整个应用

[Rustify 0.4.1](https://github.com/erkamyaman/rustify/releases/tag/v0.4.1) 除了 Function（函数）模式，还支持迁移整个 CLI 和 HTTP 服务端。

![Rustify 显示 11 条一致的 CLI 用例，以及尚未覆盖的部分](/brand/rustify-cli-light.png){width=1180 height=806}

截图使用的是示例数据。[观看另一次 12 条用例的 CLI 回放](/brand/rustify-cli.gif)，其中使用了确定性的本地适配器，播放节奏经过剪辑。

1. 选择 **Whole CLI app**（整个 CLI 应用）或 **HTTP server**（HTTP 服务端），再选择一个你信任的 Git 项目。Rustify 会克隆最新的提交。请确认命令在全新克隆中无需安装步骤就能运行。
2. 输入入口点，例如 `python3 main.py` 或 `python3 server.py`。HTTP 服务端必须监听环境变量 `PORT` 指定的端口。
3. 可选：填写一个已提交文件的路径，例如 `cases.jsonl`，路径相对于项目根目录。在其中加入正常操作和失败情况的示例。没有示例时，覆盖范围可能只有一次调用。
4. 选择编程工具，批准命令，然后点击 **Migrate app and replay**（迁移应用并回放）。**Task only**（仅任务）会在完成录制并写好计划和任务之后停止。
5. 点击 **Open run folder**（打开运行文件夹）。在集成任何内容之前，请先检查 `work/rust-port`、带编号的回放文件夹和报告。

如果 CLI 或 HTTP 服务端的输出格式允许变化，请勾选 **Compare JSON by value**（按值比较 JSON）。例如，`{"a":1,"b":2}` 和 `{"b":2, "a":1}` 视为一致。值发生变化或数组顺序改变仍然算失败。Rustify 在录制时使用 Rust Anything 的 `--normalize key-order`，并在每次回放时沿用录制时的规则。其他文本仍按常规方式检查。如果格式很重要，就不要勾选。切换项目或模式会清除这个选项。

如果想亲自查看首次出现的构建失败或回放不一致，请勾选 **Stop after one attempt**（尝试一次后停止）。Rustify 只调用一次编程工具，并跳过自动修复。构建成功后仍会执行回放。这项设置在当前会话中对 CLI 和 HTTP 移植生效。

对于 CLI，在用例文件中每行写一个对象。

```jsonl
{"name":"two-words","args":["hello","world"]}
{"name":"empty","args":[],"stdin":""}
```

如果两条 CLI 输入的参数、stdin、环境变量和文件都相同，只改名称不会增加用例。Rustify 会显示录制器略去了多少条重复输入。打开 `record.json` 可以查看它们与哪些用例重复。

对于服务端，使用请求用例。

```jsonl
{"name":"health","method":"GET","path":"/health"}
{"name":"missing","method":"GET","path":"/missing"}
```

Rustify 会先用原实现核对录制结果，再把应用放在单独的检出目录中交给你的工具。工具从 stdin 读取提示词，并在 `rust-port` 下创建一个名为 `rustify-app` 的 Cargo 二进制。Rustify 以 release 模式构建它，并在一个放有该二进制和用例的全新文件夹中回放录制用例。它可以把构建错误或回放差异发回给工具，最多修复两次。详情见 `record.json`、`baseline.json`、`run.log` 和每次回放的 `result.json`。

结果一致只涵盖一个入口点的录制用例。请审阅代码，留意缺失的功能、运行时依赖和副作用。数据库、外部服务、静态资源和其他入口点需要单独测试。GUI 自动化和自动替换原应用不在这个流程的范围内。

请使用可随时丢弃的数据。克隆不是安全沙箱。原命令会反复运行，生成的代码、依赖和构建脚本都以你的权限运行。编程工具可能会把源码、命令参数和回放差异发送给它的服务商。不要让凭据和生产数据出现在运行中。

## 评估项目 {#assess-a-project}

![Rustify 显示一个示例 Python 项目的 Pro 评估结果](/brand/rustify-assess-light.png){width=1180 height=1240}

[观看评估演示](/brand/rustify-assess.gif)，其中使用的是示例数据。

1. 打开 **Assess**（评估，⌘5），选择一个你信任的项目文件夹。
2. 输入能反映真实工作负载的命令，例如 `python3 bench.py`，以及目标加速比，例如 1.3。
3. 选择 **Hot functions**（热点函数）、**Whole CLI app** 或 **HTTP server**，然后点击 **Measure**（测量）。Rustify 会用 `rust-anything profile` 运行一次工作负载，列出每个可移植函数占整次运行的比例和它的上限：假如这个函数完全不花时间，整次运行最多能快多少。对于整个应用，它还会统计 Git 跟踪的源文件数和行数，并测量运行时自身的启动时间和峰值内存。
4. 如果有 [Pro](/pro#worth-it) 密钥，点击 **Score with Pro**（用 Pro 评分），即可得到结论、切合实际的加速范围和每个方案的 token 成本。**Show what is sent**（显示发送内容）会先把请求打印出来：其中只有引用编号（ref）、数字和公开的包名。
5. 点击 **Copy report**（复制报告），保存带有真实函数名的结果。

没有 Pro 的话，可以在终端中运行 `rust-anything worth-it . -- <workload>`，得到[免费的答案](/docs/concepts/worth-it)。

### Rustify 与 Pro

- **免费：** 测量、上限、移植、录制和回放全部在本地运行，不需要密钥。
- **有密钥时：** 把密钥粘贴到 Assess 页面的 **Pro key**（Pro 密钥）中，然后点击 **Save key**（保存密钥）。Rustify 会把它保存在你的设置文件夹中（Mac 上是 `~/Library/Application Support/rustify/pro-key`），只有你能读取。**Forget key**（移除密钥）会删除它。
- **哪些内容会离开你的电脑：** 只有在你点击 **Score with Pro** 时，Rustify 才会把密钥和一个包含引用编号（u1、d1……）、数字和公开包名的请求发送到 `mcp.rustanything.ai`。**Show what is sent** 会先把请求打印出来。
- **编程工具：** 如果你已经在 Claude Code 或 Codex 的用户级配置中添加了 Pro 服务器（[Pro 设置](/pro/setup)），Rustify 为移植启动的工具也可以使用它。

## 源语言

在 Function 模式下，Rustify 根据你输入的命令识别源语言。运行项目之前，请先安装对应的运行时。

| 源语言 | 验证之后 |
| --- | --- |
| Python、JavaScript、TypeScript | 如果移植版通过检查，并且运行速度至少与原实现一样快，Rust Anything 可以在副本中启用它。 |
| Go、Java、Ruby | 运行在验证后停止。请按照报告试用影子模块。 |

## 桌面平台

Rustify 目前支持 **Apple Silicon 上的 macOS**。Windows 和 Linux 版本在计划中。Rust Anything CLI 单独提供。

## 在 Mac 上安装

[下载适用于 Apple Silicon 的 Rustify 0.4.1](https://github.com/erkamyaman/rustify/releases/download/v0.4.1/Rustify-0.4.1-macOS-arm64.zip)。用 [SHA256SUMS](https://github.com/erkamyaman/rustify/releases/download/v0.4.1/SHA256SUMS) 核对 zip 文件，解压后把 Rustify.app 移到“应用程序”文件夹。

**Rustify 0.4.1 使用 ad hoc 签名。** 它没有 Apple Developer ID 签名，也没有经过公证。macOS 可能会阻止它运行。如果你需要经过公证的构建，请等待后续版本。

应用内置 Rust Anything 6.4.0，包含 `worth-it` 命令。请安装 Git、Rust（含 Cargo、Clippy 和 rustfmt），以及项目所需的运行时。要运行下面的示例，先装好 Python 3 即可。

## 试着移植一个函数

在 Rustify 源码文件夹中，创建一个很小的独立 Git 项目。

```sh
cp -R demo rustify-example
cd rustify-example
git init
git add main.py calc.py
git commit -m "Add score workload"
```

1. 把 rustify-example 文件夹拖进 Rustify。确认工作负载显示为 `python3 main.py`。函数留空，由 Rustify 自动选择。
2. 选择 **Task only**，检查命令，并确认你信任这个项目。点击 **Prepare Rust task**（准备 Rust 任务）。阅读运行文件夹中生成的 TASK.md。
3. 要试着移植，请选择已配置好的 Claude Code、Codex 或 OpenCode CLI。也可以选择 **Local adapter**（本地适配器），输入 PATH 中的一个可执行文件名。它必须从标准输入接收任务，并写出 src/port.rs。不要在工作负载和适配器名称中写入机密信息。
4. 确认工具，然后点击 **Port and check**（移植并检查）。运行期间请保持 Rustify 打开。每次运行都会在新的副本中从最新的提交开始。

### 用 CLI 回放一个 TypeScript 函数

需要 [Rust Anything 6.4.0](https://github.com/erkamyaman/rust-anything/releases/tag/v6.4.0)、Node.js 24（含 npm）、Rust 1.97 或更高版本（含 Cargo），以及所在平台的 C 构建工具。不需要桌面应用、模型账号或编程智能体。首次运行可能会下载构建依赖。

在全新克隆的 Rustify 仓库中，为 [TypeScript 示例](https://github.com/erkamyaman/rustify/blob/main/examples/typescript/score.ts)生成桥接层，并且只录制它的三条[显式输入](https://github.com/erkamyaman/rustify/blob/main/examples/typescript/cases.jsonl)：

```sh
cd examples/typescript
rust-anything bridge . score.ts --kind napi --out ../../target/typescript-score
rust-anything record ../../target/typescript-score --count 0 --inputs cases.jsonl
```

可选参数 `bump` 省略时默认为 `2`，但也可以传入 `0` 来覆盖它。三次调用依次返回 `7`、`8` 和 `5`。用[示例移植版](https://github.com/erkamyaman/rustify/blob/main/examples/typescript/port.rs)覆盖 `../../target/typescript-score/src/port.rs`（macOS/Linux 上用 `cp`，PowerShell 中用 `Copy-Item`），然后构建并回放：

```sh
rust-anything build ../../target/typescript-score
rust-anything diff ../../target/typescript-score
```

回放以退出码 `0` 结束，并报告 `3/3 cases match`。想看看失败的样子，请在**生成的 crate** 的 `src/port.rs` 中把 `unwrap_or(2.0)` 改成 `unwrap_or(3.0)`，然后重新运行这两条命令。回放会以退出码 `1` 结束，并报告 `2/3 cases match`：`score(5)` 期望 `7`，实际得到 `8`。恢复 `unwrap_or(2.0)` 并重新构建，回放就会再次通过。这个示例只验证这三次调用，不会把原来的 TypeScript 切换到 Rust。

## 选择交接方式

选择 DeepSeek 会准备一个供你手动分享的任务，不会向 DeepSeek 发送任何请求。使用 Gemini 或 Antigravity 时，请选择 Task only。分享之前，请先阅读任务，并删除其中的私密内容。

在 **Settings → Display → Appearance**（设置 → 显示 → 外观）中，可以跟随系统主题，也可以选择 Light（浅色）或 Dark（深色）。Rustify 会把这个选择保存在这台 Mac 上。

打开 **Settings → Display**，可以选择 Mona Sans、System sans（系统无衬线字体）或 IBM Plex Mono，以及 14、16、18、20 或 24 px 的基础字号。更改立即生效。Rustify 会把字体和字号保存到用户配置目录下的 `rustify/display.json`。命令和日志仍使用等宽字体，并随所选字号缩放。**Reset font**（重置字体）会恢复为 16 px 的 Mona Sans。

你还可以在本次会话中显示或隐藏流程阶段和实时日志。工具列表会检查 PATH 中是否有对应的文件，但不验证登录状态，也不运行命令。

## 解读函数的运行结果

**Verified and enabled in the copy**（已验证并在副本中启用）表示移植版通过了录制用例和那次运行的检查。把改动带入你的项目之前，请先审阅。结果一致只涵盖测试过的输入。

**Replay mismatch**（回放不一致）表示至少有一个结果不同。如果整个应用的迁移结束时，回放没有全部通过，运行报告会给出第一条失败用例的名称及其期望值和实际值（截断到 300 个字符）；输入默认隐藏，按下 Show input（显示输入）后才会显示。修改实现之前，请先检查导致失败的输入。如果每次调用都一致但移植版更慢，Rust Anything 不会启用移植版。可以尝试更大的工作单元，以降低跨越语言边界的开销。

用 **Copy report** 保存结果，或者用 **Copy summary**（复制摘要）只分享阶段、用例数和测得的速度，不含路径或日志文本。在 macOS 上，副本和日志位于 `~/Library/Application Support/Rustify RA/ports`。分享日志之前，请检查其中是否有敏感信息。用完后请删除旧副本。

## 可以运行什么

只打开你信任的源码项目。工作负载和你选择的工具以你的权限运行。它们可以读取副本之外的文件。你的智能体可能会把代码发送给服务商，并产生费用。Task only 仍然会执行工作负载。

副本不包含未提交的改动和未跟踪的依赖，子模块也不会初始化。如果命令失败，请先确认它在全新克隆中能运行。请直接填写命令和参数。不支持 shell 管道和重定向。
