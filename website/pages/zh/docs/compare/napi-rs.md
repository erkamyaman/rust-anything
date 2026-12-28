---
title: Rust Anything 与 napi-rs
description: napi-rs 用 Rust 构建 Node.js 原生扩展，Rust Anything 检查 JavaScript 或 TypeScript 的移植版行为是否仍然一致。什么时候用其中一个，什么时候两者都用。
---

# Rust Anything 与 napi-rs

**编写全新的 Node 原生扩展，只用 napi-rs 即可。如果要用 Rust 替换已经能正常工作的 JavaScript 或 TypeScript，就再加上 Rust Anything。** 对于需要 Node 的代码，Rust Anything 生成的就是 napi-rs crate。

[napi-rs](https://napi.rs) 是一个用 Rust 编写 Node.js 编译型扩展的框架，基于 Node-API。它不需要 `node-gyp`，并支持为许多平台提供预编译的二进制文件。

## 各自能做什么

| | napi-rs | Rust Anything |
| --- | --- | --- |
| 从 Node 调用 Rust | 支持，这正是它的用途 | 支持，通过生成 napi-rs crate 实现 |
| 在浏览器中运行 | 通过 WebAssembly 构建 | 为可移植的代码生成 wasm-bindgen crate |
| 发布各平台的 npm 包 | 支持，通过它的 CLI | 不支持，请用 napi-rs CLI |
| 找出哪些代码值得迁移 | 不支持 | [`worth-it`](/docs/concepts/worth-it) 和 [`analyze`](/docs/concepts/analyze) |
| 保存原实现的返回值和抛出的异常 | 不支持，测试要自己写 | [`record`](/docs/concepts/record)，也可以从你的 Jest 或 Vitest 运行中录制 |
| 指出移植版哪里不同 | 不支持，测试要自己写 | [`diff`](/docs/concepts/diff)，并给出暴露差异的输入 |
| 与原实现比较速度，包含桥接开销 | 不支持 | [`bench`](/docs/concepts/bench) |

## 什么时候只用 napi-rs 更合适

- Rust 代码是全新的，或者封装了已有的 Rust 或 C 库。
- 你需要流、线程安全的回调、外部缓冲区，或者手工设计的类 API。
- 没有人依赖旧版本的精确输出。

## 什么时候该加上 Rust Anything

JavaScript 有一些规则与 Rust 不同。以下几条都是录制用例在真实代码上发现的：

- `str.length` 和 `slice` 按 UTF-16 码元计数，所以一个 emoji 占两个位置。
- `Math.round(-2.5)` 是 `-2`，而 Rust 的 `round` 得到 `-3`。
- 不带 `u` 标志的 `/s/i` 只对 ASCII 字母做大小写折叠，而 Rust 的 `regex` 会折叠 Unicode，所以 vercel/ms 的移植版原本会把 `"1 ſ"` 当成一秒。

## 换成 Rust 并不会自动变快

V8 很快，而每次跨越桥接层的调用都有开销。我们自己的结果中，快的慢的都有：

| 工作负载 | JavaScript | Rust |
| --- | ---: | ---: |
| Fuse.js，在 50,000 个字符串上搜索 | 91.2 ms | 2.8 ms，快 32 倍 |
| vercel/ms，逐次调用 | 基准 | 更慢，耗时是原来的 1.8 倍 |
| vercel/ms 的 `format`，处理 100,000 个值 | 2.1 ms | 2.5 ms，更慢，耗时是原来的 1.2 倍 |

经验是：要迁移的是循环，不是循环里的小函数。[全部结果，包括慢的](/docs/real-world/overview)

## 搭配使用

```sh
rust-anything worth-it . -- node bench.mjs
rust-anything bridge . src/parser.ts --kind napi       # 生成一个 napi-rs crate
rust-anything record rust/parser-rs --from-tests -- npx jest
# 在 rust/parser-rs/src/port.rs 中编写 Rust 代码
rust-anything build rust/parser-rs
rust-anything diff rust/parser-rs
rust-anything bench rust/parser-rs
```

## 常见问题 {#questions}

### Rust Anything 是 napi-rs 的替代品吗？

不是。它为需要 Node 的代码生成 napi-rs crate，并在外围加上录制、比对和基准测试。

### 该用 napi-rs 还是 WebAssembly？

代码需要 Node 或多个核心时，用 napi-rs。同一份代码必须在浏览器中运行时，用 WebAssembly。`rust-anything analyze` 会为每个单元推荐其中一个，`bridge --kind` 可以覆盖它的选择。

### 为什么我的 napi-rs 函数比 JavaScript 还慢？

调用本身的开销往往比实际工作还大。请一次传入整个列表，而不是每次调用只传一条数据，然后用 `bench --batch-sweep` 重新测量。

## Pro 能帮你做什么

以上所有操作，免费的 CLI 都能完成。[Rust Anything Pro](/pro#lookup) 还能为你使用的 npm 包查找对应的 Rust crate，列出可能改变结果的差异，并提供数字格式化、排序和 JSON 输出的现成做法。

下一步：[把 TypeScript 迁移到 Rust](/docs/migrate/typescript-to-rust) · [TypeScript 参考](/docs/languages/typescript) · [所有工具对比](/docs/compare/overview)
