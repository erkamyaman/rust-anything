---
title: 把 TypeScript 迁移到 Rust
description: 如何分步把 TypeScript 或 JavaScript 迁移到 Rust，如何在 napi-rs、WebAssembly 和整应用移植之间选择，以及如何避免移植之后反而更慢。
---

# 把 TypeScript 迁移到 Rust

**要迁移的是循环，不是循环里的小函数；动手之前先测量。** V8 运行小函数本来就只需纳秒级时间。逐条数据调用一次的 Rust 移植版，往往比它所取代的 TypeScript 更慢。

## 先选择迁移形态

| 形态 | 适合 | 你会得到什么 |
| --- | --- | --- |
| 一个热点函数，每次调用传入整个列表 | 搜索、评分、解析大量数据 | 应用的其余部分留在 TypeScript 中 |
| 一个 WebAssembly 模块 | 还要在浏览器中运行的可移植代码 | Node 和 Web 共用一个 crate，单线程 |
| 整个 CLI 或服务端 | 启动时间、内存占用、以单个二进制文件交付 | 移植完成后，运行时不再需要 Node |

## 1. 测量一次真实运行

```sh
npm install -g rust-anything
rust-anything worth-it . -- node bench.mjs
```

如果它给出的结论是 **keep the original**（保留原实现），就相信它。时间花在了 I/O、某个库或 Node 本身上。

## 2. 生成桥接层并录制

```sh
rust-anything analyze .
rust-anything bridge . src/search.ts
rust-anything record rust/search-rs --from-tests -- npx vitest run
```

对于需要 Node 的代码，`bridge` 会生成 [napi-rs](/docs/compare/napi-rs) crate；对于可移植的代码，则生成 wasm-bindgen crate。`record` 按原样运行你的 TypeScript，并保存你自己的测试发出的每一次调用。

## 3. 编写 Rust 代码并对比

```sh
rust-anything build rust/search-rs
rust-anything diff rust/search-rs
rust-anything bench rust/search-rs --explain
```

`bench --explain` 会说明每个函数的时间主要花在哪里：原实现、移植版，还是跨越桥接层。如果主要花在跨越桥接层上，就用 `bridge --batch` 添加批处理，或者把调用方也一起移植。

## 容易出错的地方

| TypeScript | 最直接的 Rust 写法 |
| --- | --- |
| `"😀".length` 是 2 | `"😀".chars().count()` 是 1 |
| `Math.round(-2.5)` 是 `-2` | `(-2.5_f64).round()` 是 `-3` |
| `String(1e21)` 是 `1e+21` | `1000000000000000000000` |
| `[10, 9, 1].sort()` 按文本排序 | 按数字排序 |
| `undefined` 和缺失的键都与 `null` 不同 | 三者都是同一个 `None` |
| `trim()` 使用 JavaScript 的空白字符列表 | Rust 的列表略有不同 |

生成的 crate 自带用于数字输出、舍入、排序和 UTF-16 位置的辅助函数。

## 实测结果，包括慢的

| 移植 | 结果 |
| --- | --- |
| [json-server](/docs/real-world/json-server)，一个完整的服务端 | 514/514 条 HTTP 用例一致，空闲时的内存占用从 74 MB 降到 3.5 MB |
| [Fuse.js](/docs/real-world/fuse-js)，在 50,000 个字符串上搜索 | 10 核上快 32 倍，单核为 5.3x |
| [validator.js](/docs/real-world/validator-js)，从 Rust 调用的 21 个常用校验 | 17 个更快（`isEmail` 快 5.5 倍），4 个更慢（`isISO8601` 的耗时是原来的 3.9 倍） |
| [vercel/ms](/docs/real-world/vercel-ms)，逐次调用 | 更慢，耗时是原来的 1.8 倍 |
| [vercel/ms](/docs/real-world/vercel-ms)，对 100,000 个字符串执行 `parse` | 快 18 倍，计入字符串交接则为 3.4x |

## 迁移整个应用

对于 CLI 或服务端，先从外部录制这个程序。然后在它前面放一个 Rust 前门，每次迁移一条命令或一个路由。具体步骤见[渐进式重写指南](/docs/migrate/incremental-rewrite)。

## 什么时候该继续用 TypeScript

- 代码主要是用户界面。Rust Anything 会把 UI 代码保留在 JavaScript 中。
- 程序的工作就是等待网络或数据库。
- 小函数要对每条数据调用一次，而你又无法修改调用方。

## 常见问题 {#questions}

### 把 TypeScript 迁移到 Rust 需要哪些工具？

Node 原生扩展用 napi-rs 或 Neon，WebAssembly 用 wasm-bindgen，能明确写成规则的行为用 fast-check 检验。Rust Anything 对照 TypeScript 校验 Rust：`bridge` 生成 napi-rs 或 wasm-bindgen crate，而 `record --from-tests -- npx vitest run` 会保存你的测试发出的每一次调用。

### Rust 一定比 Node.js 快吗？

不一定。在我们记录的智能体移植中，每个 TypeScript 和 JavaScript 函数的第一版，在逐条数据调用时都比 V8 慢。提升来自批处理、多核，或者迁移整个程序。

### 该用 napi-rs 还是 WebAssembly？

代码需要 Node 或多个核心时，用 napi-rs。代码还必须在浏览器中运行时，用 WebAssembly。`analyze` 会替你选好。

### 能保留我的 Jest 或 Vitest 测试吗？

能。它们会继续测试原有的 API，而 `record --from-tests` 会把它们发出的调用变成移植版的用例。

### 支持纯 JavaScript 吗？

支持，需要 Node 22.6 或更高版本。

## Pro 能帮你做什么

本页介绍的内容全部免费。[Rust Anything Pro](/pro#worth-it) 会在你动手之前，对照以往的 TypeScript 和 JavaScript 移植为你的测量结果打分。答案可能会给你泼一盆冷水：对于一个虚构的、占运行时间 62% 的函数，它给出的整次运行切合实际的加速范围是 0.51x 到 1.41x，而针对 1.3x 的目标，结论是“not enough evidence yet”（证据还不足）。它还会为你的 npm 包[查找 Rust crate](/pro#lookup)，并指出其中的差异。

下一步：[用 Rust 重写](/docs/migrate/rewrite-in-rust) · [TypeScript 参考](/docs/languages/typescript) · [与 napi-rs 的对比](/docs/compare/napi-rs) · [成本与加速比](/docs/migrate/cost-and-speedup)
