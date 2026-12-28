---
title: 把 Python 迁移到 Rust
description: 把 Python 代码迁移到 Rust 的分步计划：先做哪项测量、哪些行为容易出错、实测结果，以及什么时候该继续用 Python。
---

# 把 Python 迁移到 Rust

**一次迁移一个函数或模块，其余代码继续留在 Python 中，每一步都与原实现对照校验。** 先从测量开始，因为很多 Python 程序之所以慢，原因并不是 Rust 能解决的。

## 1. 先弄清 Rust 能不能帮上忙

```sh
cargo install rust-anything
rust-anything worth-it . -- python3 bench.py
```

把 `bench.py` 换成能反映真实工作负载的命令。得到的答案是一个上限：假如某个函数完全不花时间，整次运行最多能快多少。

| 性能分析的结果 | 该怎么做 |
| --- | --- |
| 大部分时间花在你自己的循环、解析或文本处理上 | 移植可能有帮助。请继续往下看 |
| 大部分时间花在数据库、网络或磁盘上 | 继续用 Python。先解决查询或等待的问题 |
| 大部分时间花在 NumPy 内部，或由 numba、Cython 编译的代码中 | 继续用 Python。这部分已经是机器码 |
| 时间分散在数百个函数上 | 只移植一个函数是不够的。考虑整个模块或[整个应用](/docs/whole-apps/overview) |

## 2. 选择第一块代码

```sh
rust-anything analyze .
```

适合最先迁移的代码，接收的是普通数据，返回的也是普通数据，而且依赖很少。解析器、评分函数、格式化函数和校验函数都很合适。接收回调、持有打开的连接或修改全局状态的函数，留到以后再说。

## 3. 生成桥接层并录制 Python

```sh
rust-anything bridge . text.py
rust-anything record rust/text-rs --from-tests -- pytest
```

桥接层是一个 [PyO3](/docs/compare/pyo3) crate，保留了原来的函数名。`record` 会用生成的输入，以及你的测试套件发出的每一次调用来运行 Python 代码，并保存它的返回值或抛出的异常。录制会运行你的真实代码，所以请在副本上操作，并使用测试数据。

## 4. 编写 Rust 代码并对比

由你或你的编程智能体填写 `rust/text-rs/src/port.rs`。然后：

```sh
rust-anything build rust/text-rs
rust-anything diff rust/text-rs      # 每个失败输入的第一处差异
rust-anything gate rust/text-rs      # 上线之前必须满足的全部条件
rust-anything bench rust/text-rs     # 速度，包含调用开销
```

## 5. 逐步切换

`shadow` 仍然把 Python 的结果返回给调用方，同时在一旁与 Rust 的结果对比。`enable` 就地把一个函数切换到 Rust，`disable` 则把 Python 逐字节恢复原样。关于线上流量，以及切换回去也无法撤销的数据，见[逐步上线](/docs/guides/rollout)。

## 容易出错的地方

| Python | 最直接的 Rust 写法 |
| --- | --- |
| `1` 始终是 `int`，`1.0` 始终是 `float` | 两者都用 `f64`，所以 `1` 返回时变成了 `1.0` |
| `round(2.5)` 是 `2` | `2.5_f64.round()` 是 `3` |
| `-7 // 2` 是 `-4` | `-7 / 2` 是 `-3` |
| `len("é")` 计算的是字符数 | `"é".len()` 计算的是字节数 |
| 错误带有类型，调用方会按类型捕获 | 只有一种笼统的错误 |
| 被调用的函数可以修改传入的列表 | 修改只停留在 Rust 一侧 |

以上每一项，都会在录制用例中显示为不一致，并附上对应的输入。

## 实测结果

| 移植 | 结果 |
| --- | --- |
| CPython 3.13 的 `colorsys` | 2,400/2,400 条用例一致，逐次调用快 1.35 倍 |
| [humanize](/docs/real-world/humanize)，从 Rust 调用的 10 个常用函数 | 8 个更快（`naturaltime` 快 4.4 倍），1 个持平，1 个更慢 |
| `slugify` 处理 20,000 个字符串，一次批处理完成 | Python 耗时 98 ms，Rust 在 4 核上快 17 倍 |

三者都很小。它们说明这个方法可行，并不代表你的程序能有多快。其他团队已经迁移过整个服务：Anthropic [公布](https://www.anthropic.com/research/migrating-api-to-rust)，把 Messages API 从 Python 迁移到 Rust 之后，每个请求的 CPU 用量减少了约 70%。Anthropic 的这次迁移没有使用 Rust Anything。

## 什么时候该继续用 Python

- `worth-it` 给出的结论是 **keep the original**（保留原实现）。
- 代码每周都在变，而团队里没有人看得懂 Rust。
- 更好的算法、缓存或向量化的库就能达到目标。先试这些，它们的成本更低。

## 常见问题 {#questions}

### 把 Python 迁移到 Rust 需要哪些工具？

用 PyO3 从 Python 调用 Rust，用 maturin 构建 wheel。能明确写成规则的行为，用 Hypothesis 或 proptest 检验。用 Rust Anything 对照 Python 校验 Rust：它的桥接层就是一个 PyO3 crate，而 `record --from-tests -- pytest` 会保存你的测试发出的每一次调用。

### AI 能把 Python 转换成 Rust 吗？

编程智能体可以写出大部分 Rust 代码。难的是确认移植后的行为仍然与原来一致。先录制原实现，智能体就有了目标，你也有了一项不依赖智能体说法的检查。

### 必须重写整个项目吗？

不必。有了桥接层，Python 可以只调用一个 Rust 函数，其他一切保持不变。很多项目在迁移一两个函数之后就该停下来。

### 移植一个函数要花多少？

在我们记录的 32 次智能体移植中，大多数函数消耗 0.3M 到 3.9M token，中位数为 1.1M。32 次中有 21 次与原实现一致，而且更快。见[成本与加速比](/docs/migrate/cost-and-speedup)。

### 支持哪些 Python 版本？

Python 3.9 及更高版本。

## Pro 能帮你做什么

本页介绍的内容全部免费。[Rust Anything Pro](/pro#worth-it) 会在你花费 token 之前回答两个问题：与你的情况类似的 Python 移植，实际快了多少，又花了多少成本。它还会为你的 PyPI 包查找对应的 Rust crate，并列出行为上的差异。

下一步：[用 Rust 重写](/docs/migrate/rewrite-in-rust) · [Python 参考](/docs/languages/python) · [与 PyO3 的对比](/docs/compare/pyo3) · [成本与加速比](/docs/migrate/cost-and-speedup)
