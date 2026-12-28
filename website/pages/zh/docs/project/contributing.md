---
title: 参与贡献
description: 开发环境搭建、测试放在哪里、如何添加 crate 映射或新语言，以及如何分享真实的移植案例。
---

# 参与贡献

感谢你的帮助。欢迎提交 bug 报告、修复、新语言支持以及真实移植案例的总结，
修复 bug 的 Pull Request 无需事先询问即可直接提交。

## 开始之前

- **bug：** 提交一个 [issue](https://github.com/erkamyaman/rust-anything/issues/new/choose)，附上
  你运行的命令、它的输出、你的平台以及 rust-anything 版本
  （`rust-anything --version`）。一个很小的复现项目最有帮助。
- **较大的改动**（新语言、新命令、改变单元或录制结果的定义）：
  请先提一个 issue，以便在你动手之前就整体方案达成一致。过往决策背后的原因
  见 [DECISIONS.md](https://github.com/erkamyaman/rust-anything/blob/main/DECISIONS.md)。
- **安全问题：** 不要提交公开 issue；见 [SECURITY.md](https://github.com/erkamyaman/rust-anything/blob/main/SECURITY.md)。

## 环境搭建

你需要 Rust（stable，1.97 或更新版本）。测试还会运行各部分所处理的语言，
缺少对应运行时的部分会被跳过，所以请安装你要改动的部分所需的运行时：

| 用途 | 安装 |
| --- | --- |
| TypeScript/JavaScript | Node 24（除 `profile` 外，22.6+ 也可以） |
| Python | Python 3.9+ |
| C | C 编译器（`cc`）和 Python 3.9+（录制器通过 ctypes 调用编译出的库） |
| Go | Go 1.22+ |
| Ruby | Ruby 3.x |
| Java | JDK（17+） |
| Kotlin | Kotlin 编译器（`kotlinc`）和 JDK 17+ |
| PHP | PHP 8 |
| C# | .NET SDK |
| PowerShell | PowerShell 7.4+（`pwsh`） |
| Swift | Xcode 或 Swift 5.9+ 工具链（`swiftc`） |
| wasm 桥接层 | `rustup target add wasm32-unknown-unknown` 以及对应版本的 `wasm-bindgen-cli` |

```sh
git clone https://github.com/erkamyaman/rust-anything
cd rust-anything
git config core.hooksPath .githooks
cargo test
```

如果使用 [mise](https://mise.jdx.dev)，`mise install` 会安装与 CI 相同版本的 Rust、Node、Python、Go、Ruby 和 Java，并安装 `hk.pkl` 中的 [hk](https://hk.jdx.dev) 钩子（上面那个钩子的密钥检查，再加上每次提交前的 `cargo fmt` 和 `cargo clippy`）。用它代替 `core.hooksPath` 那一行。

`cargo run -- doctor` 会列出你已安装的运行时、它们的版本，以及安装或更新每一项的
命令。如果希望缺少运行时的测试直接失败而不是跳过（CI 就是这样做的），请在 `RUST_ANYTHING_REQUIRE` 中列出它，例如
`RUST_ANYTHING_REQUIRE=node,python3,go,ruby,java cargo test`。

该钩子会运行 `scripts/check-secrets.sh`，拒绝你提交的内容中出现密钥、令牌和个人主目录
路径。CI 会对每个文件运行它。

## 快速迭代

完整的 `cargo test` 会构建并运行每种语言的测试套件：在 4 核容器中大约需要 20 分钟。在开发过程中，或者你正在做的移植需要先在 rust-anything 中修复问题时：

- **使用 debug 构建。** 先运行 `cargo build`，再运行 `target/debug/rust-anything`（或 `cargo run -- <command>`）。生成的胶水代码、驱动和模板都编译在这个二进制中，所以用真实的移植来检验修复时，debug 构建与 release 构建同样有效，构建时间却只有后者的一小部分。无论用哪一种，移植版自己的 crate 都以 `--release` 构建。
- **只测试一个部分。** `scripts/test-area.sh <area>` 运行某个部分的测试套件（`ts`、`python`、`record`、`gate`、`app`、`docs`……；不指定部分时会把它们列出来），`cargo test --lib <module>::` 运行某个模块的单元测试。提交 Pull Request 之前，请完整运行一次 `cargo test`。
- **分清哪些失败是机器造成的。** 以下测试会因为与你的改动无关的原因而失败或跳过：
  - 以 root 身份运行（容器中）：三个需要只读文件来拒绝写入的测试会跳过，并说明原因。
  - 设置了 `JAVA_TOOL_OPTIONS` 或 `_JAVA_OPTIONS`（Claude Code 的云端容器会设置它们）：`java_cli_records_and_replays` 和 `java_cli_lifts_to_pure_rust` 会失败，因为 JVM 的 “Picked up ...” 这一行会被录制为程序的 stderr。请取消设置这两个变量。
  - POSIX locale（`LANG` 未设置或为 `C`）：`java_cli_lifts_to_pure_rust` 同样会失败，因为 JVM 会把 `héllo` 读成 6 个字符。请用 `LANG=C.UTF-8` 运行。
  - 缺少运行时：对应的测试会跳过，并在日志中说明，除非 `RUST_ANYTHING_REQUIRE` 中写明了它。
  - 机器负载过高：Java CLI 测试可能超时，单独运行时会通过。

  如果某个失败看起来与你的改动无关，请先在基准提交上运行同一个测试（使用单独的 worktree），再考虑是否为它做任何修改。`docs/STATUS.md`（“Where the tests run”）说明了 CI 覆盖哪些内容。

## 进行修改

- **每个修复都要附带一个没有该修复就会失败的测试。** 先在旧代码上运行一次该测试，
  确认它确实会失败。
- **测试放在哪里：**
  - `tests/analyze.rs`：语言检测、单元、风险、依赖、`--whole-app`，以及文件夹中的源码缺失或被忽略规则排除时的警告。
  - `tests/loop.rs`：各语言的 bridge、record、diff 和 shadow，用替身代替真实构建。
  - `tests/native.rs`：真实构建的桥接层，然后加载并回放。
  - `tests/app.rs` 和 `tests/http.rs`：整个应用的录制、回放、前门和收口，覆盖 CLI 和
    服务端。
  - `tests/library.rs`：整个程序库的移植。
  - `tests/tools.rs`：MCP 工具与 CLI 提供相同的选项，并且 `docs/tools.md` 与工具列表一致。
  - `tests/cli_help.rs`：`website/content/cli-help.json`（网站的 CLI 参考）与每条命令的 `--help` 一致。`UPDATE_CLI_HELP=1 cargo test --test cli_help` 会重写它。
  - `tests/types_doc.rs`：`docs/types.md` 的每一行都与类型映射给出的结果一致。修改映射时，请同时更新那里的表格。
  - `tests/skill.rs`：技能中提到的每条命令都存在于 CLI 中，并且英文版指南写明了 `tests/` 中的每个文件。
  - 单元测试放在代码旁边。

  这里只列出常用的几个。其余测试文件各自的用途，见英文版 [CONTRIBUTING.md](https://github.com/erkamyaman/rust-anything/blob/main/CONTRIBUTING.md#make-the-change) 中的完整清单。
- **测试夹具**是 `tests/fixtures/` 下的小型应用。CLI 和 HTTP 测试夹具在每种语言中实现相同的
  命令和路由（`tcli upper|len|div|words|copy|now`、`/hello`、`/upper`、
  `/div/{a}/{b}`、`/now`），所以新增的测试夹具在行为上要与其他的保持一致。
- **生成的代码**（rust-anything 写出的桥接层、驱动和前门）也必须通过
  `clippy -D warnings`，因为 `gate` 会在用户的 crate 上运行它。
- **风格：** 与周围的代码保持一致。注释只写代码本身表达不出来的内容，
  修改的理由请写在 Pull Request 中。

## 添加 crate 映射 {#add-a-crate-mapping}

`analyze` 根据 `src/crates.toml` 为代码导入的每个库给出对应的 Rust crate。要添加
一个映射，请在对应语言下追加一项：`names`（精确的包名）或 `prefixes`（名称的开头，
用于 Java 和 C#）、`crates`、`fit`（`good`、`partial` 或 `none`），以及在匹配度
需要解释时加一个 `note`。第一个匹配的条目生效，所以请把具体的条目放在宽泛的前缀之前。不在
映射表中的库会报告为 `unknown`；永远不要猜测 crate。

如果 crate 对某个输入的结果与原来的库不同，请在 `note` 中说明，并附上一个你在两边都运行过的输入。`demo/fixtures/ts-ignore-rs` 就是处理这类差异的移植示例：它的 `inputs.jsonl` 保存了这些输入，`tests/ts_ignore.rs` 则检查缺少该修复的移植版会失败。

## 添加一种语言

PHP 和 C# 是在两个提交中加入的，值得先读一读：
[e8ac243](https://github.com/erkamyaman/rust-anything/commit/e8ac243)（PHP）和
[caea59a](https://github.com/erkamyaman/rust-anything/commit/caea59a)（C#）。新语言
也以同样的方式开始：

1. `src/lang/<name>.rs` 中的插件：发现、扫描（导入和风险）、解析和导出项，
   以及它的库对应的 crate，作为 `[[<name>]]` 条目写入 `src/crates.toml`。
2. `src/lang/mod.rs` 中的检测和分发。
3. `src/whole_app.rs` 中的整应用支持：入口点、服务端、声明的依赖。
4. CLI 和 HTTP 测试夹具、一个程序库测试夹具，以及 `tests/analyze.rs`、`tests/app.rs`
   和 `tests/http.rs` 中的测试。
5. 在桥接层实现之前，`bridge` 会拒绝该语言的单元，并给出明确的提示。

## 翻译 README

欢迎翻译，译文由社区维护。请先在 [#425](https://github.com/erkamyaman/rust-anything/issues/425) 中说明你要翻译哪种语言，以免两个人做同一份。新的译文：

1. 放在 `docs/README_<CODE>.md` 中（例如 `docs/README_PT.md`）；根目录的 `README.md` 保持
   英文，永远不会被重命名或替换。
2. 使用从 `docs/` 出发有效的路径：`assets/logo.png`、`../LICENSE-MIT`、`../README.md`。
3. 以与其他译文相同的语言行开头，其中自己的语言用纯文本表示，后面跟一句说明：译文由社区维护，可能落后于英文
   README（从 `docs/README_DE.md` 复制并翻译）。
4. 放在语言行的**末尾**，`README.md` 和每份译文中都是如此。语言行始终以 English、Türkçe、Українська 开头；已列出语言的顺序不变。

## 来自其他项目的想法

`.github/upstreams.json` 列出了 rust-anything 重新实现过其想法的项目，每个都写明了当时读到的提交。每周一，`upstream` 工作流会把每个项目与它的最新提交比较；如果有变化，就新建或更新一个标题为 `Upstream changed: <repo>` 的 issue：先列出新功能、修复和其他改动（最多 60 条），再给出重构、测试、文档和杂务提交的数量（`sh scripts/upstream.sh` 会打印同样的内容，但不会新建任何 issue）。目前它关注 everystate 和 REA。请把适用的内容带过来，然后把 `commit` 设为 issue 中写明的那个提交。如果某个改动重新实现了另一个项目的想法，请添加一个条目。

## 提交 Pull Request

推送之前：

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

- 说明哪里出了问题、如何复现，以及这个改动如何修复它。
- 关联 issue（`Fixes #123`）。
- 注明你没能测试的内容（其他操作系统、你没有的运行时）。
- 只包含一个改动：两个修复分成两个 Pull Request 更容易评审。

CI 在 Ubuntu、macOS 和 Windows 上运行。Ubuntu 的 `check` 任务装有 Node 和 cargo（`RUST_ANYTHING_REQUIRE=node,cargo`）；macOS 还要求 Python、Go、Ruby、Java、`cc`、`pwsh`、`swiftc`、PHP、.NET 和 Kotlin，并为演示的门禁安装 wasm-bindgen CLI。Windows 只运行 `cargo test --lib app::tests::shell_words`，`analyze`、`diff_missing_folder` 和 `doctor` 测试套件（在 Windows 1 MB 的主线程栈上运行 debug 版 CLI），以及 `native` 桥接测试套件；`cargo test` 的其余部分只在 Ubuntu 和 macOS 上运行，所以如果有条件，请自己在 Windows 上检查对 CLI 代码的改动。`powershell` 任务在 Ubuntu 和 Windows 上运行 PowerShell 测试，Ubuntu 和 macOS 的镜像中也带有 `pwsh`。PHP、.NET 和 Kotlin 只安装在 macOS 上，所以它们的测试在那里运行，在 Ubuntu 和 Windows 上则会跳过（`docs/STATUS.md` 的 “Where the tests run” 给出了同样的划分）。对于首次贡献者，GitHub 会等待维护者批准 CI 运行，所以检查开始前会有短暂的延迟。

Pull Request 会保留其中的提交进行合并，所以你的提交历史仍然属于你。如果改动需要
小幅调整，维护者可能会在上面追加一个提交，而不是要求你再改一轮。

## 你的贡献所用的许可证

rust-anything 采用 [MIT](https://github.com/erkamyaman/rust-anything/blob/main/LICENSE-MIT) 许可证。除非你明确另作说明，否则你有意提交给 rust-anything 收录的任何贡献都以 MIT 许可证授权，不附加任何其他条款或条件。

## 分享真实的移植案例 {#share-a-real-port}

真实项目的移植最能证明什么可行、什么会出问题。如果你在真实项目上使用了
rust-anything，非常欢迎提交 issue 或 Pull Request，把它加到
[docs/real-world.md](/docs/real-world/overview) 中。请写明项目、你运行的
命令、用例数量，以及任何让你感到意外的地方。

## 行为准则

每一位参与者都应遵守[行为准则](https://github.com/erkamyaman/rust-anything/blob/main/CODE_OF_CONDUCT.md)。
