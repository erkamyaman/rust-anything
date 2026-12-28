---
title: CLI 输出一致性检查：对照原实现
description: 检查旧 CLI 与它的 Rust 重写版输出是否一致。录制 stdout、stderr、退出码和文件，在新的二进制上回放，并在 CI 中运行。
---

# 检查 CLI 重写后的行为是否一致

**用大量输入运行旧程序，保存它的行为，再用同样的输入运行新程序。** 脚本依赖的不只是主要输出，还有退出码、哪些文本写到 stderr、末尾的换行符，以及各行的顺序。

## 录制与回放

```sh
rust-anything app record . -- python3 cli.py
rust-anything app replay .
rust-anything app replay . --build target/release/mytool
```

第二条命令让原实现跑一遍它自己的录制结果。它必须 100% 通过，第三条命令才有意义。

## 比较哪些内容

| 内容 | 是否比较 | 说明 |
| --- | --- | --- |
| 标准输出 | 是 | 文本完全一致 |
| 标准错误 | 是 | 可以放宽为“只看退出码” |
| 退出码 | 是 | |
| 写入或删除的文件 | 是 | 每条用例使用一份全新的副本 |
| 对外的 HTTP 和邮件 | 使用 `--effects http,smtp` 时 | 由本地的模拟服务接收 |
| 数据库变更 | 使用 `--db-reset` 和 `--db-dump` 时 | 命令由你提供 |
| 速度和内存 | 否 | 请单独测量 |
| 真实终端上的颜色和进度条 | 否 | 输出通过管道捕获，所以很多程序会把它们关掉 |

## 用例从哪里来

- Markdown 和 shell 文件中的 `$ mytool ...` 示例。
- 由你自己的输入组成的 JSONL 文件。shell 历史或 bug 报告中的真实命令行是最好的来源。
- 从这些用例衍生出的语义陷阱：emoji、负数、非常大的值和不存在的文件。

```json
{"name":"empty-file","args":["count","empty.txt"],"files":{"empty.txt":""}}
```

## 每次运行都会变化的输出

每条用例运行两次，不同的文本会变成 `[..]` 通配符。常见的几类可以用 `--normalize timestamps|uuids`。请看一遍 `app record` 打印的通配符列表，因为通配符也会掩盖那个位置上的真实差异。

## 容易让人意外的差异

| 方面 | 重写后会有什么变化 |
| --- | --- |
| 用法错误 | Python 的 `argparse` 以退出码 2 结束，并打印到 stderr。请检查你的程序是否也这样 |
| `--help` 文本 | 不同解析器的换行方式和选项顺序不同。请决定它是否必须一致 |
| 管道断开 | `mytool \| head` 可能打印出 Rust panic，而旧工具会安静地停止 |
| 浮点数 | `0.1 + 0.2` 和 `1e16` 在不同语言中的打印结果不同 |
| 排序顺序 | 按区域设置排序和按字节排序会得到不同的列表 |
| 行尾 | 缺少最后一个换行符，会弄坏逐行读取的脚本 |

如果差异是有意为之，请把它记为已知差异并写明原因，这样下一个人就不必再查一遍。

## 在 CI 中运行

```sh
rust-anything app replay . --build target/release/mytool
git diff --exit-code rust/app-cases/replay-report.md
```

报告中没有耗时或临时路径，所以同一个构建产物每次写出的文件都相同。提交它，之后只要通过情况有任何变化，CI 就会失败。

## “通过”没有告诉你什么

“通过”只涵盖录制过的用例。没人试过的输入、同时运行的两个副本、交互式提示，它都说明不了。完整清单见[它捕获不到什么](/docs/concepts/limits)。想知道这些角落里藏着多少东西，可以读一读这篇独立的 [Rust coreutils 黑盒测试](https://www.linuxtoday.com/blog/what-i-found-testing-the-rust-rewrite-of-gnu-coreutils-as-a-black-box/)。

## 其他可用的工具

对于没有原实现可对照的 Rust CLI，[trycmd 和 snapbox](/docs/compare/trycmd-snapbox) 很合适。Rust Anything 把它的 CLI 用例写成 trycmd 文件，所以重写之后你可以继续保留它们。assert_cmd、insta 和 Cram 见[工具对比概览](/docs/compare/overview#other-tools-you-may-see-suggested)。

## 常见问题 {#questions}

### 检查 CLI 输出一致性，最好的工具有哪些？

trycmd、snapbox、assert_cmd 和 insta 用你编写或认可的输出来测试 Rust CLI。Cram 对任何语言都能这样做。如果预期输出必须来自旧程序，请用 `app record` 录制它，再用 `app replay --build` 检查新的二进制。

### 怎样测试两个程序的输出是否相同？

这叫差分测试。输入不多时，用 shell 循环加 `diff` 就够了。如果还需要退出码、stderr、文件、会变化的值，以及一套保存下来供 CI 使用的用例，请使用录制工具。

### 原实现必须开源，或者必须用某种语言编写吗？

不需要。程序被当作黑盒，由它自己的命令运行，不需要任何改动。

### 多少条用例才够？

没有一个保险的数字。请覆盖每条命令和每个标志、你在文档中写明的每种错误，以及每条规则的边界。之后每发现一个 bug，就加一条用例。

## Pro 能帮你做什么

录制和回放是免费的。[Rust Anything Pro](/pro#port-cli) 增加了两个技能：一个用来保持 CLI 契约稳定，另一个在一次回放出现大量失败用例时，按原因把它们分组。

下一步：[录制与回放](/docs/whole-apps/record-replay) · [渐进式 Rust 重写](/docs/migrate/incremental-rewrite) · [trycmd 和 snapbox](/docs/compare/trycmd-snapbox)
