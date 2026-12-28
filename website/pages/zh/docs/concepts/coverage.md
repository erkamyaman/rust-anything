---
title: 覆盖率
description: 如何查看录制输入的多样性、录制期间运行到的源码行，以及门禁对未测试导出项的检查。
---

# 覆盖率

`diff` 通过时，其中可能包含你在 `known-diffs.jsonl` 中批准过的差异。除了一致的用例，也请检查这些例外。用 `coverage` 可以看到录制用到了哪些输入，以及该在哪里补充用例。

## 查看录制的输入

`coverage` 命令检查一个单元的录制结果中已有的输入。它报告输入的形态、重复项、类调用和错误数量，不运行移植版，也不测量源码行。

完成[首次移植的录制演练](https://github.com/erkamyaman/rust-anything/blob/main/docs/examples/first-port.md)之后，请运行下面的命令。

```sh
rust-anything coverage rust/check-rs
```

它能让你看到录制结果中有哪些种类的调用。数值范围请根据你需要保留的行为来选择。

### 查看数值缺口

数值方面的例子，请使用 [Thomas O’Neill](https://github.com/oneilltomhq) 的 [three-rs](https://github.com/oneilltomhq/three-rs) 中 `sampleCurve` 的录制结果。请先按[验证步骤](https://github.com/erkamyaman/rust-anything/blob/main/docs/examples/three-rs/README.md#reproduce)准备好环境。验证指南运行的是：

```sh
rust-anything coverage "$VERIFY_DIR/bridge" \
  --interval sampleCurve:0:0:1 --interval sampleCurve:1:0:1 --interval sampleCurve:3:0:1
```

每个 `--interval` 的格式都是 `FUNCTION:INDEX:LOWER:UPPER`。索引是录制参数从零开始的位置：`0` 是第一个参数，`1` 是第二个，以此类推。下限和上限这两个数字界定要检查的有限范围；这里的边界是 `0` 和 `1`。报告会区分端点值、严格位于区间内部的值，以及区间之外的值。这里选择的位置，依据的是[验证指南中的说明和示例](https://github.com/erkamyaman/rust-anything/blob/main/docs/verification-confidence.md#find-a-gap-in-recorded-inputs)。

在这个例子中，最初的 449 次曲线调用里，只有 33 次的时间值严格位于 (0, 1) 之内，其中又只有五次的两个 x 坐标也都在 [0, 1] 之内。加入 504 个探测输入后，这三个数字分别增加到 953、537 和 509，但第一个 x 坐标最高的四分之一范围内，仍然没有内部样本。接下来值得加入的输入，是一次把这个坐标设为 `0.9`、并让时间取 `0.5` 这类内部值的调用。请保留之前的录制结果，这样才能比较新输入带来了什么。

输入多样性、源码行覆盖率和门禁的导出项检查，回答的是不同的问题：

- **输入多样性**描述录制的调用：出现过哪些参数形态和数值区域，包括重复项、类调用和错误。缺口提示了下一个值得加入的输入，但不能证明漏掉了某条代码路径。
- **源码行覆盖率**测量录制期间运行了原实现的哪些行。对于 TypeScript/JavaScript，`record` 用 V8 的覆盖率数据测量；对于 Python，3.12 及更高版本使用 `sys.monitoring`（更早的版本使用 `sys.settrace`）。其他语言目前还不测量。`gate` 会打印运行到的行所占的比例，以及遗漏行数最多的文件，仅供参考，从不单凭行覆盖率判定门禁失败。
- **门禁的导出项检查**会在该单元的某个导出项既没有录制用例、也没有豁免时失败。它的 `fix` 给出两条出路：为它列出的每个导出项录制一条用例（`record --inputs`）；或者，对于不需要用例的导出项，在仓库中运行 `rust-anything obligations waive <id> --reason "<why>"`。

在 Fuse.js 上，这些用例运行了该单元所导入代码中 81% 的行（[项目状态](/docs/project/status)）。

## 提高覆盖率

用例从未运行到的行，就是没人检查过的行为。可以用以下方式运行到它们：

- `record --from-tests -- <test command>`，录制原实现自身测试套件发出的每一次调用；
- `record --inputs`，使用能走到生成用例遗漏路径的真实输入（结构化参数、领域相关的字符串）。

见[录制](/docs/concepts/record)和[它捕获不到什么](/docs/concepts/limits)。
