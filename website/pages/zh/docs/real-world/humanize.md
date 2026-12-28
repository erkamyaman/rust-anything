---
title: Rust 版 Python humanize
description: 移植到 Rust 的 Python humanize，包含它的 36 种语言。43,911 次录制调用的结果全部相同，错误信息也一致。
---

# Rust 版 Python humanize

[humanize](https://github.com/python-humanize/humanize) 在 Python 中把数字转换成易读的文字：“3.0 MB”、“1.2 million”、“5 minutes ago”。[python-humanize-rs](https://github.com/erkamyaman/python-humanize-rs) 用 Rust 做同样的事，支持同样的 36 种语言。这样，Rust 服务输出的文字就与旁边的 Python 服务一致。

## 使用方法

它没有发布到 crates.io，请直接从仓库引入：

```toml
[dependencies]
python-humanize-rs = { git = "https://github.com/erkamyaman/python-humanize-rs" }
```

```rust
use python_humanize_rs::{naturalsize, IntWordOptions, Locale, NaturalSizeOptions};

assert_eq!(naturalsize(3_000_000, &NaturalSizeOptions::default()).unwrap(), "3.0 MB");

let fr = Locale::new("fr_FR").unwrap();
assert_eq!(fr.intword(1_200_000_000, &IntWordOptions::default()).unwrap(), "1,2 milliards");
```

每个函数都保留 humanize 中的名称，这个 crate 没有任何依赖。

## 结果相同

每次调用都先在 Python 3.13 上的 humanize 4.17.0 中运行。移植版必须返回相同的文字，或抛出相同的错误。

| 调用 | 结果相同 |
| --- | ---: |
| 来自 humanize 自身 878 个测试的 1,219 次，加上生成的 42,692 次 | 43,911/43,911 |
| 91,837 次新的随机调用 | 全部 |

录制的结果中有 3,017 个是错误，它们的错误信息也一致。

## 速度

10 个常用函数中有 8 个在 Rust 中更快。`intcomma` 基本持平，`intword` 略慢。

| 函数 | humanize | python-humanize-rs | 加速比 |
| --- | ---: | ---: | ---: |
| `precisedelta` | 6,270 ns | 1,311 ns | 4.8x |
| `naturaltime` | 2,072 ns | 469 ns | 4.4x |
| `naturaldelta` | 904 ns | 266 ns | 3.4x |
| `ordinal` | 458 ns | 185 ns | 2.5x |
| `metric` | 744 ns | 337 ns | 2.2x |
| `fractional` | 1,822 ns | 910 ns | 2.0x |
| `natural_list` | 216 ns | 137 ns | 1.6x |
| `naturalsize` | 686 ns | 591 ns | 1.2x |
| `intcomma` | 992 ns | 956 ns | 1.0x |
| `intword` | 535 ns | 601 ns | 0.89x |

以上是单次调用的耗时，2026 年 12 月 28 日在 Apple M4 上用 Python 3.13.3 和 Rust 1.100.0 测得。Python 调用 humanize，Rust 调用移植版。基准测试在[仓库](https://github.com/erkamyaman/python-humanize-rs#speed)中。

## 简单重写会出错的地方

下面每一条都是由录制的调用发现的：

- 150 秒显示为“2 minutes”。它等于 2.5 分钟，Python 的 `round` 会舍入到偶数，而 Rust 的 `round` 会得到 3。
- 999,999 字节显示为“1.0 MB”，而不是“1000.0 kB”。
- `ordinal(-3)` 是 `-3th`，因为 `-3 % 10` 在 Python 中是 7，在 Rust 中是 -3。
- `repr(995546687308442.25)` 在 Python 中以 `.2` 结尾，Rust 的 `{:e}` 以 `.3` 结尾。
- 在德语中，`intcomma` 把文本 `"1234567.125"` 变成 `1.234.567.125,00`。

## 适合你吗？

它适合用 Rust 编写的程序。它没有 Python 包，所以仍然使用 Python 的程序请继续用 humanize。

有两点与原版不同。语言通过 `Locale` 选择，而不是 `activate()`，后者会改变整个进程的语言。另外，参数有类型，在需要数字的地方传入列表无法通过编译。

## 自己验证

```sh
git clone https://github.com/erkamyaman/python-humanize-rs
cd python-humanize-rs
cargo test -p python-humanize-verify --test recorded -- --nocapture
```

它会输出 `43911/43911 cases match, 0 known differences, 0 mismatches`。这一步不需要 Python。

想移植你自己的库，请从[把 Python 迁移到 Rust](/docs/migrate/python-to-rust) 开始。
