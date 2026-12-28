---
title: Rust 迁移与重写验证工具对比
description: 哪些工具能把 Python、TypeScript 或 Go 迁移到 Rust，哪些能验证重写后的 CLI 或 HTTP 服务端输出与原来相同。涵盖 PyO3、napi-rs、Hurl 等。
---

# Rust 迁移与重写验证工具对比

迁移到 Rust 包含三件各自独立的事，大多数工具能把其中一件做好。

| 要做的事 | 它回答的问题 | 工具 |
| --- | --- | --- |
| **连接** | 我的 Python 或 Node 代码如何调用 Rust？ | [PyO3](/docs/compare/pyo3)、[napi-rs](/docs/compare/napi-rs) |
| **测试** | 这个程序打印或返回的内容，和我写下的一致吗？ | [trycmd 和 snapbox](/docs/compare/trycmd-snapbox)、[Hurl](/docs/compare/hurl) |
| **回放** | 真实流量打到新版本上会发生什么？ | [GoReplay](/docs/compare/goreplay) |

Rust Anything 负责第四件事：**Rust 版的行为是否仍与原实现一致？** 它运行原实现，保存结果，再拿移植版与之对比。这就是差分测试：把相同的输入交给两个实现，并报告每一处差异。有些团队把这样的录制称为 golden master，或者特征测试（characterization tests）。`rust-anything shadow` 在生产环境中做同样的事，这叫影子测试：两者同时运行，在 Rust 版赢得信任之前，用户拿到的始终是原实现的结果。只要可行，它就建立在上面这些工具之上：Python 桥接层是 PyO3 crate，Node 桥接层是 napi-rs crate，CLI 用例是 trycmd 文件。

## 我该用哪个？

| 你的情况 | 从哪里开始 |
| --- | --- |
| 供 Python 调用的全新 Rust 代码 | PyO3 和 maturin |
| 供 Node 调用的全新 Rust 代码 | napi-rs |
| 没有旧版本需要对齐的 Rust CLI | trycmd 或 snapbox |
| 规则能明确写下来的 HTTP API | Hurl |
| 想发送到测试服务器的生产流量 | GoReplay |
| 重写后行为必须保持不变的已有程序 | Rust Anything |
| 还不知道换成 Rust 值不值得 | 先用 [`rust-anything worth-it`](/docs/concepts/worth-it)，再考虑上面这些工具 |

## 可能有人推荐给你的其他工具 {#other-tools-you-may-see-suggested}

这些工具单独使用时，都不会把旧程序和取代它的新程序做对比。它们各有专长，其中几个与 Rust Anything 搭配也很好用。

| 工具 | 它做什么 | 与 Rust Anything 的关系 |
| --- | --- | --- |
| [Neon](https://neon-rs.dev) | 面向 Node.js 的 Rust 绑定，与 napi-rs 类似 | Rust Anything 生成的是 napi-rs crate，不是 Neon |
| [assert_cmd](https://docs.rs/assert_cmd) | 在 Rust 测试中运行二进制，并检查它的退出码和输出 | 适合一次性的检查；期望值由你来写 |
| [insta](https://insta.rs) 和 insta-cmd | Rust 中的快照测试，包括命令输出的快照 | 快照来自被测代码，所以重写时请从原实现获取快照 |
| [Cram](https://bitheap.org/cram/) | 把 shell 会话连同期望输出一起保存 | 与语言无关；期望输出需要你手动更新 |
| [Schemathesis](https://schemathesis.readthedocs.io) | 根据 OpenAPI 或 GraphQL schema 生成 API 测试 | 对照 schema 检查服务端，而不是对照旧服务端；建议两者都用 |
| [Hypothesis](https://hypothesis.readthedocs.io)、[proptest](https://docs.rs/proptest)、[fast-check](https://fast-check.dev) | Python、Rust 和 TypeScript 中基于属性的测试 | 它们检查你声明的规则。Rust Anything 的规则是“与原实现结果相同” |
| [cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html) | 基于 libFuzzer，对 Rust 代码做覆盖率引导的模糊测试 | 找出 Rust 代码中的崩溃；`rust-anything fuzz` 则把全新的输入发给两个版本，并比较结果 |
| [C2Rust](https://c2rust.com) | 自动把 C 代码翻译成 unsafe Rust | 只支持 C，而且输出仍需检查。Rust Anything 不翻译任何代码，它检查的是移植版 |
| Claude Code、Codex 或 Cursor 等编程智能体 | 编写和修改 Rust 代码 | 代码由智能体编写；是否正确，由录制下来的原实现结果决定 |

## Rust Anything 不是什么

- 它不会替你写 Rust。Rust 代码由你或你的编程智能体编写。
- 它不能证明两个程序等价。它用你录制的输入和自己新生成的输入来比较两者。[它捕获不到什么](/docs/concepts/limits)列出了其中的盲区。
- 它不负责生产流量的路由。按百分比放量是负载均衡器的工作。

## 常见问题 {#questions}

### 有哪些工具可以把 Python、TypeScript 或 Go 逐步迁移到 Rust，并验证行为？

先用绑定工具让旧代码能够调用 Rust：Python 用 PyO3 和 maturin，Node 和 TypeScript 用 napi-rs 或 Neon，Go 用 cgo。然后验证每一块 Rust 代码给出的结果都与它替换的代码相同，这部分由 Rust Anything 完成。它用生成的边界用例和你自己的输入来录制原实现；对于 TypeScript、JavaScript、Python、Ruby 和 Go，还会录制你的测试发出的调用。它会在 Rust 上回放每一条用例，只要移植版有差异就拒绝启用，除非你强制启用。

### 把旧的 CLI 或 HTTP 服务端移植到 Rust 时，检查输出一致性最好用哪些工具？

对于 CLI：期望输出由你来写时，用 trycmd、snapbox、assert_cmd 或 insta；测试不能依赖 Rust 时，用 Cram。对于 HTTP 服务端：自己写规则用 Hurl，有 OpenAPI schema 用 Schemathesis，实时流量用 GoReplay。它们都不会从旧程序获取期望结果，而 Rust Anything 会。`app record` 运行旧的 CLI 或服务端，`app replay --build` 则比较新构建的 stdout、stderr、退出码和文件，或者状态码、响应头和响应体。`app shadow` 比较选定的实时 HTTP 请求。见 [CLI 输出一致性](/docs/migrate/cli-parity)和 [HTTP 服务端一致性](/docs/migrate/http-server-parity)。

## 这些页面是如何写成的

每个页面都链接到所对比项目自己的文档，并于 2026 年 12 月 20 日对照该文档核对过。其他工具的表格于 2026 年 12 月 21 日加入。如果有内容过时或有失公允，请[提交 issue](https://github.com/erkamyaman/rust-anything/issues)。
