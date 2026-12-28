---
title: Rust Anything 与 PyO3
description: PyO3 把 Python 与 Rust 连接起来，Rust Anything 检查 Rust 移植版的行为是否仍与原来的 Python 一致。什么时候只用 PyO3，什么时候两者都用。
---

# Rust Anything 与 PyO3

**如果 Rust 代码是全新的，只用 PyO3 即可。如果它要替换的 Python 代码已经有人在依赖，就再加上 Rust Anything。** 两者并不是竞争关系：Rust Anything 为 Python 单元生成的就是 PyO3 crate。

[PyO3](https://pyo3.rs) 为 Python 提供 Rust 绑定。你可以用 Rust 编写原生 Python 模块，也可以在 Rust 程序中运行 Python。[maturin](https://www.maturin.rs) 负责把成果构建成 Python 包并发布。

## 各自能做什么

| | PyO3 配合 maturin | Rust Anything |
| --- | --- | --- |
| 从 Python 调用 Rust | 支持，这正是它的用途 | 支持，通过生成 PyO3 crate 实现 |
| 在 Rust 程序中运行 Python | 支持 | 不支持 |
| 发布 wheel | 支持，通过 maturin | 不支持，请用 maturin |
| 找出哪个函数值得迁移 | 不支持 | [`worth-it`](/docs/concepts/worth-it) 和 [`analyze`](/docs/concepts/analyze) |
| 保存 Python 代码的返回值和抛出的异常 | 不支持，测试要自己写 | [`record`](/docs/concepts/record)，也可以从你自己的测试套件录制 |
| 指出 Rust 版哪里不同 | 不支持，测试要自己写 | [`diff`](/docs/concepts/diff)，并给出暴露差异的输入 |
| 支持的 Python | CPython 3.9+、PyPy 和 GraalPy | CPython 3.9+ |

## 什么时候只用 PyO3 更合适

- 你在编写全新的扩展，没有现成的 Python 实现需要对齐。
- 你需要手工设计的 API：自定义类、缓冲区协议（buffer protocol）、回调，或者对 GIL 的精细控制。
- 你想在 Rust 应用中嵌入 Python。
- 你自己的测试已经很好地覆盖了行为。保留它们，可能就不需要第二道检查了。

## 什么时候该加上 Rust Anything

移植的风险，在于那些没人写过测试的行为。下面这些是移植 CPython 3.13 的 `colorsys` 时遇到的，在 Rust 中全都能编译通过，没有任何警告：

- Python 调用方传 `1` 和传 `1.0` 一样常见，而且传进去的是 `int`，返回的也是 `int`。录制了整数之后，一个类型为 `f64` 的移植版出现了 134 处不一致。
- 在 Python 中，`max(nan, 1, 2)` 是 `nan`。
- 在 Python 中，`-0.0 % 1.0` 是 `0.0`。

最终的移植版 2,400/2,400 条录制用例全部一致，逐次调用快 1.35 倍。[这个移植版是如何检验的](/docs/real-world/six-languages)

## 搭配使用

```sh
rust-anything worth-it . -- python3 bench.py           # 到底值不值得？
rust-anything analyze .                                # 哪个单元可以迁移
rust-anything bridge . text.py                         # 生成一个 PyO3 crate
rust-anything record rust/text-rs --from-tests -- pytest
# 在 rust/text-rs/src/port.rs 中编写 Rust 代码
rust-anything build rust/text-rs
rust-anything diff rust/text-rs
rust-anything gate rust/text-rs
```

生成的 crate 归你所有。你可以继续手动修改它，也可以随时停用 Rust Anything，PyO3 代码无需任何改动。

## 常见问题 {#questions}

### Rust Anything 是 PyO3 的替代品吗？

不是。它为 Python 单元生成 PyO3 crate，并在外围加上录制和比对。

### 能检查我已有的 PyO3 模块吗？

Rust Anything 通过它生成的桥接层来录制和比对。要检查已有的模块，请为原来的 Python 单元生成一个桥接层，然后在 `src/port.rs` 中调用你已有的 Rust 函数。

### 用 PyO3 移植之后，会比我的 Python 代码快吗？

往往会，但不一定。调用一次 Rust 的开销约为 100 到 300 ns，而已经由 numba、Cython 或 JAX 编译的代码获益很少。请先用 `worth-it` 测量一次真实运行。

## Pro 能帮你做什么

以上所有操作，免费的 CLI 都能完成。[Rust Anything Pro](/pro#worth-it) 还会在你动手之前，给出 Python 移植切合实际的加速范围和 token 成本，并为你导入的包查找对应的 Rust crate。

下一步：[把 Python 迁移到 Rust](/docs/migrate/python-to-rust) · [Python 参考](/docs/languages/python) · [所有工具对比](/docs/compare/overview)
