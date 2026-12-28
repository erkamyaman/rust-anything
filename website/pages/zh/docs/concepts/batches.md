---
title: 批处理与热点路径
description: 逐条数据调用一次的移植版会输给 JIT。批处理把整个循环迁到 Rust，在全部核心上运行，即使逐次调用的移植版会输，它也能胜出。
---

# 批处理与热点路径

```sh
rust-anything bridge <repo> <unit> --batch fn:param    # 或：rust-anything refresh <crate> --batch fn:param
```

`--batch` 生成一个类，只接收一次 `param` 的值，并把它们留在 Rust 中：`new FnBatch(items)`（TS、Java）、`FnBatch(items)`（Python、Kotlin）、`Mod::FnBatch.new(items)`（Ruby）、`NewFnBatch(items)`（Go）。每次查询时，`run(<other args>)` 以一个数组返回所有结果，`rank(<other args>, min)` 返回数据项的索引，得分最高的排在最前。它在全部核心上运行，错误与原实现相同。除 C、PHP、C#、PowerShell 和 Swift 以外，每种语言都支持批处理。

如果移植版的签名改变后，批处理不再适用（例如结果类型是批处理容纳不了的），`refresh` 会拒绝执行，并指出是哪个函数。`rust-anything refresh <crate> --no-batch <function>` 会从 `rust-anything.json` 中移除该函数的批处理（`function:param` 只移除其中一个），再重新生成不含它们的代码；要移除多个，请重复这个选项。全局分配器会保留，因为在支持批处理的语言中，每个 crate 无论有没有批处理，都带有一个。要重新加上批处理，请使用 `--batch`。

逐条数据调用一次的移植版，每条数据都要付一次桥接开销，会输给 JIT。真正能赢的是把循环迁过去：`profile` 找到这个循环，`--batch` 生成一个类，只接收一次数据，之后每次调用都在全部核心上对所有数据运行该函数，并以类型化数组返回结果。

```sh
rust-anything profile ../x18n -- node --experimental-strip-types $PWD/demo/x18n-search/search.ts .
# -> fuzzyScore：占整个运行时间的四分之一，由 `matched` 对每个键调用一次：把它改成批处理
rust-anything bridge ../x18n packages/core/src/fuzzy.ts --batch fuzzyScore:text
```

```js
const search = new FuzzyScoreBatch(keys)          // once
const order = search.rank(query, 0)               // per keystroke: indexes, best first
```

数据项可以是字符串、数字或布尔值。含有孤立代理项的字符串会抛出 `TypeError`，并指出它的索引，与普通调用一样：Rust 的 `String` 容纳不了孤立代理项，而在以前，这样的数据项会不声不响地变成 U+FFFD。其他参数的传递方式与普通调用相同，所以结构化的参数（`serde_json::Value`，或移植版自己的类型）会以 JSON 传递，并带上 [`bridge` 如何做决定](/docs/concepts/bridge)中列出的标记，其中的 `Date`、BigInt、`undefined` 或 NaN 都会原样到达。结果可以是数字、布尔值或字符串：`String` 结果会拼成一个字符串返回，再由包装层拆开；如果函数的 JS 结果可能含有孤立代理项，它会返回 `Vec<u16>`（仅限 napi），以同样的方式传回，不经过 UTF-8。

`port.rs` 中的 `FuzzyScoreIndex` 结构体，会用一个只预处理一次数据的循环取代默认循环，并且可以自己排序（`rank`）：它保存转成小写的键和每个键的字符掩码、一张记录每个常见字符在每个键中首次出现位置的表（单字母查询就是读其中一列），以及上一次查询匹配到的键（在 `s` 之后输入 `se`，只会为 `s` 匹配到的键重新打分）。在 x18n 的侧边栏搜索中，对 50,000 个键逐字母输入，结果完全相同：

| | 每次查询 | 相比 TS |
| --- | ---: | ---: |
| TS：`map(fuzzyScore)`、过滤、排序 | 10 ms | 1x |
| 像索引那样逐步缩小范围的 TS | 4.1-5.4 ms | 2x |
| 同一个移植版，对每个键调用一次 | - | 0.2-0.4x |
| `FuzzyScoreBatch`，默认索引（4 核） | 5.1 ms | 1.7x |
| `FuzzyScoreBatch` 配合 `FuzzyScoreIndex`（napi，4 核） | 0.45-0.56 ms | **18-22x** |
| 同样的实现用 wasm（单线程） | 0.95 ms | **11.5x** |

即使与同样逐步缩小范围的 TS 相比，Rust 仍然快 7-12 倍（wasm 快 5 倍）。把返回的索引转换成键时，请用普通循环：`Array.from(order, i => keys[i])` 的开销是它的 20 倍，0.4 ms。

除 C、PHP、C#、PowerShell 和 Swift 以外，每种语言都支持批处理。下表中，Rust 批处理在 4 个核心上运行，原实现则按它本来的写法在单线程上运行。结果和错误完全相同（基准测试位于各个 demo 文件夹中）：

| 语言 | 工作负载 | 原实现（1 线程） | 逐次调用的移植版 vs 原实现 | 批处理（4 核）vs 原实现 |
| --- | --- | ---: | ---: | ---: |
| TS | x18n 搜索，50,000 个键 | 10 ms | 0.2-0.4x | **20x** |
| Python | `slugify`，20,000 个字符串 | 98 ms | - | **17x** |
| Ruby | `slugify`，20,000 个字符串 | 110 ms | - | **12.7x** |
| Ruby | `shellescape`（标准库），50,000 个混合值 | 88 ms | - | **11.8x** |

表中没有 Go 和 Java：它们同样可以轻松地在 4 个线程上运行原实现，而这样测量时，Java 原实现比 Rust 批处理更快（[#110](https://github.com/erkamyaman/rust-anything/issues/110)）。批处理 crate 使用 mimalloc 分配内存：使用系统分配器时，Go 批处理比单线程还慢。mimalloc 在构建时启用了 `local_dynamic_tls` 特性，在 Apple 系统上则使用 v2，这样，两个此类 crate 可以加载到同一个进程中。`bridge --allocator rusty_alloc` 可以改用纯 Rust 的分配器。示例：[`demo/x18n-search`](https://github.com/erkamyaman/rust-anything/blob/main/demo/x18n-search/README.md)。

## 编写快速索引

- 让调用方只构建一次批处理对象，而不是每次查询都构建。用普通循环把返回的索引映射回数据项。
- 要只预处理一次数据（转小写、掩码、位置表），请在 `port.rs` 中定义 `pub struct FnIndex`，带有 `new(items)` 和 `run(<other args>)`。它必须逐条给出与该函数相同的结果。
- 如果排序时可以跳过一部分工作，请给索引实现自己的 `rank(<other args>, min)`。它必须与对该函数的结果排序一致：得分从高到低，得分相同时按数据项的顺序。
- gate 的 `batch` 检查会用录制用例运行索引的 `run` 和 `rank`，所以即使每条用例都一致，只要索引给出不同的结果，门禁仍然会失败。
- 批处理会把移植版逐条处理的速度乘以核心数。面对编译型原实现（Go、Java）时，移植版本身必须足够快：处理 ASCII 时不查 Unicode 表，在一个预先分配好大小的 `String` 中构建每个结果，避免中间拷贝。
- 在 Go 和 Java 中，用完后请关闭批处理对象（finalizer 只是兜底）。
