---
title: Diff 与已知差异
description: diff 在 Rust 实现上回放每一条录制用例。known-diffs.jsonl 记录有意为之的差异，过期的录制结果会让门禁失败。
---

# Diff 与已知差异

```sh
rust-anything build <crate>
rust-anything diff <crate>                     # 必须是 N/N
rust-anything diff <crate> --json
rust-anything diff <crate> --all               # 列出每一处不一致，而不只是前 20 处
```

`diff` 按原实现调用方的调用方式，在构建好的 Rust 模块上回放 `cases.jsonl`，并列出不一致之处。不一致就是行为差异：要修的是移植版，绝不是录制结果。

```
comparison: exact
199/200 cases match
1 distinct difference in 1 case:
     1  5c1f3a90  fuzzyScore: return $ (value)
- fuzzyScore("b😀", "a😀b😀c"): expected {"ok":1997}, got {"ok":1998}
  at return $ (value): expected 1997, got 1998
```

`comparison:` 这一行最先出现，说明结果比较得有多严格。每个 distinct difference 把最先在同一位置出现差异的失败用例归为一组，并给出用例数和一个短 id，所以修复一处往往能解决许多用例；不一致下方的 `at` 行，说明结果中最先出现差异的位置。

如果从两个值能看出可能的原因，分组也会点明：浮点舍入、整数与浮点数、数字写成了文本、null 与 undefined、undefined 与缺失、空白字符、字母大小写、unicode、错误类型或错误消息。每组打印一条示例用例，最大的组排在最前。如果不一致的用例来自测试、输入文件或 fuzz 的发现，会在 `from` 行中注明（`from tests "parses hours" (test/ms.test.ts:12)`），`--json` 中也有同样的 `from`。`diff` 只列出前 20 处不一致，`--all` 列出全部；分组的计数则始终包含所有不一致。

## 已知失败 {#known-failures}

移植可以一个函数一个函数地落地。请把移植版目前还不匹配的用例列在 `<crate>/known-failures.txt` 中，每行一个 `<function> <case>`，其中的 case 就是 `diff --redact` 打印的哈希：

```sh
rust-anything diff <crate> --write-known-failures   # 列出目前失败的每条用例
rust-anything diff <crate> --prune-known-failures   # 删除现在已经通过的行
```

列在其中的用例失败时，计为已知失败，而不是失败，`diff` 会打印 `Progress: passing 80, known-failing 15, failing 5 of 100 cases`。列在其中的用例一旦通过，`gate` 就会失败，并指出该删除哪一行，所以这份清单只会越来越短。见[门禁](/docs/concepts/gate#known-failures-and-progress)。

## 已知差异 {#known-diffs}

有时移植版本来就应该不同：用户希望它修复原实现的某个 bug。请先询问，然后在 `<crate>/known-diffs.jsonl` 中为每条用例添加一行：

**known-diffs.jsonl**
```json
{"fn": "...", "args": [...], "actual": ..., "reason": "..."}
```

`fn`、`args` 和 `actual` 从 `diff --json` 中复制。之后，这条用例只有得到完全相同的结果时才算通过；一旦它不再有差异，`gate` 就会失败，这时请删除这一行。

## 过期的录制结果 {#stale-recordings}

`record` 会在 `recorded-from.json` 中保存原单元文件的指纹。如果原实现之后发生变化，`diff` 会报告录制已过期（即使每条用例都一致，也以退出码 1 结束），`gate` 会一直失败，直到你重新录制，而不是对照原实现过去的行为通过。如果 `gate` 提示录制结果已过期，请先重新录制，再继续移植。

## 移植停滞时

`diff` 会跨构建跟踪进度。当它提示移植已经停滞（它的 `trend.stalled`：连续三次修改 `port.rs`，都没有新增一致的用例）时，请停止修改。剩下的不一致可能需要只有用户才知道的规则，或者这些函数暂时留在原实现中。

## 错误

两侧都抛出错误时，只要错误类型相同，就算一致；Rust 的 panic 绝不会与录制的错误一致，只有 Swift crate 例外：在那里，panic 就是 trap，与录制的 trap 一致（也只与 trap 一致）。用 `--messages` 录制的 crate 会连消息一起比较，Go、C 和 Swift 默认也会比较。否则 `diff` 会说明有多少条录制的错误只检查了类型。见[录制](/docs/concepts/record#error-messages)。

## 浮点容差

如果 crate 是用 `--float-tolerance` 录制的，`diff` 会使用这个容差；在 `diff` 上加 `--float-tolerance`，可以为单次运行覆盖它。见[浮点容差](/docs/concepts/float-tolerance)。
