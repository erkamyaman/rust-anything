---
title: 门禁
description: gate 定义了移植什么时候算完成：它运行的每一项检查，以及检查失败时如何修复。
---

# 门禁

```sh
rust-anything gate <crate>
```

`gate` 通过，才算完成。它会检查：

- `cargo fmt`、带 `-D warnings` 的 clippy，以及 cargo 测试；
- `unsafe` 必须带 `// SAFETY:` 注释，并且没有任何 `unimplemented!`；
- `anneal`：对于保留了 `unsafe` 的 crate，列出 [Anneal](#anneal) 对它证明了什么；这只是一条警告，除非 `gate-settings.json` 设置了 `"anneal": "require"`；
- 原实现中每个会有意失败的函数（`throw`、`raise`、`error` 结果），都要有一条录制的失败用例。gate 点名缺少哪一个时，请用 `record --inputs` 补上一条；
- `error cases`：原实现中每条没有被任何录制调用走到的错误路径，都会得到一条警告，附上它的文件和行号，以及一个可以从它入手的输入（TS/JS 和 Python）；
- `side effects`：一条警告，点名原实现中直接修改文件、使用网络或启动程序的调用（TS/JS 和 Python）。移植版漏掉其中一个，仍然会通过，所以请手动核对；
- `function results`：如果返回的是函数，只会录制它的名称。函数出现在返回的对象里时，这是一条警告；整个结果就是一个函数时，门禁会失败；
- 原实现中会返回错误的函数，它的移植版里不能有 `unwrap`、`expect` 或 `panic!`。请返回 `Err`；对于原实现也视为不可能出现的状态，请加上 `// INFALLIBLE: <why>` 注释；
- 移植版的行数最多是原实现的 3 倍（另加 50 行，留给导入和签名），除非用户用一条 `[[size]]` 决策及其 ADR 允许这个单元更长；
- 模块能构建，并且每个导出项都在；
- 录制用例在当前生效的比较规则下一致，[已知差异](/docs/concepts/diff#known-diffs)和[已知失败](#known-failures-and-progress)也计算在内。录制结果不能[过期](/docs/concepts/diff#stale-recordings)；
- `batch`：`port.rs` 中自定义的 `<Fn>Index`，必须通过它的 `run` 和 `rank` 与录制用例一致（[批处理](/docs/concepts/batches)），所以即使每条用例都一致，门禁也可能失败；
- `canary`：用改动过的答案回放录制的调用，移植版必须与它不一致。它能抓住那种不去计算、直接返回回放所期望结果的移植版；
- `held-out`：由新种子生成的全新输入、源码中常量附近的输入，以及只改动了一处的录制输入，都必须与原实现一致（TS/JS 的 napi 移植版和 Python 的 PyO3 移植版；`--held-out-cases 0` 关闭它）；
- `literals`：移植版中没有写死录制下来的值；
- `spawns` 和 `runtime`：移植版不会运行原实现，不会启动其他程序，也不会读取录制结果；
- `trust changes`：使用 `--base <ref>` 时，列出当前检出的代码对那些决定门禁检查什么的文件做了哪些改动，并附上这份清单的 SHA-256。只有负责人才能用 `--accept-trust-changes <sha256>` 接受它；
- `tests`：自上一次通过的门禁以来，没有删除任何测试或断言。如果这个文件夹里的上一次门禁是通过的，`.rust-anything/tests.json` 却不见了，`tests baseline` 就会失败；`--accept-missing-baseline "<reason>"` 可以让它通过，并把原因写入结论和审计日志；
- `known failures`：以下两种情况都会失败：`known-failures.txt` 中列出的用例现在通过了，或者自上一次通过的门禁以来新增了条目（直到用 `--accept-known-failures N` 接受）。没有测试基线时（例如全新克隆，或者在 CI 中），列出的每一项都视为新增，在明确接受之前，检查一律按失败处理；
- `budgets`：`gate-settings.json` 中的性能预算，对照同一移植版本最近一次 `bench` 的结果检查；
- `stdlib copies`：原实现调用标准库例程、移植版却手写了一份的地方，默认作为提示列出；在 `gate-settings.json` 中设置 `"block_stdlib_copies": true` 后，则会失败；
- 每个导出项都要有一条录制用例，或者一份豁免（[覆盖率](/docs/concepts/coverage)）；旁边的行数只作参考。对于 TS/JS 和 Python，这一行还会点名原实现中[没有录制输入触及](/docs/concepts/record#what-no-input-reached)的条件。豁免只对当时的那份代码有效：函数一有变化，这一项就会重新打开；
- `lifted`：执行 [`app lift`](/docs/whole-apps/lift) 之后，单元不再有绑定代码，所以 `build`、`api` 和 `behavior` 不会运行，gate 会列出它改为运行了哪些检查。行为由 `app replay` 检查。只要 `rust/app` 还能把用例交给原实现，这项检查就会失败；
- `lockfile` 和 `advisories`（只是警告）：在门禁输出中报告，但不会让门禁失败。

每一项失败的检查都带有一个 `fix`：请先运行它。会放宽检查的选项绝不会出现在 `fix` 里，而是单独列为“only the owner decides”（只有负责人能决定）。

## 读懂门禁的回答

即使有些检查没有运行，门禁也可能通过，所以它最后会说明目前知道了什么：

```
Matches the original on everything tried. Not shown by these tests: 1 error path (levy at src/ledger.ts:5).
  tested    200 recorded calls, 150 new inputs
  unknown   1 error path (levy at src/ledger.ts:5): no recorded call reached it
  unknown   bench budgets for 1 function: not timed
  rests on  float tolerance 1e-9
This is a test result, not a proof. Other inputs may differ.
```

第一行会指出这些测试没有证明的内容，最多三项。启用移植版之前，请先看清它们。

`gate --json` 在 `answer`、`say` 和 `claims` 中给出同样的内容。每条 claim 都标明了级别：`tested` 表示在特定输入上比较过，`unknown` 表示没有运行。`--summary-file FILE` 会以 Markdown 形式追加这份回答，例如追加到 `$GITHUB_STEP_SUMMARY`；这个文件必须在 crate 之外。

## 在 CI 中与基础分支比较

全新克隆没有更早的门禁可供比较，所以一个分支可能删掉测试或减少录制用例，却没有人注意到。请告诉 gate 这个分支是从哪个提交开始的：

```sh
rust-anything gate ./port --base origin/main
```

每一处让门禁更容易通过、或者改变比较对象的改动，都会让 `trust changes` 检查失败，直到负责人接受这份确切的清单。请把接受的摘要值保存在仓库变量中，分支无法修改那里的内容。

## 在 CI 中发布检查结果

请保留 gate 的退出状态，这样检查失败时，作业仍然会失败。把 CI runner 配置为即使失败也收集 `gate.xml`，作为 JUnit 报告。

```sh
status=0
rust-anything gate ./port --json > gate.json || status=$?
rust-anything gate --junit-from gate.json > gate.xml || exit 1
exit "$status"
```

每一项检查对应一个测试用例。XML 中只有检查的名称和结论。详细信息和修复建议可能包含录制的输入，所以请不要公开这个 JSON。转换器只读取保存的文件，不加载移植版。只要报告有效，即使其中有检查失败，转换也会成功。报告缺失、格式错误或前后矛盾时，转换会在写出任何 XML 之前失败。

每次只转换一份报告，大小不超过 8 MiB。也可以转换保存下来的 `./port/.rust-anything/last-gate.json`。这个文件描述的是最近一次运行，并不能说明移植版在那之后有没有变化。

## 审查已知差异

请审查 `known-diffs.jsonl` 中每个新增或被替换的条目。即使总数不变，替换也需要审查。如果之前的基线只记录了数量，升级之后请把所有条目审查一遍。只有在认可这些改动之后，才使用 `gate` 打印出的那条确切的 `--accept-known-diffs N`。

## 已知失败与进度 {#known-failures-and-progress}

`known-failures.txt` 列出移植版目前还不匹配的录制用例（[Diff](/docs/concepts/diff#known-failures)）。列在其中的用例失败时，不会让 `behavior` 失败，这项检查的那一行会说明搁置了多少条已知失败。自上一次通过的门禁以来新增的条目会失败，直到用 `--accept-known-failures N` 接受。如果没有 `.rust-anything/tests.json`（例如全新克隆，或者在 CI 中），就没有可信的比较对象：列出的每一项都视为新增，所以 `known failures` 检查会失败，并打印需要接受的确切数量。使用这个标志之前，请先审查列表；例如，五个有意保留的条目需要 `--accept-known-failures 5`。列在其中、现在却通过了的用例，同样会让检查失败，直到删掉它那一行。每次门禁都会打印 `progress`，也就是总数中通过、已知失败和失败的用例各有多少，并连同时间和 commit 追加到 `.rust-anything/progress.jsonl`（保留最近 100 次运行）：

```sh
rust-anything gate <crate> --history          # 最近几次运行的计数，不运行门禁
```

## 预算 {#budgets}

crate 中的 `gate-settings.json` 规定移植版最多可以慢到什么程度。每项预算指定一个函数或类，`*` 适用于没有单独指定预算的函数和类：

```json
{ "budgets": { "slugify": { "max_times_original": 1.5, "max_ms": 0.05 }, "*": { "max_times_original": 2 } } }
```

类的预算使用类名。如果保存的 bench 结果中没有这个类的数据行，gate 会报告这项预算没有计时。`max_times_original` 是移植版耗时与原实现耗时的比值，`max_ms` 是移植版每次调用的耗时（毫秒），两者都包含桥接开销。`bench` 把各行数据保存在 `.rust-anything/last-bench.json` 中；如果它们是在同一移植版本上测得的，`gate` 就据此检查预算。gate 自己从不运行 `bench`：没有当前版本的测量结果时，它会说明预算没有检查。字段名拼错，或者为该单元没有移植的函数或类设置预算，都会让检查失败。

## 手写的标准库副本

手动按最后一个 `.` 切分文件名的移植版，在 `..png` 或 `.bashrc` 上，结果通常与原实现的 `path.extname` 或 `File.extname` 不同。当原实现调用了这类例程（取文件扩展名或文件名、拼接路径、去除空白、忽略大小写比较、URL 编码、按进制解析整数），而移植版手写了一份时，`gate` 会指出移植版的文件和行号、原实现的调用，以及两者通常在哪些输入上不同。请用 `record --inputs` 加入这些输入，或者改用一个与原实现的例程行为相同的 crate。在 `gate-settings.json` 中设置 `"block_stdlib_copies": true` 后，这类发现会让门禁失败。

## Anneal

gate 检查移植版是否与原程序一致。[Anneal](https://github.com/google/anneal) 则对照用 Lean 4 编写的规范来证明 Rust 代码，例如证明某个 `unsafe` 块对规范允许的每个输入都没有未定义行为。为了速度或 FFI 而保留 `unsafe` 的移植版，可以两者兼得。

当 crate 中有 `unsafe`（并带有 `// SAFETY:` 注释）、安装了 `cargo anneal`、机器是 x86-64 Linux，并且 crate 中有 `anneal/request.json` 以及配套的 `Spec.lean` 和 `Proof.lean` 时，gate 会运行：

```sh
cargo anneal verify --request anneal/request.json --receipt-out .rust-anything/anneal-receipt.json
```

并把结果打印在 `unsafe` 之后的 `anneal` 行中：

```text
pass  unsafe      1 unsafe use, with a `// SAFETY:` comment
pass  anneal      warning: not supported for this code: port::double: body mixes reference and raw-pointer locals, ...
```

这一行会显示 `verified`、`not supported for this code`（Anneal 不接受某种写法，会连同所在的函数一起列出）、`failed` 及最先出现的几条错误，或者 `could not run`。Anneal 还处于 alpha 阶段：目前它能验证 Rust 的一个标量子集，对切片和裸指针有一个实验性的 profile，并且只能在 x86-64 Linux 上运行。因此，这一行只是警告，绝不会让门禁失败，除非 crate 的 `gate-settings.json` 这样规定：

```json
{ "anneal": "require" }
```

这样设置之后，只要结果不是 `verified`，`anneal` 就会失败；没有安装 Anneal 或缺少 `anneal/request.json` 时也会失败。`"anneal": "off"` 会隐藏这一行和相关提示。没有安装 Anneal 时，gate 会附上一条提示，建议使用它。Anneal 的运行时间上限与 cargo 相同（`RUST_ANYTHING_COMMAND_TIMEOUT` 可以提高它）。`RUST_ANYTHING_ANNEAL` 指定一个代替 `cargo-anneal` 运行的程序，例如一个在 macOS 上通过 Linux 容器运行它的脚本；这时 gate 会跳过平台检查。

要开始编写证明文件，请在 crate 中运行 `cargo anneal init --proof-dir anneal`；完整的 `request.json` 见 `cargo anneal skill --example`。`cargo anneal verify` 的 `--manifest-path` 形式不接受带有依赖、`[profile]` 或 `[lints]` 表的 crate，而桥接出来的 crate 通常都有这些，所以请求中列出的是移植版自己的文件。

## 然后汇报，并等待

门禁通过后，工作流技能会让智能体汇报改动了什么（文件、函数、桥接层、批处理）、门禁的输出、diff 计数和基准测试数字、遗留的行为差异或风险，以及规划中还剩下什么，然后等待批准，再开始下一个单元。
