---
title: 录制
description: record 在生成的边界用例、语义陷阱、原实现自身的测试和你的输入上运行原实现，并把结果保存为 cases.jsonl。
---

# 录制

```sh
rust-anything record <crate>
rust-anything record <crate> --from-tests -- npx jest      # 或：-- pytest、-- bundle exec rspec、-- go test .
rust-anything record <crate> --inputs extra.jsonl
```

`record` 运行原实现的函数，并把每个函数返回或抛出的结果保存到 crate 的 `cases.jsonl` 中：这就是移植版必须匹配的行为。之后出现的不一致就是行为差异：要修的是移植版，绝不是录制结果。

## 用例从哪里来

- **生成的边界用例**：非 ASCII 字符、emoji、`-0`、`NaN`、期望浮点数的地方传整数，等等（`--count` 设置每个函数生成多少条）。
- 每个参数上的**语义陷阱**：字符串长度与大小写、有符号除法、溢出边界、浮点数的打印格式、map 与排序的顺序。
- 使用正则的文件中，每个函数都有**正则陷阱**：土耳其语的无点 `ı`、开尔文符号、长 s、阿拉伯-印度数字、行分隔符、词尾西格玛、零宽连接符。
- **原实现自身的测试**：`--from-tests -- <test command>` 会录制测试套件对该单元导出函数的每一次调用（TS/JS 支持任何测试运行器，Python 支持 pytest 或 unittest，Ruby 支持 RSpec、Minitest 或任何运行器，Go 支持 `go test`）。之后源码会恢复原样。在 vercel/ms 上，它从 167 个 Jest 测试中捕获了 340 次调用。
- **你的输入**：`--inputs cases.jsonl`，每行一个 `{"fn": name, "args": [...]}`。请加入真实输入（生产环境样本、bug 报告）：把生产环境搞崩的用户输入，很少是生成器能想到的。
- **为罕见条件搜索出的输入**（TS/JS 和 Python）：`record` 会记下原实现中每个条件的判断结果，再改动最接近的输入，去触发还没有任何输入触发过的结果。找到的输入会被录制，并标记为 `"from": {"source": "search"}`。`RUST_ANYTHING_SEARCH_TIME` 设置时间上限，设为 `0` 则关闭搜索。

`--inputs` 中请使用虚构的值，邮箱地址用 `example.com` 的：录制结果是要提交到仓库的。如果输入中有看起来像邮箱地址、银行卡号、私钥或访问密钥的内容，`record` 会给出警告。它只查找这四类，所以没有警告，并不代表里面没有敏感信息。

Python 调用方传 `1` 和传 `1.0` 一样常见，所以录制时，每四条 Python 用例就有一条把整数值作为 int 传入。

凡不是由 `record` 生成的用例，都会在 `from` 字段中保留来源：`--inputs` 的文件和行号；`--from-tests` 的测试名，以及测试文件和行号（Jest 或 Vitest 的测试名、pytest id、unittest 方法、Ruby 示例）；找到它的那次 `fuzz --keep` 的种子和轮次；或者 `fuzz --journal --keep` 所用影子日志中的那一行。没有这个字段的行，就是生成的用例。`diff` 会在每处不一致旁边显示来源，所以从一条失败的用例，可以一路追溯到产生它的测试或输入。

## 没有输入触及的部分 {#what-no-input-reached}

