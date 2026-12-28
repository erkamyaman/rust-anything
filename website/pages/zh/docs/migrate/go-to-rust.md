---
title: 把 Go 迁移到 Rust
description: 什么时候值得把 Go 迁移到 Rust，为什么逐个函数移植往往更慢，以及如何对照 Go 原实现校验一个包、CLI 或服务。
---

# 把 Go 迁移到 Rust

**Go 本来就是编译型语言，只为速度而移植单个 Go 函数，理由很少站得住脚。** 一次 cgo 调用约需 80 ns，而很多 Go 函数用不了这么久就能运行完。要么移植较大的单元或整个程序，要么就让它留在 Go 中。

## 好理由和坏理由

| 理由 | Rust 有望帮上忙吗？ |
| --- | --- |
| 高负载服务中的垃圾回收停顿或内存占用 | 也许。请测量整个服务 |
| 与 Python、Node 或浏览器共用一个核心库 | 能，前提是有多个调用方需要它 |
| 性能分析显示某个函数很慢 | 通过 cgo 通常不能。先在 Go 中试试更好的算法 |
| 团队已经在维护 Rust | 能，可以少维护一种语言 |
| 觉得 Go 过时了 | 不能 |

一个公开的例子：Grab [把一个计数器服务从 Go 迁移到了 Rust](https://engineering.grab.com/counter-service-how-we-rewrote-it-in-rust)。据其公布，基础设施成本降低了约 70%，P99 延迟相近或略差。同一篇文章还说，Rust 并没有明显比 Go 快。

## 我们的实测数据

| 在 Go 1.24 上的测试 | 结果 |
| --- | --- |
| 标准库中的 `path`，行为 | 2,642/2,642 条用例一致 |
| `path`，逐次调用 | 因为 cgo，Rust **更慢**，耗时约为 Go 的 25 倍 |
| `Slugify` 处理 50,000 个字符串，逐次调用 | Go 耗时 49 ms，Rust 更慢，耗时是它的 1.1 倍 |

我们撤回了早先的一个 Go 批处理加速数据，因为它还没有重新测量过。正是由于这些结果，本页才以一条警告开头。

## 路线 A：一个包

```sh
rust-anything worth-it . -- go test -run X -bench . ./pkg/text
rust-anything bridge . pkg/text
rust-anything record rust/text-rs --inputs inputs.jsonl
rust-anything build rust/text-rs
rust-anything diff rust/text-rs
rust-anything bench rust/text-rs
```

`inputs.jsonl` 存放你自己的用例，每行一条。`rust-anything record rust/text-rs --from-tests -- go test ./pkg/text` 会加入你的测试发出的调用，并且不改动你的文件。桥接层是一个保持原有 API 的 Go 包，所以调用方不用改。请选择每次调用都要完成大量工作的单元。如果 `bench` 显示时间主要花在跨越桥接层上，就把调用方的更多代码移到 Rust 中，或者就此停下。

## 路线 B：整个 CLI 或服务

这条路线避开了 cgo。在最后一条命令或最后一个路由迁移完成之前，Go 程序一直作为独立进程运行。

```sh
rust-anything app record . --http -- ./server      # CLI 则去掉 --http
rust-anything app replay .                         # Go 程序必须 100% 通过
rust-anything app front-door .                     # 一个转发一切的 Rust 程序
rust-anything app wire . text --route 'GET /slug'
```

每一步的说明见[渐进式重写指南](/docs/migrate/incremental-rewrite)。

## 容易出错的地方

| Go | 最直接的 Rust 写法 |
| --- | --- |
| `strings.ToLower("ΣΊΣΥΦΟΣ")` 的结果以 `σ` 结尾 | `to_lowercase` 的结果以 `ς` 结尾 |
| 允许在一个字符的中间切分字符串 | Rust 会 panic |
| nil 切片在 JSON 中输出为 `null`，空切片输出为 `[]` | 两者都是 `[]` |
| 整数溢出时会回绕 | 在 debug 构建中会 panic |
| `json.Marshal` 会转义 `<`、`>` 和 `&` | `serde_json` 不会 |
| map 的遍历顺序是故意随机的 | 测试通过了一次，可能只是运气好 |

## 常见问题 {#questions}

### 把 Go 迁移到 Rust 需要哪些工具？

用 cgo 从 Go 调用 Rust，能明确写成规则的行为用 Go 内置的模糊测试检验。Rust Anything 对照 Go 校验 Rust。它还能录制你的 `go test` 测试套件发出的调用。

### Rust 比 Go 快吗？

有时是，前提是整个程序计算繁重，或者垃圾回收很多。对于通过 cgo 调用的小函数，我们的测量结果是否定的。

### 不用 cgo，能从 Go 调用 Rust 吗？

你可以把 Rust 代码作为独立的进程或服务运行。前门就是这样做的。它每次调用的开销比 cgo 大，适合整条命令或整个路由，不适合小函数。

### 支持哪些 Go 版本？

Go 1.22 及更高版本。

### goroutine 怎么迁移到 Rust？

它们没有一一对应的迁移方式。先移植负责计算的代码。对于服务，请录制它的 HTTP 行为，再用 Rust 重新设计并发，通常使用 Tokio。

## Pro 能帮你做什么

请注意一个限制：[Pro](/pro#worth-it) 的加速范围要求一种语言至少有 5 个有移植记录的函数，而 Go 目前还没有这么多。对于 Go，它会回答“not enough evidence”（证据不足），而不是靠猜。它用于 [HTTP 服务](/pro#port-web-server)、[CLI](/pro#port-cli) 和[数据库访问](/pro#port-database-layer)的技能则适用于 Go。如果你订阅只是为了加速范围，而你的代码是 Go，那就先等等。

下一步：[用 Rust 重写](/docs/migrate/rewrite-in-rust) · [Go 参考](/docs/languages/go) · [渐进式重写](/docs/migrate/incremental-rewrite) · [移植 HTTP 服务端](/docs/whole-apps/servers)
