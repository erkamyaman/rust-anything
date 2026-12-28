---
title: 只把慢的部分迁移到 Rust
description: rust-anything go 把慢命令中最花时间的那一个函数移植到 Rust，加以校验，只有在每条录制用例都一致时才启用它。
---

# 只把慢的部分迁移到 Rust

你不必移植整个应用。把一条太慢的命令交给 `go`，它就会移植其中最花时间的那一个函数：

```sh
rust-anything go --agent claude -- python3 app.py
```

| 步骤 | `go` 做什么 |
| --- | --- |
| 性能分析 | 在对应语言的性能分析器下运行这条命令（[性能分析与规划](/docs/concepts/analyze)） |
| 选择 | 可移植单元中最外层的、接收参数的导出函数：选的是循环，而不是循环里的小调用。在 `profile` 建议批处理的地方，用 `--batch` 桥接（[批处理与热点路径](/docs/concepts/batches)）。用 `--function` 可以改选另一个函数 |
| 桥接 | 只桥接这一个函数，生成到 `rust/<function>-rs`；该单元的其他函数留在原实现中 |
| 录制 | 生成的用例，加上这条命令发出的真实调用 |
| 移植 | 写出 `TASK.md`，并把 `src/port.rs` 交给智能体：`claude`、`codex`，或任何从 stdin 读取提示词的命令。失败的用例会退回给智能体，最多 `--rounds` 轮。不加 `--agent` 时就停在这里；请自己完成移植，再运行一次同样的命令 |
| 校验 | 构建、[diff](/docs/concepts/diff)、[gate](/docs/concepts/gate) 和 [bench](/docs/concepts/bench) |
| 启用 | 对于 TS/JS 和 Python，只有当每条用例都一致、门禁通过，而且按调用方的调用方式移植版并不更慢时，才会运行 `enable`（[启用与停用](/docs/concepts/switch)）。对于 Go、Java 和 Ruby，它会在每条用例都一致且门禁通过之后停下，并提示用 `rust-anything shadow` 换上影子模块。逐条数据调用一次的小函数通常更慢：这时 `go` 不会启用它，而是指出应当从循环中调用的批处理类，或者应当与它一起移植的调用方 |

## 为 Pull Request 附上测量数据

```sh
rust-anything report rust/dedupe-rs     # rust/dedupe-rs/report/REPORT.md 和 card.svg
rust-anything disable rust/dedupe-rs    # 逐字节恢复为原实现
```

`report` 会执行构建，运行 `diff` 和 `bench`，并写出一致的录制用例数、包含调用开销的加速比、回退率、该单元是否已启用，以及所用的机器和它的核心数。

## 在测试夹具上试试

可以用 [`tests/fixtures/go-fuzzy`](https://github.com/erkamyaman/rust-anything/tree/main/tests/fixtures/go-fuzzy)（一个 Python 去重程序，`go` 会选择外层的 `dedupe`，而不是内层的 `levenshtein`）或 [`tests/fixtures/go-search-ts`](https://github.com/erkamyaman/rust-anything/tree/main/tests/fixtures/go-search-ts)（一个在循环中调用的 TypeScript 叶子函数，`go` 会用批处理来桥接它）来试一试。
