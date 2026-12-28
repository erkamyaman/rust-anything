---
title: Rust Anything 与 trycmd、snapbox
description: trycmd 和 snapbox 用保存下来的输出测试命令行程序。Rust Anything 则从原程序录制这些输出，再在移植版上回放。
---

# Rust Anything 与 trycmd、snapbox

**要用自己确认过的输出测试 Rust CLI，选 trycmd 或 snapbox。如果要以旧程序现在打印的内容为准，选 Rust Anything。** 两者可以配合使用：`app record` 会把 CLI 用例写成 trycmd 文件。

[trycmd](https://docs.rs/trycmd) 批量运行测试用例文件，检查每条命令的行为是否符合预期。[snapbox](https://docs.rs/snapbox) 来自同一个仓库，是一个工具箱，用于为返回值、命令输出和文件改动编写单个快照测试。它们自己给出的经验法则是：成群的简单测试用 trycmd，需要特别照顾的测试用 snapbox。

## 各自能做什么

| | trycmd | snapbox | Rust Anything |
| --- | --- | --- | --- |
| 运行方式 | `cargo test` | `cargo test` | 自己的 CLI |
| 检查内容 | stdout、stderr、退出码、文件 | 值、命令输出、文件 | stdout、stderr、退出码、文件，以及按需检查的 HTTP 调用、邮件和数据库状态 |
| 期望输出从哪里来 | 由你编写，或从被测二进制导出 | 由你编写，或接受被测代码的输出 | 原程序，不限语言 |
| 找出两次运行之间会变化的值 | 由你用 `[..]` 或 `...` 标记 | 由你标记，或添加替换规则（redaction） | 每条用例运行两次，并标记出不同之处 |
| 补充你没想到的用例 | 不支持 | 不支持 | 非 ASCII 文本、溢出、缺失的文件等 |
| HTTP 服务端 | 不支持 | 不支持 | 支持 |

## 什么时候只用 trycmd 或 snapbox 更合适

- 你的 CLI 一开始就是用 Rust 写的，没有需要对齐的原实现。
- 你想让 README 中的示例也得到测试。trycmd 直接从 Markdown 中读取它们。
- 你希望 CI 中只有普通的 `cargo test`，不需要额外的工具。
- 你需要在某个测试里做自定义检查。这正是 snapbox 的用途。

## 什么时候该加上 Rust Anything

`TRYCMD=overwrite` 保存的是**新**二进制打印的内容。对全新的工具来说，这样做没有问题。但在重写时，它可能恰恰会把你想抓住的差异当作正确结果保存下来。Rust Anything 则从**旧**程序获取答案：

```sh
rust-anything app record . -- python3 cli.py           # 用例来自原实现
rust-anything app replay .                             # 原实现必须 100% 通过
rust-anything app replay . --build target/release/mytool
```

用例以 trycmd 文件的形式保存在 `rust/app-cases/` 中。你可以阅读和修改它们，在原实现移除之后，也能继续用 trycmd 运行它们。

要清楚通配符会掩盖什么。一行 `...` 可以匹配任何内容，所以 trycmd 测试在那里接受任意文本。`app record` 会报告它写入的每一个通配符。请逐一查看。

## 常见问题 {#questions}

### 能保留我现有的 trycmd 测试吗？

可以。它们检验的是你确认过的内容，录制用例则补上原实现的真实行为。两者都要运行。

### Rust Anything 会取代 snapbox 吗？

不会。snapbox 是一个库，用来在 Rust 项目内部编写测试。Rust Anything 则从外部比较两个程序。

### 迁移完成后，录制用例会怎样？

它们作为普通文件留在你的仓库中。Rust 测试可以通过 trycmd 运行它们，这样它们就成了你的回归测试套件。

## Pro 能帮你做什么

录制和回放是免费的。[Rust Anything Pro](/pro#port-cli) 另外提供一个技能，让帮助文本、退出码和输出流保持稳定，不影响依赖它们的脚本。

下一步：[检查 CLI 重写后的行为是否一致](/docs/migrate/cli-parity) · [录制与回放](/docs/whole-apps/record-replay) · [所有工具对比](/docs/compare/overview)
