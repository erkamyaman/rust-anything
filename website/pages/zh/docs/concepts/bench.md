---
title: 基准测试
description: bench 用录制用例为原实现和 Rust 计时（包含桥接开销），并给出结论。Rust 并不总是更快。
---

# 基准测试

```sh
rust-anything bench <crate>
```

`bench` 在原实现和构建好的 Rust 模块上为录制用例计时（包含桥接开销），返回各行数据和一个附带建议的结论：上线、把较慢的函数留在源语言中，或者移植更大的单元。移植版更慢时，`bench` 在每一行和总计行中都会打印为“N.Nx slower”（把加速比倒过来），绝不会打印小于 1 的数字；`--json` 在 `speedup` 中给出原始比值，移植版更慢时小于 1。`--min-ms` 设置每个函数每一侧的最短测量时间（默认 200）。

请遵循结论。不要在不说明的情况下，上线一个让调用方变慢的移植版。

`bench` 把各行数据保存在 `.rust-anything/last-bench.json` 中，并标上移植版本。之后，如果移植版慢得超出了 crate 的 `gate-settings.json` 中的预算（`{"budgets": {"slugify": {"max_times_original": 1.5}}}`），`gate` 就会失败。见[门禁](/docs/concepts/gate#budgets)。

## 比较两次运行

在修改移植版之前和之后，各保存一次运行结果。请使用同一台机器和同一份录制结果。

```sh
rust-anything bench <crate> --json > before.json
# 修改并重新构建移植版，然后再测量一次。
rust-anything bench <crate> --json > after.json
rust-anything bench --compare before.json after.json
```

如果 Rust 每次调用从 80 ns 变成 100 ns，变化就是 +25%。而原实现可能同时从 160 ns 变慢到 200 ns。这样，两次运行都会显示快 2 倍，把 Rust 耗时的变化掩盖掉。

CLI 只读取这两个文件。它按名称对应函数，并列出每次运行中两侧的耗时。新增、删除或失败的函数，用例数为零或有变化的函数，以及无法使用的 Rust 耗时，得到的是一个状态，而不是百分比。如果测量值不是有限数，耗时或加速比会是 null，这时只有那一行会标记为 `invalid_time`。缺少字段仍然会让比较失败。仅凭用例数相等，不能证明输入相同。这项比较不设通过门槛，也不会更新保存的门禁预算。

加上 `--json`，会按函数名的顺序输出各行。每行都有 `fn`、`status`，以及 `before` 和 `after` 各自的数据行（缺少的一侧为 null）。只有比较过的行才有 `change_pct`。请使用普通的 bench 报告，不要使用 `--baseline` 的结果。

## 找出合适的批大小 {#find-a-batch-size}

对于带有[生成的批处理](/docs/concepts/batches)、并且可信的 JS/TS N-API 移植版，可以测量要有多少条数据，批处理才能胜过对原实现的循环。例如，如果你为 `score:text` 构建了批处理，请在 crate 目录中运行：

```sh
rust-anything bench --batch-sweep score
rust-anything bench --batch-sweep score --batch-sizes 1,2,5,10,20 --json
```

报告会在 `original_file` 中写明作为基准的 JavaScript 文件。批大小扫描会导入桥接清单（manifest）中的那个源文件。如果你是用 `record --module` 从编译后的入口点录制的，请确认报告中的文件正是你想计时的那一个。

扫描需要最新的构建产物，以及带指纹的录制结果。它按录制顺序使用对所选函数的全部调用。只有批处理的那个参数可以变化。请给出每个参数，只使用数字、布尔值或字符串，并且只保留成功且没有副作用的调用。如果 `score(text, query)` 的两个参数都在变化，请另外创建一个查询固定不变的基准测试夹具。例如，在一个**单独的测试 crate** 中使用 `record --count 0 --inputs calls.jsonl`，避免覆盖用于验证的主录制结果。

- 默认的大小依次为 1、2、5、10、20、50，以此类推，最后以整份录制收尾。你可以指定最多 16 个不同的大小，都不能超过用例数。每一轮都包含最后那个不满的批次。`tail` 列给出它的长度，正好整除时为零。
- 两条路径都用 `Object.is` 对照录制结果检查每个结果，计时期间也不例外。对于 Rust 的 `bool` 结果，扫描把 N-API 批处理的字节 `0` 和 `1` 读作 `false` 和 `true`。出现其他字节或不一致时，扫描会停止。每个 Rust 分块都要承担打包输入、构造批处理对象和读取结果的开销。跨查询复用的索引，需要单独做基准测试。
- 五次成对试验会轮流让其中一条路径先运行。`--min-ms` 设置每一侧、每个大小的总测量时间，由这几次试验分摊。两列耗时都是中位数，单位是每条数据的纳秒数。加速比是五个成对比值的中位数。
- 只有在该大小以及每个更大的测试大小上，都至少赢四次、加速比的中位数也至少为 1.05×，才会给出推荐。这条经验规则只适用于测试过的输入、大小和机器。没有任何大小符合条件时，`recommended_size` 为 `null`。

MCP 的 `bench` 工具接受 `batch_sweep` 和 `batch_sizes`。这项实验不会改变已保存的单次调用耗时，也不会改变是否启用移植版的决定。[批处理示例](/verify#three-rs)取用了 [Thomas O’Neill](https://github.com/oneilltomhq) 的 [three-rs](https://github.com/oneilltomhq/three-rs) 中的数学运算，放进一个自定义的五参数批处理，计时算法相同。

## 为什么移植版可能更慢

逐条数据调用一次的移植版，每条数据都要付一次桥接开销。决定快慢的因素是：

- **解释型原实现（Python、Ruby）**：调用 Rust 的开销约为 100-300 ns，而 Rust 代码比解释器快得多，所以即使是小函数也能获益。
- **编译型原实现（Go、经过 JIT 的 Java）**：原实现的叶子函数只需 4-90 ns；单次 cgo 调用本身就要约 80 ns，带字符串的 JNI 调用更多。这些语言只有在一次调用完成大量工作时才能获益：请把函数和它的调用方一起移植。
- **C**：没有跨边界的开销；Rust 代码直接与 C 代码比较。

在真实代码上逐次调用的测量结果（[六种语言](/docs/real-world/six-languages)）：

| 语言 | Rust 相比原实现（`bench`，几何平均） | 结论 |
| --- | --- | --- |
| Ruby | **快 4.4 倍**（各函数为 3.6-7 倍） | 上线 |
| Python | **快 1.35 倍**（大多数调用为 1.5-1.9 倍） | 上线 |
| C | 耗时是原来的 1.1 倍：ctype 快 1.1-1.4 倍，glibc 精心调优的 `strtod`、`strspn`、`strcmp` 耗时是原来的 1.4-2.0 倍 | 优化，或把较慢的留在 C 中 |
| Java | 耗时是原来的 5.6 倍 | 移植更大的单元 |
| Go | 耗时约为原来的 25 倍 | 移植更大的单元 |

x18n core 中不改 API 就能迁移的 29 个函数已全部移植：每个门禁都通过，7,925 条录制用例完全一致，而 `bench` 显示，从 JS 调用时移植版比 TS 更慢，因为桥接开销比实际工作还大（[报告](https://github.com/erkamyaman/rust-anything/blob/main/demo/x18n-core/README.md)）。在录制用例上，vercel/ms 的 Rust 移植版逐次调用的耗时是原来的 1.8 倍（[案例研究](/docs/real-world/vercel-ms)）。

## 真正能赢的：把循环迁过去

`profile` 找到热点函数外层的循环，`--batch` 把整个循环迁到 Rust，在全部核心上运行。见[批处理与热点路径](/docs/concepts/batches)。

::: tip 在空闲的机器上测量
请在空闲的机器上运行 `bench`，运行两次，并在每个公布的数字旁注明硬件和核心数。
:::