对于 TS/JS 和 Python，`record` 会在最后列出这样的条件：它的某一侧从未被任何录制的输入走到。每个条件都附有它在源码中的位置。移植版在这些地方没有经过比较。请用 `--inputs` 加入一条能走到那里的输入，或者手动检查那一部分。`gate` 会再次列出它们。列表为空，并不代表移植版是完整的。搜索的局限见[输入与取值](https://github.com/erkamyaman/rust-anything/blob/main/docs/inputs.md#inputs-for-conditions-no-input-reached)。

## 类：每一个状态

类（TS/JS 或 Python）就是一个状态机：`get` 返回什么，取决于在它之前的调用。随机的调用序列只能触及其中少数状态，而移植版可能把录制的每一次调用都答对，却仍然停在错误的状态。因此，`record` 会像模型检查器那样探索每个类：

- 从每个构造函数出发，在找到的每个状态下，用一小组共用的参数（`"a"`、`"b"`、`"c"`；`0`、`1`、`2`；联合类型中的每个字面量）调用每个方法。搜索按广度优先进行，所以到达每个状态用的都是最短的调用序列。
- 一个状态，就是实例自己的字段，加上每个调用在这里返回的结果；两条路径如果到达同一个状态，只探索一次。
- 每一次状态转移都会录制，后面再接上一组调用，用来把它到达的状态与找到的其他所有状态区分开。假设一个 LRU 缓存的移植版在 `get` 时忘了把键标记为最近使用：这次 `get` 的结果是对的，之后却会淘汰错误的键。后面接上的调用会让这个差异暴露出来。
- 达到 `--explore-states` 个状态（默认 100）或 `--explore-depth` 次调用（默认 8）时，搜索就会停止，并说明是哪个上限让它停下的。`--explore-states 0` 关闭探索。
- 每一轮 `fuzz` 和 `gate` 的 held-out 检查，都会用由各自的种子生成的参数值重新探索每个类，并把录制结果中没有的内容分别交给原实现和移植版运行，所以只有用其他取值才能到达的状态，也会检查到。

```sh
rust-anything explore <crate>                    # 列出每个状态的最短调用序列及其字段
rust-anything explore <crate> --dot states.dot   # 供 Graphviz 使用的状态图
```

`record` 为每个类打印一行（`Lru: 37 states, 370 transitions, reached by up to 2 calls; 1143 scenarios take every transition and check the state each one reaches`），`gate` 和 `report` 卡片会再次显示它。crate 中的 `explore.json` 可以为每个类指定构造函数的参数和调用的参数、不计入状态的字段，以及各项上限：

```json
{ "Lru": { "ctor": [[2]], "calls": { "get": [["a"], ["b"]] }, "ignore": ["hits"], "states": 200 } }
```

这个思路，也就是对每个可到达的状态做广度优先搜索，为每个状态保存一个指纹和到达它的最短路径，来自 [everystate](https://github.com/mattzcarey/everystate)（用 Rust 编写的 TLA+ 检查器）这样的模型检查器。在这里，原实现的类就是规范。

## cases.jsonl 中的标记

JSON 无法表达 `undefined`、NaN、Infinity、-0 或孤立代理项。结构化的值会携带标记，由生成的 `index.cjs` 转换，辅助函数位于 crate 的 `js.rs` 中：

| 标记 | 含义 |
| --- | --- |
| `{"$undefined": true}` | JavaScript 的 `undefined` |
| `{"$num": "NaN"}` | JSON 无法表示的数字（`NaN`、`Infinity`、`-0`） |
| `{"$utf16": [...]}` | 以 UTF-16 码元给出的字符串，用于孤立代理项 |

`rust-anything cases <crate>` 会汇总一份录制结果，不用自己写脚本处理 `cases.jsonl`：它按函数或类给出用例数、抛出错误的占比和最常抛出的错误；如果一个函数至少有 5 条用例，其中超过三分之一抛出错误，还会给出警告。`--stats` 会加上每个参数取过哪些种类的值（字符串、整数、浮点数、布尔值、null、数组及其元素的种类、对象，或者 `$utf16`、`$bigint`、`$date` 这样的标记）、结果的种类、错误类型，以及标记出现在哪里。`--json` 以 JSON 输出同样的内容，给出原始计数（`cases`、`threw`），不给占比：请用 `threw` 除以 `cases`。每个函数还会按来源统计用例数（`from: generated 120, tests 34`，JSON 中为 `sources`）。

`cases --minimize` 会列出没有带来新内容的用例：与另一行完全相同的重复行，以及参数形态（正负、大小、文本种类、列表顺序、对象的键）和结果都已经被另一条用例覆盖的生成用例。来自测试、输入文件、fuzz 发现和日志的用例会保留，`known-diffs.jsonl` 点名的用例也会保留。如果某条录制用例的确切标识列在 `known-failures.txt` 中，即使它的形态和结果与另一条用例相同，也会保留；而真正重复的行，仍然可以缩减为标识相同的一行。预览不会改动录制结果。`cases --minimize --write` 会删除列出的用例，并更新 `recorded-from.json`，所以 `diff` 和 `gate` 仍然信任这份录制。如果原实现会在两次调用之间保留状态，请改为重新录制。

超出函数约定范围的 C 输入可能让原实现崩溃。C 驱动会在 fork 出的子进程中运行每条用例，并记录 `crash: SIGSEGV`；对这类用例，`diff` 接受移植版的任何行为，因为 C 的行为本身就是未定义的。

## 每条用例运行一次

`record` 对每条用例只运行一次原实现，并保存得到的值。每次运行都会变的结果（时钟、随机数）会按当时的样子保存，任何移植版都无法匹配：请用 `record --pin-clock` 录制（使用 napi 桥接层的 TS/JS，以及 Python），它会在 record、diff 和 gate 期间固定时间和随机数；或者把时间和种子作为参数传入。把每条用例运行两次、把不同之处变成通配符，是 `app record` 为整个应用做的事：见[录制与回放](/docs/whole-apps/record-replay)。

## 录制结果会记住它的原实现

`record` 会保存单元文件的指纹（`recorded-from.json`）。如果原实现之后发生变化，`diff` 会报告录制已过期（即使每条用例都一致，也以退出码 1 结束），`gate` 会一直失败，直到你重新录制，而不是对照原实现过去的行为通过。见 [Diff](/docs/concepts/diff#stale-recordings)。

## TypeScript 的特殊之处

`record` 直接运行 TS 源码：Node 的 resolve 钩子会处理打包工具风格的导入（把 `./errors` 解析为 `./errors.ts`）；仓库中没有安装 npm 包时，可以用 `--resolve-from` 提供；需要转换的 TS（枚举、参数属性）会用 `--experimental-transform-types` 重试。无法直接在 Node 中运行的 TS，可以用 `--module dist/x.mjs` 从构建产物录制，或者使用 `--node-arg=--import=tsx`。

## 数值代码

如果代码中的浮点数很少能逐位一致，请用 `--float-tolerance` 录制。见[浮点容差](/docs/concepts/float-tolerance)。

## 错误消息 {#error-messages}

录制的错误按类型匹配：移植版抛出同一类型、但文本不同的错误，也会通过。如果消息也是约定的一部分（调用方会显示它或检查它），请用 `--messages` 录制：

```sh
rust-anything record <crate> --messages
```

这个设置会随 crate 一起保存，之后 `diff` 和 `gate` 会连消息一起比较：比较的是移植版 `Err("TypeName: message")` 中 `TypeName: ` 之后的文本，也就是调用方看到的消息。`--no-messages` 恢复为只按类型匹配。不加这个标志时，只要录制结果中有错误，`diff` 和 `gate` 就会说明 `error messages not compared: N recorded errors checked by class only`。Go、C 和 Swift 默认就会比较错误的文本。
