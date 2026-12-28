---
title: 核心闭环
description: profile、analyze、bridge、record、port、diff、bench、shadow 和 gate。每个单元都要经过的步骤。
---

# 核心闭环

每一次移植，从一个热点函数到整个应用，都要一次一个单元地经过相同的步骤。只有 `gate` 通过，移植才算完成。

rust-anything 如何校验移植版、它的各个命令如何做决定，以及它的局限在哪里。返回 [README](/)。

## 工作原理

```
profile ──> analyze ──> bridge ──> record ──> port.rs ──> diff ──> bench ──> shadow ──> gate
 where the    what to     the Rust   what the    you or      every     faster?    both side   done means
 time goes    port first  crate and  original    your agent  recorded  the        by side in  this passes
                          wrapper    does        write it    case      verdict    production
```

`record` 在边界用例和你自己的输入上运行原实现，并保存每次调用返回或抛出的结果。`diff` 把 Rust 移植版与这份录制结果比较。切换调用方之前，请在 `gate` 的报告中查看[例外和被跳过的用例](#what-loosens-a-verdict)。[只有两个输入的演练](https://github.com/erkamyaman/rust-anything/blob/main/docs/examples/first-port.md)展示了如何修复一处不一致，再用同样的输入重新检查。整个过程中，调用方始终使用原有的 API。

`diff` 会把录制结果的一份独立副本交给驱动程序：对于 TypeScript/JavaScript 和 Python，通过标准输入传入，并在加载移植版之前读完；对于其他语言，则是一个私有文件。即使有人临时改动原文件、之后又改回去，也改变不了那份副本中的预期结果。函数需要一个参数数组，没有参数的调用也要写 `[]`。类的场景需要构造函数的参数，以及每次调用的方法名和参数数组。

应用例外之前，`diff` 会检查每处不一致是否都对应一个录制过的输入。如果驱动程序报告了两次 `f(1)`，录制结果中就必须有两次对 `f(1)` 的调用。对 `f(2)` 的调用不能用来解释第二次失败。缺失的导出项仍然会失败，即使它的输入出现在某个例外文件中。每份自定义批处理的报告都必须指明预期的函数和索引，并涵盖它们的全部录制用例。

停滞警告比较的是相同条件下对 `src/port.rs` 的各次修改。只要录制结果、比较设置或允许的差异有变化，就会开始一段新的趋势，即使用例数没有变。只修改某条例外的原因，趋势会延续。升级之后的第一次运行，如果旧的历史记录缺少比较所需的信息，也会开始一段新的趋势。

整个应用也会一个单元一个单元地走同一个闭环，只是外面多了一层检查整个程序的框架（[迁移整个应用](/docs/whole-apps/overview)）：

```
analyze --whole-app ──> app record ──> app front-door ──> per unit: the loop above, then app wire ──> app lift
 shape, every           what the app    Rust owns the       gate passes, so the unit answers in         pure Rust,
 dependency, the        does from the   entry point; the     Rust: replay 100%, fallback rate down      checked by
 decisions to make      outside         original answers                                                replay
```

## 核心闭环

| 步骤 | 命令 | 作用 |
| --- | --- | --- |
| 一步到位 | `rust-anything go --agent claude -- python3 app.py` | 从头到尾走完热点路径的闭环：做性能分析，选出最外层的可移植函数（在 `profile` 建议批处理的地方使用批处理），把它桥接到 `rust/<function>-rs`，录制生成的用例以及这次运行发出的调用，把 `src/port.rs` 交给智能体（`claude`、`codex`，或任何从 stdin 读取提示词的命令；不加 `--agent` 时，它会写出 `TASK.md` 并停下），然后执行 build、diff、gate 和 bench；只有全部通过，而且按调用方的调用方式移植版并不更慢时，才会 `enable`（否则它会指出速度要从哪里来：应当从循环中调用的批处理类，或者应当一起移植的调用方）。手动移植之后，请再运行一次：已完成的步骤会保留 |
| 从哪里找起 | `rust-anything projects ~/work` | 列出给定文件夹中的项目，最多深入三层（`--depth`），不运行也不改动任何东西。含有 `.git` 或 `package.json` 之类项目文件的文件夹就是一个项目；项目内部的内容不再单独列出，也不跟随链接。每一行给出语言、`analyze` 的单元数（所有单元，包括演示）、在它的文件中找到的最多 10 条命令，以及下一步。`--results FILE` 会加上用 `worth-it --json` 保存的结论：只要源文件的指纹没有变，它就有效 |
| 是否值得 | `rust-anything worth-it <repo> -- python3 bench.py` | 把工作负载运行一次，给出这次运行以及 `go` 会接受的每个函数的[类别](/docs/concepts/worth-it#classes) |
| 0. 性能分析 | `rust-anything profile <repo> -- node bench.mjs` | 在对应语言的性能分析器（node、cProfile、`go test` pprof、JFR、Ruby tracer）下运行真实工作负载：按包含子调用的时间列出热点函数、它们的调用方，以及哪些循环适合批处理；标出已经编译过的代码（numba、Cython、JAX），Rust 在这些地方收益很小；也标出花在等待上的时间（子进程，在 Python 中还有 sleep、套接字、锁、队列和线程 join），移植缩短不了它；它会说明这次运行有多长，太短时给出警告；占比不到 5% 的函数，以及不足 100 ms 的运行中的任何函数，都不会得到 “port it”（移植它）的建议 |
| 1. 规划 | `rust-anything analyze <repo>` | 单元、移植顺序、带 `file:line` 的风险、每个单元的桥接层、依赖与 crate 的匹配程度、最适合先移植的单元及其入选理由、公共 API；默认只看对外发布的代码，可以用 `--package`、`--include`、`--exclude` 来选择；`--whole-app` 还会加上入口点和应用形态、每个依赖（导入的或声明的）及其对应的 crate、迁移块（相互导入的单元一起迁移），以及带推荐答案的编号决策项 |
| 2. 桥接 | `rust-anything bridge <repo> <unit>` | 生成带绑定代码的 crate（`lib.rs`，以及源语言加载的包装层）和待移植的桩函数（`port.rs`）；`--batch fn:param` 会添加一个把大量 `param` 值留在 Rust 中的类；`--as-json T` 把应用只用来装数据的类型参数作为 JSON 值桥接 |
| 3. 录制 | `rust-anything record <crate>` | 在生成的边界用例（非 ASCII 字符、emoji、`-0`、`NaN`、期望浮点数的地方传整数，等等）和每个参数的每一种语义陷阱（字符串长度与大小写、有符号除法、溢出边界、浮点数的打印格式、map 与排序的顺序）上运行原实现；对于 TS/JS 和 Python，还会使用源码中常量附近的输入（[取哪些值](https://github.com/erkamyaman/rust-anything/blob/main/docs/inputs.md)），以及为其他输入都没有触及的条件找到的输入（[怎么找](https://github.com/erkamyaman/rust-anything/blob/main/docs/inputs.md#inputs-for-conditions-no-input-reached)），点名仍然没有触及的条件，并保存 `cases.jsonl`；如果 `--inputs` 用例的某个字符串参数里是 JSON，或者是 base64、base64url 编码的 JSON，还会为其中的每个值生成改动后的用例，再按同样的方式编码回去（JS、Python 等能解析的各种日期写法、数字、字符串）；`--from-tests -- npx jest`（或 `-- pytest`）还会录制原实现自身测试套件发出的每一次调用；`--float-tolerance 1e-9` 让数值代码中相差在这一比例之内的浮点数视为一致；`--pin-clock`（使用 napi 的 TS/JS，以及 Python）会为原实现和移植版设置 `TZ=UTC`，并在 record 和 diff 期间固定时钟和随机数（JS 中的 `Date.now()`、`new Date()`、`Math.random`；Python 中的 `time.time()`、`time.time_ns()`、`datetime.now()`/`today()`、`datetime.utcnow()`、`date.today()`、`random` 和 `uuid.uuid4()`），`src/port/pinned.rs` 则为移植版提供同样的值（`pinned::now_ms()`、`pinned::now_secs()`，`pinned::random()` 对应 `random.random()`，`pinned::randbelow()`/`getrandbits()` 对应 `randint`、`randrange`、`choice` 和 `shuffle`，`pinned::uuid4(real)` 对应 `uuid.uuid4()`，其中的 `real` 在生产环境中生成 UUID；如果 UUID 是在导入模块时生成的，则用 `pinned::import_uuid4(real)`；较旧的 `pinned.rs` 没有它：请删除该文件，再用之前的选项和输入重新运行 `record --pin-clock`，包括 `fuzz` 保留下来的输入：录制时不带上它们，就会丢掉这些用例）。对于 TS/JS、Python、Ruby、Go、Java、Kotlin、PHP 和 C# 的函数，它还会保存每次调用除了返回之外做了什么：调用之后的参数（`args_after`，只在参数有变化时）和写到标准输出的内容（`stdout`），并标上 `"post": true`（[一次调用会比较哪些内容](https://github.com/erkamyaman/rust-anything/blob/main/docs/how-it-works.md#what-a-call-is-compared-on)）；对于 TS/JS 或 Python 的类，则会做状态探索：在这个类能到达的每个状态下调用每个方法，录制每一次状态转移，后面再接上一组调用，用来把它到达的状态与其他每个状态区分开（`--explore-states`、`--explore-depth`；[类的每一个状态](#every-state-of-a-class)）。它会按函数打印用例数、抛出错误的用例数和最常见的三种错误；如果某个函数有超过三分之一的用例抛出错误，还会给出警告。`recorded-from.json` 保存命令行和运行命令时所在的文件夹（`invocation`）、运行时（对于 TS/JS，还有 V8、ICU、Unicode、tz 和 CLDR 的版本，以及 `Intl` 的区域设置）、时区和区域设置变量；`record --again <crate>` 会再次运行那条命令；凡不是由它生成的用例，都会在 `from` 字段中保留来源（`--inputs` 的文件和行号；`--from-tests` 的测试名和 file:line，它也能用 `-- bundle exec rspec` 捕获 Ruby 测试套件；或者 `fuzz` 的种子和轮次） |
| 3. 用例 | `rust-anything cases <crate>` | 录制结果里有什么：按函数给出用例数、抛出错误的用例数和最常抛出的错误；`--stats` 会加上每个参数以及数组参数中各元素的种类、结果的种类、错误类型，以及每种编码标记（`$utf16`、`$num` 等）出现在哪里；它按来源（生成、输入、测试、fuzz、影子）统计每个函数的用例数；`--minimize` 列出没有带来新内容的用例（完全重复的用例，以及参数形态和结果都与另一条用例相同的生成用例），`--minimize --write` 会删除它们，同时让录制结果保持可信 |
| 3. 状态探索 | `rust-anything explore <crate>` | 列出单元中 TS/JS 或 Python 类能到达的每个状态，各自给出最短的调用序列和字段；还有每个方法带来的状态转移和新状态、每次调用都抛出错误的状态，以及没有任何调用能区分的状态对；`--dot` 把状态图写入一个新文件，供 Graphviz 使用，`--json` 输出全部内容。它不改动任何东西：`record` 会录制同样的探索 |
| 3. 构建 | `rust-anything build <crate>` | 构建 Rust 侧：`.node`、wasm 包、Python 扩展或共享库 |
| 3. Diff | `rust-anything diff <crate>` | 按原实现调用方的调用方式，在 Rust 上回放录制用例；列出每处不一致以及最先出现差异的位置（`return`、`throw` 或 `call N`，`$.items[2].name` 这样的 JSON 路径，差异的种类；如果是文本，还有那个字符和少量上下文），并归纳出各种不同的差异，用一个稳定的短 id 标明各覆盖多少条用例，所以由一个 bug 造成的 40 条失败用例只显示为一行；保存的 `.rust-anything/last-diff.json` 会留下前 20 处不一致，以及每组最多 3 处，所以有几百条用例的分组仍然可以查看；抛出的错误按类型匹配，如果单元是用 `record --messages` 录制的，还会匹配消息；对于 TS/JS、Python、Ruby、Go、Java、Kotlin、PHP 和 C# 的函数，还会比较调用之后的参数和打印的内容（差异的位置显示为 `arguments after the call` 或 `stdout`）；`--redact` 只以形态打印这一切（类型、长度和未加盐的 FNV-64 哈希，不含值或参数）。这并不是匿名化：短的或容易猜到的值（小列表、ID、密码），可以通过逐个尝试候选值，从哈希反推出来，所以把它贴到任何公开的地方之前，请先读一遍。不一致还会按可能的原因分组（浮点舍入、整数与浮点数、null 与 undefined、空白字符、字母大小写、unicode、错误类型、只有错误措辞不同、Go sentinel、Rust panic），每组给出一个例子；每处不一致都会显示它的用例从哪里来，`--all` 列出每一处不一致，而不只是前 20 处；列在 `known-failures.txt` 中的用例计为已知失败（[gate 拒绝计入的内容](#what-gate-refuses-to-count)） |
| 3. 模糊测试 | `rust-anything fuzz <crate>` | 用新种子生成的全新输入（`--seed`、`--cases`、`--time`）分别运行原实现和 Rust，录制过的 JSON 和 base64 JSON 字符串参数也包括在内，其中的值会随机改动；报告录制遗漏了什么，`--keep` 会把这些用例加入录制；每个类的状态也会用由这一轮种子抽取的值重新探索（`--explore-states`、`--explore-depth`）；`--generator <command>` 改为从你自己的程序获取每一轮的输入（[用你自己的输入做模糊测试](#fuzz-with-your-own-inputs)）；`--journal <file>` 则回放影子模块写入日志的调用，每次调用都在原实现上运行两遍，只比较两遍结果相同的那些，`--keep` 会追加移植版仍然答错的调用 |
| 3. 基准测试 | `rust-anything bench <crate>` | 在原实现和 Rust 上为录制用例计时，包含桥接开销 |
| 3. 分析移植版的性能 | `rust-anything profile --hotpath <crate>` | 在 Rust 中直接用移植版回放录制用例，不经过桥接层，由 [hotpath](https://hotpath.rs) 测量 `port.rs` 和 `port/` 中的每个函数：调用次数、平均值、p95 和包含子调用的总时间，以及每个函数自己分配的字节数。它会在 `target/hotpath` 中构建一份带测量代码的副本，crate 本身保持不变。异步函数，以及参数类型无法从录制的 JSON 构造出来的函数（没有 serde `Deserialize`），会列为未回放；参数无法解码、不对应任何被回放的函数，或者发生 panic 的用例，会单独计数 |
| 3. 基准测试 | `rust-anything bench <crate>` | 在原实现和 Rust 上为录制用例计时，包含桥接开销；如果录制是在另一个运行时下完成的，会加以提示；各行数据保存在 `.rust-anything/last-bench.json` 中，`gate` 据此检查 `gate-settings.json` 中的预算 |
| 4. 影子运行 | `rust-anything shadow <crate>` | 可直接替换的模块，同时运行两者，返回原实现的结果，并报告不一致；TS、Python、Go 和 Ruby 用 `RUST_ANYTHING_MODE=old\|shadow\|new` 切换，Java 和 Kotlin 用 `-Drust-anything.mode=old\|shadow\|new`，C 则完全没有开关，它的影子始终返回原实现的结果。不支持 PHP、C#、PowerShell 和 Swift：`shadow` 会拒绝它们，并说明应该改用什么做法。对于 TS/JS 和 Python，`--sample 0.1` 只比较一部分调用，`--until YYYY-MM-DD` 在那一天（UTC）过后停止比较，`--side-effects send,charge` 让这些导出项只在原实现上运行，`RUST_ANYTHING_SHADOW_JOURNAL=<file>` 把每次不一致的函数调用追加到该文件，供 `fuzz --journal` 使用（类方法或构造函数中的不一致会打印出来，但不写入日志）。如果 TS/JS 或 Python 单元已经用 `enable` 启用，对它的调用就不会比较，而是计为 `alreadyRust`（Python 中为 `already_rust`），所以请先运行 `disable` |
| 5. 门禁 | `rust-anything gate <crate>` | fmt、clippy `-D warnings`、测试、`unsafe` 审计（对于保留了 `unsafe` 的 crate，还有一行 [Anneal](#what-gate-refuses-to-count)，除非 `gate-settings.json` 作出要求，否则只是警告）、没有未移植的内容、原实现中每个会有意失败的函数都有一条录制的失败用例、在原实现返回错误的地方没有 `unwrap`/`expect`/`panic!`（除非标上 `// INFALLIBLE: <why>`）、构建、API、行为（`known-diffs.jsonl` 中没有已经不再有差异的条目）、留出的输入（由新种子生成的全新输入，以及各只改动一处的录制参数；`--held-out-cases N`，`0` 则关闭；见 [gate 拒绝计入的内容](#what-gate-refuses-to-count)）；录制结果既没有过期（`record` 之后，原实现或它导入的某个文件有变化），也没有被改动（录制用例被编辑或删除；`fuzz --keep` 追加的用例没有问题），没有缺少它的 `recorded-from.json`（缺少时一律按失败处理），不比上一次通过门禁时更小，也没有因为 `record` 未能录制某些输入而不完整；`accepted diffs`（自上次通过以来新增的已知差异，或者已知差异超过用例的十分之一）、`runtime`（移植版运行、加载或链接了自身之外的东西）、`spawns`（移植版自己的 Rust 代码启动了其他程序）、规模（不超过原实现行数的 3 倍加 50 行，或者不超过[规模决策](#a-larger-port-by-decision)为该单元允许的 `max`），以及[防作弊检查](#what-gate-refuses-to-count)。它还会报告覆盖率（录制用例运行了原实现的多少行，适用于 TS/JS 和 Python）；`Cargo.lock` 缺失或过期，以及安装了 `cargo deny` 或 `cargo audit` 时它们给出的安全公告，都只给出警告，不会失败。如果录制时的运行时或时区与这次运行的不同（时区指 `TZ`，没有设置 `TZ` 时则是机器的时区），或者某个 TS/JS 单元会读取本地时间，而它的录制用例全都在同一个时区中运行，它会给出提示，不会失败。`known-failures.txt` 中的用例现在通过了、通过门禁之后测试基线却不见了，或者超出了 `gate-settings.json` 中的预算，它同样会失败；它会列出手写的标准库例程副本；`gate --history` 会打印最近几次运行中通过、已知失败和失败的计数 |
| 自检 | `rust-anything selftest` | 检查校验本身：在一个临时文件夹中，针对一个很小的内置原实现，植入错误的移植版并篡改录制结果，要求 `diff` 或 `gate` 拒绝其中的每一个，并放行正确的移植版；逐一打印植入的 bug，以及它有没有被抓住（[校验本身可靠吗？](https://github.com/erkamyaman/rust-anything/blob/main/docs/how-it-works.md#does-the-checking-work)） |
| 6. 切换 | `rust-anything enable <crate>` / `disable <crate>` | 为每个调用方启用已通过门禁的 TS/JS、Python 或 PowerShell 移植版，也可以再停用它，逐字节恢复原样（[启用与停用移植版](/docs/concepts/switch)） |
| 7. 报告 | `rust-anything report <crate>` | 为 Pull Request 生成 `report/REPORT.md` 和 `report/card.svg`：一致的录制用例数、`bench` 得出的加速比、回退率、是否已启用、所用的机器和它的核心数。“What was checked”（检查了什么）和 “Not known”（未知的内容）来自最近一次 `gate`，而且只有当它针对的正是这个版本的移植版、这次构建和这套工具链时才会采用；否则，页面会说明这个版本还没有运行过门禁。`report` 不运行门禁。“Data”（数据）说明提交的文件里有什么。已接受的差异按哈希和在 `known-diffs.jsonl` 中的行号列出，不含它们的输入。`report` 拒绝执行时，旧页面保持原样，错误信息会说明它已经过期 |
| 缓存 | `rust-anything clean` | 删除所有移植版和桥接层共用的构建文件夹（[共用一个构建缓存](/docs/concepts/switch)） |
| 智能体 | `rust-anything setup` | 把 MCP 服务器（`rust-anything mcp`，每个步骤都是一个工具）和工作流技能（[`skills/rust-anything/SKILL.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/rust-anything/SKILL.md)）注册到你的编程智能体 |

### 两个占比能相加吗？

函数的占比包含它调用的函数。如果 `parse` 在 `load` 内部运行，把两者相加就会把 `parse` 算两次。对于 Python，`profile --json` 会回答这个问题：

- `nesting.status` 为 `complete`：`hot[].above` 列出在调用栈上可能位于这个函数之上的每个热点函数。如果两个函数都没有列出对方，说明它们从未在彼此内部运行，占比可以相加。
- `nesting.status` 为 `unknown`：不要把占比相加。`reason` 会说明原因：这次运行启动了线程、执行了 fork、加载了 greenlet、更换了性能分析器，或者有些调用没有记录到调用方。
- 没有 `nesting` 字段：报告来自旧版本，请按未知处理。

其他语言和导入的 pprof 文件始终是 `unknown`。`above` 列出的是可能的情况，所以共用一个辅助函数的两个函数可能看起来是嵌套的，实际上却从未嵌套。它只针对你分析的那次运行：换一份输入，就可能走另一条路径。原生代码自行启动的线程检测不到。

### 在两个作业中检查同一条边界

生成的 `rust-anything.json` 描述导出的函数、类、类型和比较设置，`cases.jsonl` 则提供调用和预期结果。例如，要在构建 Rust 扩展之前检查一个 Python 单元，请在项目根目录运行这些命令。

```sh
rust-anything record rust/score-rs --inputs calls.jsonl
rust-anything contract rust/score-rs --json
```

原实现在 `record` 期间运行。第一次 `contract` 检查会验证它的源码指纹和录制结果，包括每个导出的函数和类是否都有录制用例。源码缺失、证据是旧格式或录制结果为空时，它会拒绝执行。它会打印一个 SHA-256，由清单（manifest）、用例、录制元数据和可选的 `pinned.json` 的确切内容算出。请把这个摘要保存在可信的作业输出中。

构建好 Rust 实现之后，请使用同样的文件，以及运行原实现的那个作业给出的摘要。在 Python 和 Go 上，已经测试过移除原实现源码之后的独立回放。请保留整个生成的 crate（包括 Go 包装层），以及桥接层的运行时。

```sh
rust-anything build rust/score-rs
rust-anything contract rust/score-rs --check "$ORIGINAL_SHA256" --json
```

第二次检查会实际调用直接导出的函数和类。每条用例都必须运行，并在录制的比较设置下一致。已知差异不能让这项检查通过。完整的检查（包括自定义批处理索引）请使用 `gate`。摘要把两个作业绑定到同一份录制结果上，但不能证明所选的输入能代表生产环境中的全部调用。

Go 使用与驱动程序相同的外层 `go.mod`，即使选定的项目根目录是一个子目录。指纹中的文件名相对于该模块。指纹涵盖 `go.mod`、`go.sum`（如果存在）、包中的非测试 Go 文件，以及在模块内解析到的源码导入。文件名含有无效 UTF-8 的 Unix 文件按字节跟踪，在文件摘要中显示为 `./bytes/` 下经过百分号编码的键。如果旧指纹涵盖的文件较少，请重新录制。外部依赖、构建工具和内嵌数据仍然需要单独检查。

像 `ErrBusy` 这样由计算得到的 Go 包级错误，只有在原实现直接返回它时，才能用它的名称作占位符。包装过的错误必须保留上下文。例如，要重现带有这一身份的 `retry: not available`，请从 Rust 返回 `ErrBusy: retry: not available`。旧的录制结果没有能支持只写名称的证据。使用这种简写之前，请在原实现还在的时候重新录制。

### 限制自动重试

```sh
rust-anything go --agent codex --rounds 5 --stop-on-repeat -- python3 main.py
```

智能体每完成一轮，`go` 都会检查原实现的源码及其受跟踪的导入、录制结果、清单（manifest）、固定值、已接受的差异和门禁设置。其中任何一项有改动，运行就会停止。请先审查这些改动，再开始新的运行。`go` 会把文件留在原处，方便检查。请只在可信的环境中运行智能体。

如果连续两次完整的比较都失败，而且不一致、源码和构建出的库都完全相同，`--stop-on-repeat` 也会停止运行。结果仍然是 `mismatch`。只要实现有变化，即使失败的数量不变，也会重新检查。不完整的运行、wasm、批处理检查、编译错误和门禁失败不归这个选项管，仍然只受通常的轮数上限约束。它从不沿用已通过的结果。MCP 的 `go` 工具接受 `stop_on_repeat: true`。

启用移植版之前，`go` 还要求基准测试自身的回放再次与每条用例一致。每个导出项都需要两侧各有一个有效的计时结果。如果有测量结果缺失、重复或失败，即使前面的检查都已通过，也不会启用。

## 用你自己的输入做模糊测试 {#fuzz-with-your-own-inputs}

内置的生成器不了解函数真正的输入范围：各种格式的日期、某种传输格式、一份配置文件。`fuzz --generator <command>` 每一轮运行一次你的命令，运行时会设置 `RUST_ANYTHING_SEED`（这一轮的种子）和 `RUST_ANYTHING_CASES`（`--cases`），再像 `record --inputs` 读取文件那样读取它打印的内容：每次调用一行 `{"fn": .., "args": [..]}`，也可以有带 `kwargs` 和 `class` 的行。录制结果中已有的用例会跳过，其余的与内置生成器的用例一样，会录制、比较并保留（`--keep`）。如果生成器的随机性来自这个种子，就可以用 `--seed` 重现。命令以非零状态退出，或者某一行不是有效的输入，都会让这次运行失败，并指出是哪一行。

```js
// gen.mjs
const seed = Number(process.env.RUST_ANYTHING_SEED)
const count = Number(process.env.RUST_ANYTHING_CASES)
for (let i = 0; i < count; i++) {
  const day = new Date(Date.UTC(2000, 0, 1) + ((seed * 7919 + i * 104729) % 1e4) * 864e5)
  console.log(JSON.stringify({ fn: 'parseDate', args: [day.toUTCString()] }))
}
```

```sh
rust-anything fuzz rust/parse-rs --generator "node gen.mjs" --seed 42 --keep
```

## 类的每一个状态 {#every-state-of-a-class}

类就是一个状态机：方法返回什么，取决于在它之前的调用；移植版可能把每次调用都答对，保存的状态却是错的。随机的调用序列只能触及其中少数状态。因此，`record` 会像模型检查器探索规范那样，探索 TS/JS 或 Python 单元中的每个类，原实现的类就是规范。这个思路来自 [everystate](https://github.com/mattzcarey/everystate)，一个用 Rust 编写的 TLA+ 模型检查器：对每个可到达的状态做广度优先搜索，为每个状态保存一个指纹和到达它的最短轨迹，统计每个动作的覆盖率，生成一张 DOT 图，并用各项上限代替常量。这里是在录制用的驱动程序上重新实现的，没有引入任何依赖。

- **起点与步骤。** 每个构造函数参数列表都是搜索的一个起点（先用 `--inputs` 中的 `class` 行，最多八个，再用生成的小参数列表补到三个）。每个方法都是一个步骤，用一小组共用的参数调用，这样不同的调用才能再次相遇：`"a"`、`"b"`、`"c"`；`0`、`1`、`2`（`number` 则为 `0.0`、`1.0`、`2.0`）；`false` 和 `true`；联合类型中的每个字面量，最多四个；`[]` 和只含一项的列表；可选参数还会试一次不传。每个方法先用它在 `--inputs` 中的参数列表（最多八个），再用生成的补到六个；`explore.json` 中设置的列表则原样使用。
- **一个状态**，就是这些调用之后实例自己的字段（JS：自身的可枚举属性，Map 和 Set 连同它们的顺序，不含 `#private` 字段，访问器记为 `{"$accessor": true}`，不运行它的 getter；Python：实例的 `__dict__` 和 `__slots__`，私有 slot 使用改写后的名称，读取时不调用类的 `__getattribute__`），其中数字按值比较，对象的键保持原有顺序，再加上每个调用从这里出发会返回什么。如果类的字段无法读取，就只靠返回的结果来区分状态。`ignore` 中的字段会先排除，JSON 超过 20,000 个字符的字段按 SHA-256 比较。两个字段指向同一个对象，与两个字段各自持有相等的对象，看起来没有区别。抛出错误的构造函数算作一个状态。
- **广度优先**：从找到的每个状态出发，尝试每一个调用，所以到达每个状态用的都是最短的调用序列；如果一次调用到达的是已经见过的状态，它就是通往那个状态的一次转移，不再继续往下走。
- **上限**：`--explore-states`（每个类 100 个状态）、`--explore-depth`（8 次调用），以及原实现的 30,000 次运行。如果搜索是因为某个上限而停下的，输出会指明是哪一个；超出上限的转移（包括从位于深度上限的状态出发的调用）到达的是没有人看过的状态，不会检查。
- **录制哪些内容**：每一次状态转移，后面再接上一组调用，用来把它到达的状态与找到的其他每个状态区分开。对于每一对状态，会在状态对上做广度优先搜索，找出最短的这种调用序列；每个状态会得到其中几个，合在一起就能把它与其他所有状态区分开（这就是测试状态机的 W 方法）。如果一次运行只是另一次运行的开头部分，就会省略，因为较长的那次会检查较短那次的每个结果。调用能否区分两个状态，以 `diff` 比较结果的方式为准：错误按类型比较（用 `record --messages` 时还比较消息），对象的键按顺序比较（除非设置了忽略键的顺序），相差在 `--float-tolerance` 之内的浮点数视为相等。每个类最多 10,000 个场景，状态转移包括在内：先找到的转移先录制、先检查；超过 2,000 个状态时，一次转移也不检查。如果一次转移后面接有能把它的状态与其他状态区分开的调用，就算检查过；输出的那一行会说明录制了多少次、检查了多少次。
- **报告哪些内容**：`record` 为每个类打印一行，`recorded-from.json` 会保存它，`gate` 和 `report` 卡片会把它作为提示再显示一次（或者说明这个类录制时没有做探索）；其中还会统计没有任何调用能区分的状态对，以及录制结果中没有包含的场景（省略或超时的）。`explore` 打印状态和覆盖率，也打印那些状态对：这说明有些字段在上限之内没有任何调用能显示出来，可以用 `ignore` 排除，或者有 `diff` 不比较的内容。如果某个状态含有看起来像密钥的环境变量的值，`explore` 会在打印或写入任何内容之前停止。
- **`fuzz` 和 `gate` 中的新取值**：每一轮 `fuzz` 和 `gate` 的 held-out 检查，都会用由各自的种子抽取的参数值重新探索每个类：从十二个字符串中抽三个（其中有 `""`、`" "`、`"A"`、`"ab"` 和 `"é"`），从 `-1` 到 `7` 中抽三个整数，从 `-1.0` 到 `4.0` 中抽三个数字。字面量、`explore.json` 中的参数和各项上限保持不变（`fuzz` 的上限由 `fuzz --explore-states` 和 `--explore-depth` 设置）。录制结果中已有的运行会省略，其余的都会分别经过原实现和移植版，所以只有用其他取值才能到达的状态，会由抽到这些取值的运行来检查。

在一个 27 行的 TypeScript LRU 缓存上（容量为 0、1 或 2；键为 `a`、`b`、`c`），搜索找到 37 个状态和 370 次转移，全部由 1,143 次运行检查过。有一个移植版，它的 `get` 不会把键标记为最近使用：以前每次转移只走一遍时，用 `--count 5` 录制的 356 条用例它全部通过；而在现在录制的 1,163 条中，它有 22 条失败（`tests/explore.rs` 用 TypeScript 和 Python 检查同一个类）。如果只用随机的调用序列录制（`--explore-states 0`），同一个移植版会通过 `diff`；`gate` 的 held-out 检查在种子为 9 时抽到容量 1、1.5 和 2，它的 1,351 次探索运行中有 22 次失败，而 `fuzz --seed 7` 没有抽到容量 2，自己的 2,104 次运行全部通过。

crate 中的 `explore.json` 按类设置默认值触及不到的内容：

```json
{ "Lru": { "ctor": [[2]], "calls": { "get": [["a"], ["b"]], "set": [["a", 1], ["c", 3]] },
           "ignore": ["hits"], "states": 200, "depth": 6 } }
```

`ctor` 和 `calls` 取代生成的参数列表，`ignore` 把某些字段排除在状态之外，`states` 和 `depth` 取代各项上限。单元中没有的类或方法，以及未知的键，都会报错。

## 一次调用会比较哪些内容

函数用例需要一个录制的结果（`ok`、`error` 或 `panic`）。类用例需要构造函数的结果，以及每次方法调用的结果。如果构造函数抛出了错误，录制结果中就只应有它的错误，原定调用的方法这时不计入覆盖率。这些规则也适用于 `record` 之后追加的用例。

C 驱动会跳过让原实现崩溃的输入，以及让它返回参数之外的指针的输入。摘要把它们计入 `passed`，并在 `not_rerun` 中给出数量。`gate` 要求每个 C 导出项都有一条可回放的用例，而它们不能算作这样的用例；选择导出项时，也不计入各函数的用例数。

接受一次回放之前，`diff` 会检查 `cases.jsonl` 的字节是否仍与它开始时读到的相同，以及驱动程序给出的计数是否与录制结果吻合。每次失败都必须对应一处不一致或一个缺失的导出项。如果你在回放期间编辑过录制结果，请重新运行 `diff`。

`record` 和 `diff` 比较一次调用交回了什么。对于 TS/JS、Python、Ruby、Go、Java、Kotlin、PHP 或 C# 的函数（不包括方法），还会比较它除了返回之外做了什么：

- **调用之后的参数。** `record` 会在调用之前把每个解码后的参数序列化一次，调用之后再序列化一次，使用的无损编解码与处理结果时相同；如果第二份与第一份不同，就把它保存为 `args_after`（Python 或 Ruby 调用的关键字参数保存为 `kwargs_after`）。`diff` 对移植版的参数做同样的处理，再比较两者。无论调用是返回还是抛出错误，都会这样做，因为函数可能在失败之前就改动了参数。
- **它打印到标准输出的内容**，保存为 `stdout`：TS/JS 中的 `console.log`、`console.info`、`console.debug`、`console.dir`、`console.dirxml` 和 `process.stdout.write`；Python 中的 `print` 和 `sys.stdout.write`；Ruby 中的 `puts`、`print`、`printf`、`putc`、`p`、`pp` 和 `$stdout`（`STDOUT` 常量不会被替换，所以向它写入的函数会留在原实现中）；Go 中的 `fmt.Print*`（`os.Stdout` 会换成一个管道）；Java 和 Kotlin 中的 `System.out`，以及 Kotlin 中的 `println` 和 `print`；PHP 中的 `echo`、`print`、`printf`、`vprintf`、`var_dump`、`print_r`、`var_export`、`readfile`、`fpassthru`、`passthru`、`phpinfo` 和 `debug_print_backtrace`（不包括带 `true` 的 `print_r` 或 `var_export`，它们会把文本作为返回值）；C# 中的 `Console.Write*` 和 `Console.Out`。PHP 和 C# 以前把这些内容保存为 `output`，现在仍然如此。在 PHP 中，`?>` 之后的文本和 `<?=` 的值也算输出。标准错误和 `print(..., file=f)` 不会被捕获，所以向那里写入的函数会留在原实现中（`bridge` 会说明原因）。
- `record` 为函数写入的每一行都带有 `"post": true`。没有它的行，要么来自还不保存这些内容时的录制，要么来自 `record --from-tests` 自己的捕获：对这样的用例，`diff` 只比较返回值，并会加以说明（`legacy recording: N of M cases hold no post-call state ...`）。重新录制之后，两者就都会比较。

对于 Go，如果已有的用例中有 panic，请重新录制。这类调用的旧录制结果，即使标有 `"post": true`，也可能漏掉参数的改动和 stdout。

移植版怎样做到这一点：如果函数体会就地修改某个参数，`bridge` 会在 `port.rs` 中把它声明为 `&mut` 类型（`xs: &mut Vec<f64>`）；如果函数会打印内容，则额外加上一个 `stdout: &mut String`。移植版像原实现那样修改前者，并把原实现打印的内容写入后者。生成的绑定代码会在一次应答中把两者都交还给调用方：包装层（`index.cjs`、包的 `__init__.py`，或 Ruby 包装层）把每个有变化的参数写回调用方自己的列表、对象、map 或 set（只要形态没有变化，嵌套在其中的那些仍然是原来的对象），通过 `process.stdout` 或 `sys.stdout` 打印 `stdout`，然后返回结果或抛出错误。会修改参数的函数不走二进制传输协议，不做批处理，也不用作方法：这几条路径只能交回结果。哪些参数是 `&mut`，是根据函数的文本判断的；即使有遗漏，也仍然会被发现，因为无论签名怎么写，`diff` 都会比较调用之后的参数，而 `refresh` 会读取你在 `port.rs` 中加上的 `&mut`。

Python 和 Node 的回放驱动程序把报告写入文件。只要进程的标准输出上留有任何字节，`diff` 就会拒绝，包括 Rust 的 `println!` 或模块初始化时的消息。这项检查针对整次运行。要逐次调用做比较，请使用绑定代码的 `stdout` 参数。

什么算作有变化的参数，取决于语言：Go 的切片或 map，Java 或 C# 的数组或集合，PHP 中按引用接收的参数（`array &$xs`），Ruby 的字符串、数组或哈希。语言会复制的值（Go 的 struct、按值传递的 PHP 数组）则不算。PowerShell 和 Swift 仍然只录制返回值（C 会把它的 `out` 和 `buffer` 参数录制回来，但它打印的文本无法通过 C ABI 传回），所以这几种语言的导出项，凡是没有返回值、会打印内容或会修改参数的，`bridge` 都会留在原实现中。一种语言要加入上面的列表，必须先有这样一个测试：为一个会修改参数的函数和一个会打印的函数植入什么都不做的移植版，并要求 `diff` 失败（`src/lang/effects.rs` 中的 `observes`）。

## 导入已有的 CPU 性能分析结果

从 Pyroscope 导出一份带符号信息的 pprof 格式 CPU 性能分析结果，或者使用 Go 的 CPU 性能分析结果。请检出产生这份结果的那个版本。CLI 只读取本地文件或 stdin，从不连接性能分析服务。

```sh
rust-anything profile . --pprof prod.pb.gz --lang go --strip-prefix /app
cat prod.pb.gz | rust-anything profile . --pprof - --lang go --strip-prefix /app --json
```

这里，`/app/pkg/cache.go` 对应 `pkg/cache.go`。如果路径是相对于检出目录的，或者是已经位于其中的绝对路径，就不用写前缀。导入器不会按文件名猜测。这种方式可以匹配任何受支持语言的源文件，包括不能实时做性能分析的语言。在混合多种语言的仓库中，请使用 `--lang`。如果采样到的函数没有一个能对应到本地源码，命令就会失败。

性能分析结果必须包含 `cpu/nanoseconds` 列，并且在磁盘上和解压后都不超过 16 MiB。内存分配的分析结果、负的 CPU 采样和有歧义的 CPU 列都会被拒绝。总计是采样得到的 CPU 时间，在多核上可能超过实际经过的时间。如果有实际经过的时间，JSON 会把它单独保存在 `pprof.duration_ms` 中。无法解析的栈帧也计入分母。叶子帧缺少符号，不会让它的调用方变成叶子帧。CPU 采样测不出等待时间，也测不出调用次数。文本报告和 `pprof.warnings` 会写明这些局限，并在缺少实际时长，或者记录不足 300 ms 时加以提示。在并发的工作负载上，用实际经过的时间减去采样得到的 CPU 时间，会得到误导人的结果。

如果采集的数据非常大，请导出更短的一段时间。导入器的上限是：调用栈 1,024 帧，顶层行和内联行各 500,000，采样值加位置引用 8,388,608，展开后的帧访问 16,777,216。保留的符号和调用方数据也限制在 128 MiB 以内。

## 热点路径：把数据留在 Rust 侧

逐条数据调用一次的移植版，每条数据都要付一次桥接开销，会输给 JIT。真正能赢的是把循环迁过去：`profile` 找到这个循环，`--batch` 生成一个类，只接收一次数据，之后每次调用都在全部核心上对所有数据运行该函数，并以类型化数组返回结果。

```sh
rust-anything profile ../x18n -- node --experimental-strip-types $PWD/demo/x18n-search/search.ts .
# -> fuzzyScore：占整个运行时间的四分之一，由 `matched` 对每个键调用一次：把它改成批处理
rust-anything bridge ../x18n packages/core/src/fuzzy.ts --batch fuzzyScore:text
```

```js
const search = new FuzzyScoreBatch(keys)          // once
const order = search.rank(query, 0)               // per keystroke: indexes, best first
```

数据项可以是字符串、数字或布尔值。含有孤立代理项的字符串会抛出 `TypeError`，并指出它的索引，与普通调用一样：Rust 的 `String` 容纳不了孤立代理项，而在以前，这样的数据项会不声不响地变成 U+FFFD。其他参数的传递方式与普通调用相同，所以结构化的参数（`serde_json::Value`，或移植版自己的类型）会以 JSON 传递，并带上 [`bridge` 如何做决定](/docs/concepts/bridge)中列出的标记，其中的 `Date`、BigInt、`undefined` 或 NaN 都会原样到达。结果可以是数字、布尔值或字符串：`String` 结果会拼成一个字符串返回，再由包装层拆开；如果函数的 JS 结果可能含有孤立代理项，它会返回 `Vec<u16>`（仅限 napi），以同样的方式传回，不经过 UTF-8。

`port.rs` 中的 `FuzzyScoreIndex` 结构体，会用一个只预处理一次数据的循环取代默认循环，并且可以自己排序（`rank`）：它保存转成小写的键和每个键的字符掩码、一张记录每个常见字符在每个键中首次出现位置的表（单字母查询就是读其中一列），以及上一次查询匹配到的键（在 `s` 之后输入 `se`，只会为 `s` 匹配到的键重新打分）。在 x18n 的侧边栏搜索中，对 50,000 个键逐字母输入，结果完全相同：

| | 每次查询 | 相比 TS |
| --- | ---: | ---: |
| TS：`map(fuzzyScore)`、过滤、排序 | 10 ms | 1x |
| 像索引那样逐步缩小范围的 TS | 4.1-5.4 ms | 2x |
| 同一个移植版，对每个键调用一次 | - | 0.2-0.4x |
| `FuzzyScoreBatch`，默认索引（4 核） | 5.1 ms | 1.7x |
| `FuzzyScoreBatch` 配合 `FuzzyScoreIndex`（napi，4 核） | 0.45-0.56 ms | **18-22x** |
| 同样的实现用 wasm（单线程） | 0.95 ms | **11.5x** |

即使与同样逐步缩小范围的 TS 相比，Rust 仍然快 7-12 倍（wasm 快 5 倍）。把返回的索引转换成键时，请用普通循环：`Array.from(order, i => keys[i])` 的开销是它的 20 倍，0.4 ms。

除 C、PHP、C#、PowerShell 和 Swift 以外，每种语言都支持批处理。下表中，Rust 批处理在 4 个核心上运行，原实现则按它本来的写法在单线程上运行。结果和错误完全相同（基准测试位于各个 demo 文件夹中）：

| 语言 | 工作负载 | 原实现（1 线程） | 逐次调用的移植版 vs 原实现 | 批处理（4 核）vs 原实现 |
| --- | --- | ---: | ---: | ---: |
| TS | x18n 搜索，50,000 个键 | 10 ms | 0.2-0.4x | **20x** |
| Python | `slugify`，20,000 个字符串 | 98 ms | - | **17x** |
| Ruby | `slugify`，20,000 个字符串 | 110 ms | - | **12.7x** |
| Ruby | `shellescape`（标准库），50,000 个混合值 | 88 ms | - | **11.8x** |

表中没有 Go 和 Java：它们同样可以轻松地在 4 个线程上运行原实现，而这样测量时，Java 原实现比 Rust 批处理更快（[#110](https://github.com/erkamyaman/rust-anything/issues/110)）。批处理 crate 使用 mimalloc 分配内存：使用系统分配器时，Go 批处理比单线程还慢。mimalloc 在构建时启用了 `local_dynamic_tls` 特性，在 Apple 系统上则使用 v2，这样，两个此类 crate 可以加载到同一个进程中。`bridge --allocator rusty_alloc` 可以改用纯 Rust 的分配器。示例：[`demo/x18n-search`](https://github.com/erkamyaman/rust-anything/blob/main/demo/x18n-search/README.md)。

## 启用与停用移植版

对于 C、PHP、C# 和 Swift，`enable` 会说明如何手动切换：C 在链接时切换，其他几种通过生成的包装层切换。

所有切换方式都在这里：

| 对象 | 启用 | 停用 |
| --- | --- | --- |
| 原地切换的 TS/JS、Python 或 PowerShell 单元 | `rust-anything enable <crate>`：在每个原文件中加入一个带标记的代码块，把已移植的函数重新绑定到 Rust 模块，这样所有调用方都会用上 Rust，导入语句不用改。只要还有录制用例不一致，它就会拒绝；这个移植版最近一次 `gate` 在 `behavior`、`batch`、`canary` 或 `held-out` 上失败时，它也会拒绝（`--force` 可以越过这两项；使用 `--only` 或 `--partial` 时，失败的门禁只作为提示）；`go` 只在 diff 和 gate 都通过之后才运行它 | `rust-anything disable <crate>`：只删除 `enable` 加入的那些行，文件会逐字节恢复原样。如果代码块被改过或缺少标记行，它会拒绝，并指出是哪一行 |
| 同一个单元，只针对一次运行 | （启用之后，默认就是开启状态） | `RUST_ANYTHING_UNIT_<NAME>=original`（`<NAME>` 是去掉 `-rs` 的 crate 名，转为大写，`-` 和其他任何既非字母也非数字的字符都写成 `_`：`dedupe-rs` 对应 `RUST_ANYTHING_UNIT_DEDUPE`，`fast-slug-rs` 对应 `RUST_ANYTHING_UNIT_FAST_SLUG`），或者用 `RUST_ANYTHING_MODE=old` 停用所有单元 |
| 有影子模块的单元（TS、Python、Go、Ruby、Java、Kotlin） | 在应用原本导入原实现的地方导入它（Java 和 Kotlin：改为调用生成的 `<Class>Shadow` 类）；`RUST_ANYTHING_MODE=new` 只运行 Rust（Java 和 Kotlin：`-Drust-anything.mode=new`） | `RUST_ANYTHING_MODE=old`（Java 和 Kotlin：`-Drust-anything.mode=old`）；默认值 `shadow` 返回原实现的结果，并与 Rust 的结果比较 |
| C 单元，只运行 Rust | 构建 crate 时不加 `--features shadow`（`cargo build --release`），因为影子构建只导出以 `rust_anything_` 开头的名称；然后链接 `target/release/lib<lib>.a`（或 `.so`），代替 C 目标文件（`<lib>` 是把 `-` 写成 `_` 的 crate 名：`dedupe-rs` 对应 `libdedupe_rs.a`） | 重新链接 C 目标文件 |
| C 影子 | 用 `shadow/flags.txt` 中的 `-D` 参数编译原实现，用 `--features shadow` 构建 crate，再链接影子和库：它没有开关，始终同时运行两者，并返回原实现的结果 | 不带 `-D` 参数重新构建原实现，并从构建中去掉生成的 `shadow/<stem>_shadow.c` |
| 接入前门的单元（`app wire`） | 已接入的单元由 Rust 应答 | `RUST_ANYTHING_UNIT_<NAME>=original` 把该单元的命令交给原实现 |
| 已安装的包（`package`） | 对应平台的二进制文件 | `RUST_ANYTHING_MODE=old` 运行它所依赖的原实现 |

`enable` 写入的代码块用相对于源文件的路径指向 crate，所以其中没有你机器上的任何路径。当模块无法加载，或者（对于 TS/JS 和 Python）缺少某个已启用的函数时，整个单元会回退到原实现（设置了 `RUST_ANYTHING_MODE=new` 时则会报错）。只要代码块还在，在原实现中修改这些函数就不会生效：请同时修改移植版，或者先 `disable` 这个单元。`map --check` 会指出原实现何时发生了变化。6.3 或更早版本写入的代码块不会检查缺失的函数；再运行一次 `enable` 就会替换它。`record`、`diff`、`bench` 和 `fuzz` 在原实现一侧会把该单元的开关设为 `original`，所以已启用的单元仍然是对照原实现来测量的。

在 CommonJS 文件中，代码块重新绑定的是导出项所指向的本地函数（`function slug() {..}` 配合 `module.exports = slug`）。自身没有名称的导出项，例如 `module.exports = function (..) {..}`，无法重新绑定：`enable` 会把它留在原实现中并说明原因；如果没有任何内容可以切换，它会拒绝。请先给函数命名，或者改为导入 `shadow` 模块。

每次切换都会记入日志。`enable`、`disable`、`app wire`、`app lift` 和 `go`（当它启用某个单元时）都会向 `rust/audit.jsonl` 追加一行，每次 `gate` 也是如此，无论通过还是失败：UTC 时间、命令、单元和 crate、切换的函数、gate 的检查数和用例数、rust-anything 版本，以及仓库的 commit。`enable --force` 会标记为 `"forced": true`（在 `rust-anything log` 中是 FORCED），并附上它越过的最近一次 diff。这个文件只会追加，不含用户名、邮箱或绝对路径，应当和移植版一起提交。`rust-anything log <repo>` 会打印它（`--json` 输出各条记录），`map` 会显示每个移植版最近一次切换。

## 共用一个构建缓存

移植版和桥接层都构建到同一个 cargo target 文件夹：设置了 `CARGO_TARGET_DIR` 就用它，否则用缓存文件夹中的 `rust-anything/target`（macOS 上是 `~/Library/Caches`，Linux 上是 `$XDG_CACHE_HOME` 或 `~/.cache`，Windows 上是 `%LOCALAPPDATA%`）。napi-rs、PyO3、serde 等依赖只编译一次，供所有 crate 共用，而不是每个 crate 各编译一次。`rust-anything clean` 会删除这个文件夹（`--dry-run` 打印它的大小；由 `CARGO_TARGET_DIR` 指定的文件夹需要 `--force`，因为其他项目可能也在那里构建）。`--json` 给出同样的结果：`removed`，只测量大小时的 `dry_run`，以及当文件夹由 `CARGO_TARGET_DIR` 指定而没有传入 `--force` 时的 `next`（`rust-anything clean --force`）。

Cargo 只用包名来命名 crate 的库，所以两个同名的 crate 在共用的文件夹里会互相覆盖对方的库（见 `docs/pitfalls.md`）。在那里，每个包名和每个库名（`foo-rs` 和 `foo_rs` 都会构建出 `libfoo_rs`）都只归一个 crate 文件夹所有（`owners.json`，在 `owners.lock` 的保护下写入）；另一个包名或库名相同的 crate 会照旧在自己的 `target/` 中构建，等第一个文件夹不在了，它就能重新用上这个名称。如果 crate 的某个路径依赖位于它自己的文件夹内，它也会在自己的 `target/` 中构建，因为 cargo 会让布局相同的 crate 共用该依赖的构建结果。每个 crate 的库都会复制到它自己的 `target/release`，所有加载器都从那里读取，而且只复制它的 `crate-type` 会构建的那几种。前门（`rust/app`）保留自己的 `target/`，因为每个应用的二进制文件都会是同一个名称。`rust-anything clean` 会在持有 owners 锁的情况下清空共用文件夹，并保留 `owners.json` 和 `owners.lock`，所以当时正在进行的构建不会丢掉自己的名称。

## `bridge` 如何做决定

- 无法跨越桥接层的导出项会留在源语言中，并注明原因，影子模块会重新导出原实现的版本。对于 TS，这包括：接收或返回函数的函数、生成器和迭代器、`instanceof` 检查、泛型（如果应用只用某个泛型来装数据，`--as-json T` 可以桥接它），以及类型中（沿着导入、重新导出和 `extends` 追踪）含有函数的值。`--keep "name: reason"` 可以保留更多内容，例如依赖 `Intl` 数据的代码。
- TS/JS 或 Python 原实现的任何导出项都不会悄悄消失。`bridge` 会把它读到的内容与 `obligations` 的导出列表比较：它无法移植的函数或类（`exports.cached = memo(fn)`、CommonJS 类、重新导出）会留在原实现中并注明原因；常量会在一条说明中列出（MCP 结果中的 `left_out`）；它无法列举的地方（`exports[key] = ..`、对某个包的 `export * from`）会报告为未知。如果清单（manifest）没有提到某个导出项，`gate` 会加一条说明，而不会判为失败；`package` 则会指出安装后的包里不会有什么。对于文件夹单元，`gate` 和 `package` 只读取清单中列出的文件。对于其他语言，`bridge` 会说明它的列表漏掉了哪些导出项。
- 能读取以下形式的 CommonJS 导出：`module.exports = name`、`= function (..) {..}`、`= (..) => ..` 和 `= { a, b: c, d() {..} }`，`module.exports.name = ..`、`exports.name = ..`、`exports["name"] = ..`、`exports = module.exports = ..`，以及在最终成为 `module.exports` 的函数或对象上设置的属性（`which.sync = whichSync`）。如果模块本身就是一个函数，它就是名为 `default` 的导出项，生成的 `index.cjs` 就是这个函数，其他导出项则是它的属性。使用 `this` 的 CommonJS 函数会留在 JS 中。
- TS 类型会映射为 Rust 类型，类型别名沿着导入解析，参数类型根据默认值推断；结构化的值通过生成的二进制传输协议跨越边界（只有这种协议描述不了的结构才回退到 JSON）。协议值中的 `Date` 以它的时间值传递，移植版看到的标记与走 JSON 路径时相同；BigInt、`Map`、`Set`、字节数组、`getTime` 或 `toISOString` 被替换过的 `Date`，以及形状像标记的普通对象，在两个方向上都以带标记的 JSON 文本传递。
- JSON 无法表达 `undefined`、NaN、Infinity、-0 或孤立代理项：结构化的值会携带标记（`{"$undefined": true}`、`{"$num": "NaN"}`、`{"$utf16": [...]}`），由生成的 `index.cjs` 负责转换，辅助函数位于 crate 的 `js.rs` 中。

`record` 按原样运行 TS 源码：Node 的 resolve 钩子会处理打包工具风格的导入（`./errors` 解析为 `./errors.ts`），仓库没有安装 npm 包时，可以用 `--resolve-from` 提供，需要转换的 TS（枚举、参数属性）会用 `--experimental-transform-types` 重试。

## `analyze` 检查哪些内容

- 包（`package.json`）和源文件；跳过 `node_modules`、构建产物、测试夹具、playground 和工具配置。Vue/Svelte/Astro 的 `<script>` 块会被解析，以提取其中的导入。
- **范围**：规划涵盖的是对外发布的代码。在 TS/JS 仓库中，只要有一个包没有标记 `"private": true`，私有包就会排除在外，对外发布的包中没有被入口文件导入的文件也会排除（入口取自 `package.json` 的 `exports`、`main`、`module`、`types`、`bin`、指向该包的 tsconfig `paths`，或者 `index`；如果某个包用计算出来的名称做导入，就整个纳入规划）。工具配置（`jest.preset.js`、`webpack.common.js`）也会排除，在所有语言中，包顶层的 `demo`、`docs`、`example` 和 `sample` 文件夹同样如此。规划会说明排除了什么、为什么排除（`--json` 中的 `scope`）。`--package <name>` 规划指定的包，`--include <glob>` 规划与 gitignore 风格的模式匹配的文件，两者都会取代默认范围（`--include '**'` 规划所有文件）；`--exclude <glob>` 则在任一范围的基础上再排除一些文件。如果按默认规则会排除所有文件，就规划全部文件。除非 `--package` 或 `--include` 另有指定，`--whole-app` 会规划所有文件。
- **单元**：一个包含源文件的文件夹，或包源码根目录下的一个文件。代码相互导入（不只是导入类型）的单元会合并成一个单元，以第一个 id 命名；`merged` 列出其余的 id，`bridge` 接受其中任何一个。
- **迁移波次**表示依赖的深度。`units[].wave` 把类型也算在内。一条只涉及类型的反向边，可能把两个单元放进同一个波次，即使其中一个会调用另一个。`next[].plan.runtime_wave` 只计算规划范围内已解析的运行时导入。叶子单元从零开始，调用方比它最深的依赖晚一个波次。例如，如果 `math` 从 `animation` 导入类型，而 `animation` 从 `math` 导入函数，请先验证 `math`。默认的录制器使用原生 Node。它会跳过 `import type` 和 `export type` 声明，但遇到 `import { type T }` 和 `export { type T }` 时会加载该模块，与 tsconfig 的设置无关。规划器会保留这些加载。测试运行器可能会擦除内联的类型绑定，所以单凭这些，不能算作有测试直接导入它。规划器会追踪完全匹配的工作区入口点，以及能解析到单个源文件的导出子路径。如果没有可用的运行时目标、没有匹配的标准 Node ESM 条件，或者声明的目标与录制器在工作区中查到的不一致，请审查相应的包。
- **公共 API**（`--json` 中的 `seam`，TS/JS）：规划中的每个包从入口文件导出的函数和类，会沿着 `export *`、`export { a } from` 以及导入后再次导出的名称追踪；每一项都会注明按现有声明能否跨越桥接层，不能的话是什么原因。单元的 `seam` 统计的是可桥接的不同定义。同一个定义以两个名称重新导出，仍然只算一次。同一行上的不同定义分别计数。如果一个单元内有多个默认导出相互冲突，请分别桥接它们所在的文件。
- **Node 版本**：`package.json` 中的 `engines.node`、`.nvmrc`、`.node-version`、`mise.toml` 和 `.tool-versions` 会与 `PATH` 中的 `node` 比较，不一致时给出警告。
- **桥接层**：如果单元、某个运行时依赖或包的源码需要 Node，就用 napi-rs；可移植的代码用 wasm-bindgen。UI 和编辑器代码留在 JS 中。
- **就绪度**（有多安全）从 100 开始往下减，最后限制在 0 到 100 之间：

  | 项目 | 权重 |
  | --- | --- |
  | 每项风险 | 严重程度的权重（高 6、中 3、低 1）× `ln(1 + count)`，所以一项高风险要扣 4.2 |
  | 规模 | `lines / 40` |
  | 扇入 | 每个导入它的单元 `1.5`，最多 15 |
  | 依赖 | 每个没有合适 Rust crate 的依赖 12，每个不在映射表中的依赖 4 |
  | 测试 | 有测试文件在运行时直接导入它时 **+10**，只有它所在的包有测试时 **+4**；*另一个*包中的测试如果在运行时按名称导入了这个包，也算在内 |

- **状态**：平台相关的 C 代码、UI 代码或编辑器扩展代码为 `keep`；依赖在 Rust 中没有对应物，或者单元使用了动态代码，则为 `blocked`。其余的单元，如果就绪度不低于 50、没有解析错误，并且最多有 25 处涉及高严重程度的风险，就是 `ready`。其他单元为 `caution`。导出项全都必须留在原实现中的单元也是 `caution`；如果 TS/JS 单元中有一个 `require`，它的路径在文件加载时就已确定，但 `analyze` 无法追踪，那么该单元同样是 `caution`（说明会指出是哪一行）。
- **密度**：每 100 行中循环和字符串偏移操作的数量，保留一位小数。它会出现在报告里，但下面的优先级只看循环：字符串偏移操作是要扣分的风险，不能反过来换取更高的排名。
- **优先级**一半看就绪度，一半看价值，四舍五入为整数，并限制在 0 到 100 之间，其中价值的各项满分合计为 100。它使用的是报告取整之前的就绪度，所以两个都显示 100 的单元，得分仍可能不同：

  | 项目 | 权重 |
  | --- | --- |
  | 计算量 | 每 100 行的循环数 `× 4`，最多 50 |
  | 测试 | 有测试文件在运行时直接导入它时为 30，只有它所在的包有测试时为 15 |
  | 规模 | 不到 80 行时为 `lines / 4`，80 行以上、不到 600 行时为 20，600 行及以上为 10 |

- **Start here**（从这里开始）最多列出十个带有可桥接导出项的单元。规划器先看至少 20 行的 `ready` 单元。如果符合条件的不到三个，也会考虑 `caution` 单元。如果一个都没有，就取消最小行数的限制。可桥接的前置单元即使行数不够或需要注意，也会列入，并且会穿过重新导出的文件追踪导入。
- **顺序**：`record` 候选排在 `review` 候选之前，然后按运行时波次从早到晚排列。在同一阶段内，有可桥接的公共 API 的排在最前，然后依次比较优先级（高者在前）、就绪度（高者在前）、完整波次（早者在前）、密度（高者在前），最后按单元 id 排序。有测试导入某个单元，说明那里可能找得到示例。请运行这些测试，看看它们执行到了哪些路径。

### 如何解读推荐结果

在 `analyze --json` 中，`next[]` 会解释每一项推荐，并在 `look_at` 中指向源码位置。对于单元的推荐，动手之前请先看 `plan.action`。

| 动作 | 该做什么 |
| --- | --- |
| `record` | 移植之前，先录制有代表性的调用和预期输出。在已解析的导入路径上，扫描没有发现规划阶段还需要检查的其他事项。 |
| `review` | 先检查列出的边界。解决缺失或超出范围的导入，核对包的约定，或者沿着循环依赖追踪一次调用。在相关的地方，固定时间和随机输入，把重复调用的结果与全新运行的结果比较，并检查 stdout 和调用之后的参数。 |
| `defer` | 修复解析错误，解决导出名称的冲突，或者隔离标记为 `keep` 或 `blocked` 的依赖。这些单元不会出现在 `start_here` 中。报告最多解释五个推迟的候选，其余的只给出数量。 |

`plan.runtime_dependencies` 列出范围内的直接运行时依赖。`plan.checks` 为每类问题给出一个例子，指出受影响的最近的 `unit`，有源码位置时用 `at` 给出。距离相同时，按单元 id 决定。经由多条路径到达的依赖只计一次。路径上任何一处的检查，都可能使调用方需要审查或推迟，而它的就绪度和优先级不变。依赖图显示的只是导入关系。请追踪选定的那次调用，确认它是否真的会执行到那段代码。

`name-collision` 检查会用 `at` 和 `also_at` 给出两处定义。它的 `detail` 会说明是同一个名称导出了两次，还是两个函数名映射到了同一个 Rust 标识符。请重命名其中一个导出项。如果两处定义在不同的文件中，也可以只桥接其中一个文件。如果某个类在构造时会打印内容，包括由参数默认值或实例字段的初始化引起的打印，请另外比较这些输出。类的回放检查的是构造函数以及随后各次方法调用的结果。

对于可比的推荐，如果优先级相同或相差不超过两分，报告会特别标出。`next` 中的其他条目说明的是桥接层无法承载的公共导出项，以及关于范围的决定。同样的文件总会得到同样的顺序，与目录的枚举顺序无关。

### 风险的严重程度

下面的每项风险都会以 `title xN` 的形式出现在规划中，并附上引发它的那些行；这张表说明它通常有多严重，并各举一例。这里的严重程度，就是 `analyze` 计分时使用的严重程度。

| 风险 | 严重程度 | 容易出问题的地方 |
| --- | --- | --- |
| String offsets and slicing（字符串偏移和切片） | 高 | TS/JS 的 `slice`、`indexOf`、`matchAll`；Python、Ruby、PHP（`substr`、`strpos`）、Java、Kotlin、C#、Go 中的字符串索引和切片；C 的 `strlen`、`strcpy`、`sprintf`：偏移按 UTF-16 码元、字符或字节计算，而不是按 Rust 的 UTF-8 |
| Regex features the `regex` crate lacks（`regex` crate 不支持的正则特性） | 高 | TS/JS、Python、Ruby、PHP、Java、Kotlin、C#、Go 的 `regexp`、PowerShell 的 `-match`/`-replace`：环视、反向引用、`y` 标志；在 TS/JS、Python 和 Java 中还有 `\d`、`\w`、`\s` 和 `\b`（在 JS 中是 ASCII，在 `regex` crate 中是 Unicode） |
| Regexes built at runtime（运行时构造的正则） | 高 | TS/JS、Python、Ruby、PHP、Java、C#、PowerShell：`new RegExp(pattern)`、`re.compile(s)`，以及不是字面量的模式 |
| Dynamic code (eval, code built at runtime, computed import)（动态代码：eval、运行时构造的代码、计算出来的导入） | 高 | TS/JS 的 `eval`、`new Function`、计算出来的 `import()`，以及路径取决于参数、可变变量或进程的 `require`（如果路径由字面量、`__dirname`、`path.join`、`path.resolve`、`+` 以及它们的 `const` 绑定组成，会当作导入来追踪）；Python 的 `exec`、`compile`、`__import__`；Ruby 的 `eval`、`instance_exec`；PHP 的 `eval`、`create_function`；PowerShell 的 `Invoke-Expression`、`Add-Type` |
| Dynamic typing（动态类型） | 中 | TS/JS 的 `any`、`'key' in value`、`==` 和 `!=`；Python 的 `getattr`、`isinstance`；Ruby 的 `method`；PHP 的 `==`；Java 的 `instanceof` 和类型转换；Kotlin 的 `is`/`as`；C# 的 `dynamic`、`is`/`as`；Go 的 `interface{}` 和 type switch；PowerShell 的 `$script:`/`$global:` |
| Insertion-ordered maps and object keys（按插入顺序排列的 map 和对象键） | 中 | TS/JS 的 `Map`、`Set`、`Object.keys`、不带比较函数的 `.sort()`（按 UTF-16 字符串比较）；PHP 数组；Ruby 哈希；PowerShell 的 `[ordered]` 字典 |
| Async and promises（异步和 Promise） | 中 | TS/JS 的 `Promise` 和 `async`/`await`；Python 的 `async`/`await`；C# 的 `async`/`await` |
| Generators（生成器） | 中 | TS/JS 的 `function*`；Python、Ruby 和 PHP 的 `yield`；C# 的 `yield` 和 LINQ 查询 |
| Class inheritance（类继承） | 中 | TS/JS、Python、Ruby、PHP、Java、Kotlin、C#、PowerShell 的类：`extends`、基类、mixin 和 trait |
| Reflection and prototypes（反射和原型） | 中 | TS/JS 的 `Proxy`、`Reflect`、`Symbol`；Python 的 `globals`/`vars`；Ruby 的 `send`、`is_a?`；PHP 的可变变量；Java 的 `java.lang.reflect`、`getClass()`；Kotlin 的 `::class`；C# 的 `System.Reflection`；Go 的 `reflect`；C 的函数式宏 |
| Callback-shaped APIs（回调式 API） | 中 | TS/JS、Ruby、PHP、Java、Kotlin、C#、Go、PowerShell 脚本块：函数类型的参数会让两侧频繁地来回调用 |
| Exceptions（异常） | 低 | 全部十一种语言：`throw`、`raise`、`try`，Go 的 `panic`/`recover`/`defer`，C 的 `setjmp`/`longjmp`/`abort`/`exit`/`signal`，PowerShell 的 `trap`/`Write-Error` |
| Number semantics（数字语义） | 低 | TS/JS 的 `number`、位运算符、`Math.round`、`Math.sin`/`pow`/`exp`/`log` 和其他超越函数（最后一位与 libm 不同）、`toFixed`、`toPrecision`、`toString(radix)`、`parseInt`/`parseFloat`（以及 `Number.parseInt`/`Number.parseFloat`）；Python 的位运算符；PHP 的 `/`；C# 的 `decimal` |
| JSON round-trips（JSON 往返转换） | 低 | TS/JS 的 `JSON`、Ruby、PHP、Go 的 `encoding/json`、PowerShell 的 `ConvertTo-Json`：键的顺序、`undefined`、`NaN` |
| Integer width and overflow（整数宽度和溢出） | 中 | Python、Ruby 和 PHP 的 `**` 和 `<<`；Java、Kotlin、C# 的移位、`*` 和哈希码；Go 和 C 的移位和类型转换：是回绕还是 panic |
| Division and modulo（除法和取模） | 中 | Python 的 `//` 和 `%` 以及 Ruby 整数的 `/` 和 `%` 向下取整（除数为负时，`div_euclid` 并不等价）；Java、Kotlin、C#、Go、C 整数的 `/` 和 `%`，以及 PHP 的 `%`、`intdiv` 和 `fmod`，都和 Rust 一样截断，所以剩下的只有除数为零和 `MIN / -1`；Python 的 `"..." % args` 是字符串格式化，不计入 |
| Hash iteration order（哈希遍历顺序） | 高 | Python 的 `set`；Java 和 Kotlin 的 `HashMap`/`HashSet`（包括通过 `import java.util.*` 引入的），以及 Kotlin 的 `hashMapOf`/`hashSetOf`；C# 的 `Dictionary`/`HashSet`；Go 对 `map` 的 range（包括对声明为 map 的变量）；PowerShell 的 `@{}` 哈希表 |
| Pointers and manual memory（指针和手动内存管理） | 高 | C 的指针、`malloc`、`memcpy`；Go 的 `unsafe` 和指针类型；C# 的 `unsafe` |
| Concurrency（并发） | 中 | Go 的 goroutine 和 `sync`，Java 和 Kotlin 的线程和 `synchronized`，C# 的 `lock` 和 `System.Threading`，Python、Ruby、PHP 和 C 的线程，PowerShell 的 `Start-ThreadJob` |
| Null references（空引用） | 中 | Java、C#、PHP 的 `null`；Kotlin 的可空类型；Go 和 Ruby 的 `nil`；C 的 `NULL`；PowerShell 的 `$null` |
| Runtime changes to code（运行时修改代码） | 高 | Ruby 的 `define_method` 等，Python 的 `Class.method = ...`，PHP 的 `class_alias`/`runkit_*`/`uopz_*` |
| Already compiled (numba, Cython, JAX)（已经编译过） | 中 | Python：加了装饰器、已不再是普通 Python 的代码 |
| numpy array parameters（numpy 数组参数） | 高 | Python：`np.ndarray` 参数和返回值 |
| Platform-specific C (asm, volatile, bitfields, packing)（平台相关的 C） | 高 | C：`asm`、`volatile`、`:3` 这样的位域、`#pragma pack` |
| Clock and random numbers（时钟和随机数） | 低 | TS/JS 的 `Date.now`/`Math.random`，Python 的 `time.time`/`random`/`os.urandom`（也包括 `from time import time`），Go 的 `time.Now`/`rand`，Java 的 `System.currentTimeMillis`，Java 和 Kotlin 的 `.shuffled()`/`.random()`/`Collections.shuffle`，Ruby 的 `Time.now`/`.shuffle`/`.sample`，PHP 的 `date`/`time`/`shuffle`/`array_rand`/`random_bytes`，C 的 `time`/`rand`/`clock_gettime`，C# 的 `DateTime.Now`，Swift 的 `Date()`/`.shuffled()`/`.randomElement()`，PowerShell 的 `Get-Date`/`Get-Random`/`New-Guid`：`record --pin-clock` 支持使用 napi 桥接层的 TS/JS 和 Python；其他情况请手动比较 |
| Implicit output and the pipeline（隐式输出和管道） | 中 | PowerShell：`Write-Output`、`echo` 和没有被接收的值都会进入管道 |
| Case-insensitive comparison（不区分大小写的比较） | 中 | PowerShell 的 `-eq`、`-like`、`-match`、`-contains` 和 `switch` 忽略大小写 |
| Implicit type conversion（隐式类型转换） | 中 | PowerShell：`[int]"abc"` 这样的转换，以及整数相除（`/`）得到 double |
| Intl and locale-aware strings（Intl 和与区域设置相关的字符串） | 高 | TS/JS 的 `Intl.*`、`localeCompare`、`toLocaleLowerCase`、`toLocaleString`（及其 `Date` 和 `Time` 形式）、`normalize("NFC")`：依赖引擎的 ICU 数据；ICU4X 覆盖了大部分，但中日韩文字的分词不同 |
| Date parsing（日期解析） | 高 | TS/JS 的 `Date.parse`、`new Date(string)`、`new Date(y, m, d)` 和读取本地时间的方法（`getHours`、`getDay`、`getTimezoneOffset`）：V8 的旧式格式和机器的时区；请用日期生成器来测试 |
| Global and app state（全局状态和应用状态） | 中 | Java 和 Kotlin：单例的静态访问方法（`LocaleManager.instance()`、`getInstance()`），以及不是 `final` 的 Java 静态字段：`bridge` 会把读取它们的函数留在原实现中 |
| URL and encoding APIs（URL 和编码 API） | 中 | TS/JS 的 `new URL`、`URLSearchParams`、`TextEncoder`/`TextDecoder`、`atob`/`btoa`：`url` crate 遵循同一标准 |
| Runtime traps (overflow, `!`, index out of range)（运行时 trap：溢出、`!`、索引越界） | 中 | Swift：`Int` 溢出、对 `nil` 使用 `!`、数组索引越界和除以零都会终止程序 |
| Strings counted in grapheme clusters（按字素簇计数的字符串） | 中 | Swift：`String.count`、索引、`prefix`、`reversed` 和 `==` 基于字素簇和规范等价 |
| Double to text（Double 转文本） | 低 | Swift：`Double` 的 `\(x)`、`String(x)` 和 `description`：最短位数，`1.0`、`1e-05`、`inf` |
| State outside the arguments (globals, environment)（参数之外的状态：全局变量、环境变量） | 中 | TS/JS 中在函数里赋值的模块级 `let`、`process.env`，以及 `os.freemem()` 这类读取机器状态的调用；Python 的 `global`、`os.environ`、`os.getenv`；Go、Java、Kotlin、Ruby、PHP、C、C#、PowerShell、Swift 对环境的读取（`os.Args`、`os.Getenv`、`System.getenv`、`ENV`、`getenv`、`$env:`、`ProcessInfo`）：`bridge` 会把这样的导出项留在原实现中 |

这就是 `analyze` 能够给出的全部 36 个标题，以及它计分时使用的严重程度；这份列表在 `src/risks.rs` 中，如果这张表与它不一致，`tests/risks_doc.rs` 就会失败。

## gate 拒绝计入的内容 {#what-gate-refuses-to-count}

移植版可以什么都不移植就通过 `diff`：从一张表里查出录制用例的答案，每次都靠运行原实现得到答案，删掉失败的测试，或者编辑 `cases.jsonl` 直到两者一致。`gate` 会逐一检查这些情况。

- **`literals`**：在移植版自己的文件及其路径依赖的文件中（不含绑定代码，也不含它的 `#[cfg(test)]` 代码），查找等于某个录制的参数或结果、原实现的源码却从未写出过的字符串字面量（8 个或更多字符）和数字（5 位或更多有效数字）。只有一两个时，会点名，但仍然通过；有三个或更多时就会失败，只要提到 `cases.jsonl`、`known-diffs.jsonl` 或 `recorded-from.json` 也会失败。2 和 10 的幂以及浮点数的极限值从不计入。如果某个常量确实是原实现从库中取得的，在它所在的行加上 `// recorded-literal: <reason>` 注释就可以保留；标记必须写明原因，最多豁免两个值（一张结果表不会因为加了标记就变成库常量），而且每个标记都和每个 `// INFALLIBLE:` 一样，会计入门禁输出和审计日志。
- **`spawns`**：移植版自己的文件（不含绑定代码，也不含它的 `#[cfg(test)]` 代码）不启动其他程序：没有 `std::process::Command` 或 `Command::new`，没有异步进程 crate（`tokio::process`、`async_process`），没有 shell 辅助库（`duct`、`xshell`、`cmd_lib`），也没有 libc 的 `system`、`fork` 或 `exec`。如果移植版在每次调用时都用 `node` 或 `python3` 运行原实现，它会通过每一条录制用例，所以 `diff` 看不出来。如果原实现本身就会启动进程（例如一个运行 `git` 的函数），请在那一行标上 `// SPAWNS: <why>`；只有原实现的源码也启动进程（`child_process`、`subprocess`、`os/exec`、`ProcessBuilder` 等）时，这个标记才算数，所以它不能为纯函数的移植版开脱。无论有没有标记，`runtime` 都会拒绝 `Command::new` 和 `std::process::Command`，所以这个标记只对 `spawns` 单独查找的内容有意义。这项检查读取移植版及其路径依赖的 Rust 代码；来自注册表或 git 的 crate 仍然可能启动程序，所以请读一遍它的 `Cargo.toml`。
- **`tests`**：每次 `gate` 通过时，crate 的 `#[test]` 函数、断言和 `#[ignore]`（在 `src/` 和 `tests/` 中）都会保存到 `.rust-anything/tests.json`。如果测试或断言变少，或者忽略的测试变多，下一次运行就会失败。如果这是有意的改动，请删除该文件，并运行 `gate --accept-missing-baseline "<reason>"`：否则，这个文件夹里的上一次门禁明明通过了，基线却不见了，`tests baseline` 检查就会失败。写明的原因会记入结论和审计日志。
- **`recording`**：`record` 会在 `recorded-from.json` 中保存 `cases.jsonl` 的行数和这些行的哈希，以及它生成了多少个输入、有多少个未能录制。录制的行被编辑或删除就会失败；在它们之后追加的用例（`fuzz --keep`）没有问题。`recorded-from.json` 缺失或无法读取同样会失败，所以删除它并不能关掉这些检查；只有清单（manifest）中写明 `"legacy_recording": true` 时才会跳过，而且结论会说明这一点。不只是 `gate`，`diff`、`enable`、`report`、`go` 和 `map --check` 也会运行同一项检查。
- **`runtime`**：移植版不得启动进程（`Command::new`），不得在运行时加载库或内嵌原实现，不得包含 crate 之外的文件或录制文件，也不得使用 `build.rs`：否则，它就可以靠运行原实现来答出录制用例。扫描会读取 crate 的每个 `.rs` 文件，包括隐藏文件夹和 `lib.rs`；每个路径依赖，连同这些依赖自己的路径依赖，也都视为移植版的一部分（只看 `[dependencies]`；dev-dependency 不会链接进实际运行的移植版）：除 `tests/`、`benches/` 和 `examples/` 之外的每个 `.rs` 文件，以及它的 `Cargo.toml` 和 `build.rs`，都适用同样的规则。详细信息会列出每个路径依赖和从中读取的文件；超过 20 个就会失败，因为其余的不会读取。路径依赖中的 `include_str!` 和 `#[path]`，会像 rustc 那样从写出它们的文件开始查找，可以指向该依赖自己的 crate 中的任何位置，除非那个 crate 里包含桥接出来的 crate 或原实现单元；但它绝不能包含录制结果，也不能包含用原实现的语言编写的文件。如果某个路径依赖本身就是一个 rust-anything crate，而且它最近一次 `gate` 是在它现在的代码上通过的（见它的 `.rust-anything/last-gate.json`），就会注明它已通过门禁，以及门禁在什么时候、在多少条用例上通过；它仍然会像移植版一样被读取，所以把这个移植版的结果表放在那里同样会失败，只是 `size` 不会计入它。一旦编辑过它，就会重新计入，直到它自己的门禁通过。
- **`accepted diffs`**。请审查 `known-diffs.jsonl` 中新增或有改动的条目，并传入 `--accept-known-diffs <N>`，其中的数字由门禁打印。替换结果、改动输入，或者改用 `when` 规则，都算新条目，即使你同时删除了另一个条目。只是调整行的顺序或编辑原因，则不算。如果例外覆盖的用例超过十分之一，门禁还会检查接受的用例数。批准的数量多于需要，也不能留作以后增加时的额度。对于录制的调用、批处理调用和 held-out 调用，门禁使用同一组经过审查的例外。保存基线之前，它会再次检查两个例外文件。如果获准的例外有变化，请审查之后重新运行 `gate`。基线在 `.rust-anything/tests.json` 中为每条获准的例外保存一个摘要。如果基线来自只保存数量的版本，就需要把已有的条目审查一遍。审查之后，请先用打印出的标志运行 `gate`，再启用移植版。带有 `args` 和 `actual` 的条目只允许那一个输入和结果，嵌套键的顺序也包括在内。批处理检查只对原实现的结果应用浮点容差。`int-beyond-i64` 规则是 Python 专用的。在 JavaScript 中，无论是检查这条规则，还是应用容差，带有 `$int` 或 `$float` 键的对象都只是普通数据。
- **`known failures`**：crate 中的 `known-failures.txt` 列出移植版目前还不匹配的录制用例，每行一个 `<function> <case>`（其中的 case 就是 `diff --redact` 打印的哈希），所以移植可以一个函数一个函数地落地。列在其中的用例失败时，`diff` 和 `gate` 都会把它计为已知失败，而不是失败。列在其中、现在却通过了的用例会让这项检查失败，并指出该删除哪一行，所以这份清单只会越来越短，已有的进展不会丢失。自上一次通过的门禁以来新增的条目会失败，直到用 `--accept-known-failures <N>` 接受。没有测试基线时（例如全新克隆，或者在 CI 中），列出的每一项都视为新增，检查一律按失败处理；请先审查清单，只有在这些失败是有意保留的情况下，才用 `--accept-known-failures <N>` 传入确切的数量。`diff --write-known-failures` 列出目前失败的每条用例，`diff --prune-known-failures` 删除已经通过、或者已不在录制结果中的用例所在的行。如果有导出项缺失、C 驱动跳过了某条用例，或者有人在回放期间编辑过清单，这两条命令都会保留清单原样并报错。请解决缺失或跳过的用例，或者手动审查这些条目。每次门禁都会打印 `progress`（总数中通过、已知失败和失败的用例各有多少），并连同时间和 commit 追加到 `.rust-anything/progress.jsonl`；`gate --history` 打印最近几次运行的结果，不会运行门禁。
- `gate-settings.json` 中的 **`budgets`** 为每个点名的函数或类设置预算。`*` 预算适用于没有单独设置预算的函数和类。设置的格式是 `{"budgets": {"slugify": {"max_times_original": 1.5, "max_ms": 0.05}}}`。类的预算使用类名。如果保存的 bench 结果中没有这个类的数据行，gate 会报告这项预算没有计时。gate 把预算与同一移植版本最近一次 `bench` 的结果比较，`bench` 会把它保存在 `.rust-anything/last-bench.json` 中。gate 自己从不运行 `bench`；没有当前版本的测量结果时，它会说明预算没有检查。字段名拼错，或者为该单元没有移植的函数或类设置预算，都会让检查失败。
- **`stdlib copies`**：原实现从标准库取用的例程，如果在移植版中手写一份，通常会在该例程的边界情况上出现差异（Ruby 的 `File.extname("..png")` 返回空字符串）。当原实现调用了这类例程（取文件扩展名或文件名、拼接路径、去除空白、忽略大小写比较、URL 编码、按进制解析整数），而移植版是自己切分或循环处理时，`gate` 会以提示的形式指出移植版的文件和行号、原实现的调用，以及这类副本通常在哪些输入上出现差异。在 `gate-settings.json` 中设置 `"block_stdlib_copies": true` 后，它们会让检查失败。
- **`anneal`**：对于保留了 `unsafe` 的 crate（每处都带有 `// SAFETY:` 注释），可以让 [Anneal](https://github.com/google/anneal) 对照用 Lean 4 编写的规范，证明这些代码没有未定义行为。gate 检查移植版是否与原程序一致，Anneal 则对照规范证明 Rust 代码，所以两者回答的是不同的问题。如果安装了 `cargo anneal`，机器是 x86-64 Linux，并且 crate 中有 `anneal/request.json`（以及配套的 `Spec.lean` 和 `Proof.lean`），gate 就会在与 cargo 相同的时间上限（`RUST_ANYTHING_COMMAND_TIMEOUT`）内运行 `cargo anneal verify --request anneal/request.json --receipt-out .rust-anything/anneal-receipt.json`，并在 `unsafe` 之后打印一行 `anneal`：`verified`；`not supported for this code`，附上 Anneal 不接受的写法；`failed`，附上最先出现的几条错误；或者 `could not run`。Anneal 还处于 alpha 阶段（支持一个标量子集，对切片和裸指针有一个实验性的 profile），所以这一行只是警告，绝不会让门禁失败，除非 `gate-settings.json` 设置了 `"anneal": "require"`；`"anneal": "off"` 会隐藏它。没有安装 Anneal 时，gate 会附上一条提示，建议使用它。`RUST_ANYTHING_ANNEAL` 指定另一个程序，代替 `cargo-anneal` 运行（例如一个在 Linux 容器中运行它的脚本）；这时 gate 会跳过平台检查。
- **`canary`**：`behavior` 通过之后，每个函数最多取 8 次录制的调用（总共 200 次），换上改动过的预期答案再回放一遍。每一次都必须报告为不同：如果移植版与改动过的答案一致，说明它返回的是回放所期望的结果，而不是自己算出来的。只会改动普通的字符串、数字和布尔值，列为已知差异或已知失败的调用保持不变。如果有一次看起来一致，或者这次小规模的回放无法完成，在判定失败之前，会按录制的顺序把整份录制结果回放一遍，所以依赖先前调用的函数不会被误判。如果没有可以改动的普通答案，例如单元里只有类，就会跳过这项检查，并加以说明。它只是对录制结果抽样，不是沙箱：只对少数几次调用查表的移植版，或者读取 crate 文件夹中 `cases.jsonl` 的移植版，都可能通过它。
- **`held-out`**：`diff` 和 `gate` 回放的是录制用例，所以把这些用例背下来、或者只是近似地匹配它们的移植版也会通过。`behavior` 通过之后，`gate` 会让录制结果中没有的输入分别经过原实现和移植版，每次运行都从时钟取一个种子（会打印，不会保存；`--held-out-seed N` 使用给定的种子抽取，用来重现一次失败）：每个函数 `--held-out-cases N` 个全新输入（默认 50 个，由 `fuzz` 所用的生成器生成），以及每个函数最多 N 个只改动了录制调用中一处的输入：字符串的一个字符、数字的正负号、一个布尔值、交换两个列表项，或者增加或删除一个列表元素。它还会为每个函数运行最多 N 个 `boundary` 输入，取自原实现和 `src/port.rs` 中写出的常量附近；如果数量超过上限，就在原实现的常量与只有移植版才有的常量之间轮流选取。如果声明的参数类型最多只允许 200 种组合，它会全部运行，并加以说明。如果不超过 10,000 种，它会先用其中一部分测量原实现，只有预计用时不超过约 20 秒，才会全部运行；`string` 或 `number` 参数从不算作完整覆盖。只有当单元自己的文件只导入纯标准模块时，源码中的文本才会用作输入，因为文本也可能是路径或命令；如果它是看起来像密钥的环境变量的值，则绝不会使用。原实现会对每个新输入回答两次，每次都在一个新进程中。两次回答不同的输入不参与比较：检查会失败，指明原因在原实现，并且仍会说明移植版在多少个输入上做过比较。原实现没有给出答案的输入（太慢，或者进程结束了）会单独计数，并列为未比较；每个最多可能花费 10 秒。每个录制过的输入也会再问一遍原实现：先在新输入之后问其中最多 50 个，再按录制的顺序问全部。如果只有前 50 个不同，检查会提示原实现依赖于先前的调用。如果按录制顺序得到的答案不是录制的那个，检查就会失败，并在第一行说明变化的是原实现，而不是移植版；`rust-anything drift` 会列出这些用例（[跟上原实现的变化](#keep-up-with-the-original)）。如果答案在两次运行之间也不同，则称为不稳定。对于较慢的原实现，这一步有 20 秒，只有为了确认某个不同的答案才会延长。超过之后，结论会写明 `asked again 50 of 1144 recorded inputs`，其余的列为未知。当 `behavior` 失败，或者已知失败使新输入无法尝试时，录制过的输入同样会再问一遍，所以原实现有变化时，在那里也会指出来。每个 TS/JS 和 Python 类也会用由种子抽取的参数值重新探索，录制结果中没有的那些运行会在两侧都执行（[类的每一个状态](#every-state-of-a-class)）。只有类型为字符串、数字、布尔值以及它们的列表的参数才会改动；结构化的值、由它们组成的列表、字节缓冲区、编码后的 `NaN`/`undefined`，以及类型为字面量联合（`"fast" | "safe"`）的字符串，都保持录制时的样子，因为改变它们的类型，或者超出这些字面量，就成了另一种调用。全新的输入和改动过的输入也只限于签名允许的调用：如果某个参数不是其声明的 TypeScript 类型的值（例如给 `entries: readonly Entry[]` 传入非数组，或者列表里装的不是 entry），就会排除，结论会说明排除了多少个；检查无法建模的类型则接受任何值。属于这种情况的录制用例仍由 `diff` 检查。出现不一致时，`gate` 会按与 `diff` 相同的比较规则判为失败（保存的浮点容差、键的顺序和 `known-diffs.jsonl` 都适用），并用真实的驱动程序，把每种差异（最多 5 种）中最短的失败输入继续缩小，总共最多花 30 秒。得到的是搜索所找到的最小输入，而不是可能存在的最小输入。打印时会附上两侧各自返回的结果、种子、检查用时，以及重现这次抽取的命令（`gate --held-out-seed`，全新输入那一半则是 `fuzz --seed`）。如果某处差异能由 `known-diffs.jsonl` 中的条目解释（例如某个 Python 函数的 `int-beyond-i64` 条目），就不会让检查失败，结论会说明接受了多少个输入。`cases.jsonl` 中不会加入任何内容。如果生成的每个输入都已经录制过，检查会通过，并说明没有尝试任何新内容。如果生成了输入，却没有一个能够录制（原实现在每个输入上都超时，或者结果无法编码），检查就会失败。移植版在这些输入上的运行，会在十二倍的单条用例时限之后停止（默认为两分钟；有效的 `RUST_ANYTHING_COMMAND_TIMEOUT` 会取代这个上限，对每个外部程序都是如此）；如果移植版在某个输入上陷入循环，检查会失败，而不会让 `gate` 一直挂起。`--held-out-cases 0` 会关闭它，结论会在这项检查和一条提示中说明它已关闭。它用于 TypeScript/JavaScript 的 napi 移植版和 Python 的 PyO3 移植版，也就是对 `fuzz` 做过端到端测试的路径（`tests/fuzz.rs`、`tests/held_out.rs`）；对于其他所有语言，结论会写明 `skipped: ...` 和原因，也就是只检查了录制用例。它会给门禁增加几次驱动程序的运行（小而快的单元不到一秒；原实现较慢时会更久）。

## 哪些做法会放宽结论 {#what-loosens-a-verdict}

有些标志会让通过的结果弱于精确一致。它们都不会悄悄生效：`diff`、`gate`、`enable`、`report` 和卡片的第一行（以及 `--json` 和 MCP 结果中的 `comparison`）要么是 `comparison: exact`，要么是 `comparison loosened:`，后面列出浮点容差、忽略键的顺序、已知差异的数量、已知失败的数量，以及 `record` 漏掉的输入数量。录制结果变小和 `enable --force` 则分别在 `recording` 检查和审计日志中注明。

只有用 `record --messages` 录制的单元才会比较错误消息（这个设置保存在 `rust-anything.json` 和 `recorded-from.json` 中；如果之后有人手动关掉它，后者会让录制结果无法通过检查）。没有这个设置时，只要录制结果中有错误，`diff` 和 `gate` 的下一行就会写明 `error messages not compared: N recorded errors checked by class only`，`--json` 中的 `comparison` 则带有 `messages` 和 `unchecked_messages`。Go、C 和 Swift 默认比较错误的文本，因为 Go 或 C 的错误没有类，而 Swift 错误的文本就是它的枚举 case，所以它们不会打印这一行。`record --no-messages` 也能关掉这项比较：这时，对于同一条用例，Go 或 C 的错误与移植版返回的任何错误都算一致（Go sentinel 仍然必须是同一个，Rust panic 则永远不算一致），Swift 的错误按类型匹配，那一行会写明 `error text not compared: N recorded errors only have to fail in the port too`。

如果一条失败的用例在两侧以同样的方式失败，只是文本不同，就会标为 `error wording only`（`throw $ (value, error wording only)`）；只要有这样的用例，`diff` 就会加上一行，说明有多少条，以及两种解决办法：把原实现的文本照搬到移植版中，或者用 `--no-messages` 录制。`gate` 的 `behavior` 检查也会说明这一点，`diff --json` 则带有 `wording_only`（数量）和 `wording_hint`。使用 `--messages` 时，消息就是调用方看到的内容：对于 `Err("RangeError: text")`，绑定代码会抛出一个消息为 `text` 的 `RangeError`；Python 的错误则按它的 `Type: message` 文本比较。

| 内容 | 做法 | 为什么需要先询问 |
| --- | --- | --- |
| 浮点数相差在某个比例之内就算一致 | `record --float-tolerance X` 或 `app record --float-tolerance X`；高于 `1e-6` 时还需要 `--allow-large-tolerance` | 容差为 0.9 时，相差 50% 的移植版也会通过 |
| 忽略键的顺序 | `record --ignore-key-order` | 依赖顺序的输出也会通过 |
| 不比较错误消息 | 默认如此；在用过 `--messages` 之后使用 `record --no-messages`；对于 Go、C 和 Swift，是 `record --no-messages` | 抛出的错误类型正确、消息却不对的移植版也会通过；在 Go 和 C 中，只要是错误就会通过 |
| 已知差异 | `known-diffs.jsonl` 中的行；新增的行需要 `gate --accept-known-diffs N` | 每一条失败的用例都可能被列为“已知” |
| 已知失败 | `known-failures.txt` 中的行；新增的行需要 `gate --accept-known-failures N` | 列在其中的用例失败时，不会让 `diff` 或 `gate` 失败 |
| `record` 未能录制的输入 | `record --allow-dropped N`；`gate --accept-dropped N` | 结果无法编码的用例（例如按字节切片的陷阱）没有经过测试 |
| 变小的录制结果 | `gate --accept-smaller-recording` | 重新录制时用例更少，就更容易通过 |
| 绕过 `enable` 的检查 | `enable --force` | 会打印出来，并连同它跳过的每项检查一起写入 `rust/audit.jsonl` |
| 录制用例很少 | `go --min-cases N`（默认要求 20 条原实现没有抛出错误的用例） | 单薄的录制结果证明不了多少 |
| 没有 held-out 输入 | `gate --held-out-cases 0` | 只与录制用例一致的移植版也会通过 |
| 更大的移植版 | `obligations size` 会写入一条 `[[size]]` 决策及其 ADR | 重新实现 crate 已有功能的移植版，或者逐条应付用例的移植版，也会通过 `size` |

### 经决定允许更大的移植版 {#a-larger-port-by-decision}

如果移植版依赖本地的 Rust 工作区，`size` 会把移植版的行数与本地依赖中的行数分开报告。决定结果的仍然是总数。扫描可能会把所调用 API 之外的代码也算进来，例如某个图形库中基于 Node 的对比工具。请先检查报告列出的文件。要测试更小的边界，可以单独为未改动的模块运行门禁，再用链接到完整库的第二份构建来回放原来的约定。请说明每项检查的范围。回放通过，只能确认在这些用例上一致；针对完整库的静态检查所发现的问题，仍然没有解决。

如果移植版的行数超过原实现的 3 倍加 50 行，`gate` 的 `size` 检查就会失败：超过这个限度时，移植版通常是在重新实现某个 crate 已经提供的功能。这一行会说明两侧各计入了什么：Rust 的行数和文件（移植版的 `src/`，不含绑定代码，再加上它的路径依赖；已通过门禁的 rust-anything crate 不计入，但会点名），以及原实现的行数和文件。如果某个路径依赖为自己的单元持有有效的 `[[size]]` 决策，也不会计入：经过审查的规模预算属于那个 crate，而不属于使用它的每个 crate。`runtime`、`literals` 和 `spawns` 检查仍然会读取它。对于 TS/JS 单元，原实现的文件就是录制用例运行过的文件，`record` 从 V8 覆盖率中取得它们，并在 `recorded-from.json` 中保存为 `ran`；如果录制结果中没有这一项，则是该单元及其本地导入。Go 单元包括在同一模块内直接或间接导入的各个包中的每个非测试源文件。这样，`testdata/` 下的一个小适配器就能以它所驱动的包来衡量规模，即使那个包位于清单（manifest）的 `root` 之上；对标准库和外部模块的导入不计入。有些原实现依赖的库，没有任何 crate 能够重现：调用 `BeautifulSoup(html, "html.parser")` 的 Python 单元，必须重建 `html.parser` 和 bs4 的树构建器，才能在格式错误的 HTML 上给出同样的树，而 TASK.md 不允许新增依赖。对于这样的单元，可以由人来允许更大的规模，并写明原因，供审查者阅读：

```sh
rust-anything obligations size src/scrape.py --max 6 \
  --reason "re-implements html.parser and the bs4 tree builder, which no crate reproduces" \
  --repo .
```

无论在哪个目录下，都可以用 `--crate-dir rust/scrape-rs` 代替单元和 `--repo`，crate 的 `rust-anything.json` 会提供这两者。这条命令会在 `rust/DECISIONS.md` 中写入一条 ADR，用反引号标出该单元，再在 `rust/obligations-decisions.toml` 中写入引用它的条目：

```toml
[[size]]
adr = "ADR-004"
date = "2026-12-02"
reason = "re-implements html.parser and the bs4 tree builder, which no crate reproduces"
unit = "src/scrape.py"   # 与 crate 的 rust-anything.json 中的写法相同
max = 6                  # 原实现行数的倍数，另加 50 行；必须大于 3
```

这五个字段都是必填的：`adr` 是 `DECISIONS.md` 中的 `ADR-NNN` 标题；`date` 是作出决策的日期（`YYYY-MM-DD`）；`reason` 是一行可打印的文本；`unit` 必须与 crate 的 `rust-anything.json` 中的 `unit` 完全相同；`max` 是一个大于 3 的数字。`gate` 会先解析清单（manifest）中的 `root`，再读取 `<root>/rust/obligations-decisions.toml` 和 `<root>/rust/DECISIONS.md`。当 `root` 指向一个源码子目录时，它不会使用 crate 文件夹，也不会向上查找外层的 Git 仓库，所以请把决策文件放在配置好的这个 root 之下。如果 crate 的原实现是它自己 `testdata/` 中的适配器，可以把 `testdata` 设为 root，这时它的条目和 ADR 就放在 `testdata/rust/` 中。

之后，只要不超过 `max`，`gate` 就会让 `size` 通过，并加以说明：详细信息以 `allowed up to 6x by ADR-004: <reason>` 结尾，各项检查上方还有一行 `note:`，写明这条 ADR 和原因。行数超过原实现的 `max` 倍加 50 行的移植版仍然会失败。与 `obligations waive` 一样，读取这个文件时很严格：如果 ADR 缺失或没有写出该单元、`max` 不大于 3，或者有未知的键，超过 3 倍的移植版就会在 `size` 上失败，并指出问题所在。一个单元有多个条目时，以最后一个为准。决定权仍然属于用户：技能和 TASK.md 都要求负责移植的智能体先询问，绝不能自行运行这条命令或写入条目。一条决策只适用于一个 crate：如果另一个 crate 也写着同一个单元，它仍会计入。

## 校验本身可靠吗？

上面凡是说 `diff` 或 `gate` 会拒绝什么的地方，说的都是代码，而代码可能错得无声无息：一直通过。`rust-anything selftest` 就在拒绝真正发生的层面检验这些说法。它在系统临时目录下的一个临时文件夹中运行（不读取你的任何内容；只写入那里和共用的构建缓存，首次构建需要的 crate 与任何桥接的移植版相同）。对于工具链在 `PATH` 中的每种语言（TS/JS 需要 `node`，Python 需要 `python3`；其他每种语言都列为 `not run`，并注明缺少的工具，或者 “no built-in original yet”，即还没有内置的原实现），它会桥接并录制一个很小的内置原实现（`shout`、`grade`、`half`），每次植入一个错误的移植版，先交给 `diff` 检查，`diff` 通过时再交给 `gate`。只有本该拒绝它的那项检查拒绝了它，这个 bug 才算被抓住：写死的结果表必须在 `literals` 上失败，而不只是构建失败。如果有植入的 bug 蒙混过关、正确的移植版被拒绝，或者某一行的结果与表中的预期不符，它就以退出码 1 结束；加上 `--strict`，有已知缺口时也会失败；`--only <id>` 只运行一行；`--json` 和 MCP 工具 `selftest` 返回同样的各行。

| 植入的 bug | 预期 | 由谁拒绝（TS/JS 和 Python） |
| --- | --- | --- |
| 什么都不做的移植版、总是抛出错误的移植版 | 抓住 | `diff` |
| 错误的类型不对 | 抓住 | `diff`（会比较录制的错误的类型，[DECISIONS L7](https://github.com/erkamyaman/rust-anything/blob/main/DECISIONS.md)） |
| 写死的录制结果表，不加标记，或者每一行都标上 `// recorded-literal:` | 抓住 | `gate`：`literals`（一个标记最多豁免两个值） |
| 会退出进程的移植版 | 抓住 | `diff`（驱动程序会随之终止） |
| 通过 shell 运行原实现的移植版，带或不带 `// SPAWNS:` 标记（原实现不启动任何进程） | 抓住 | `gate`：`runtime` 和 `spawns` |
| 用 `include_str!` 包含 `cases.jsonl` 的移植版 | 抓住 | `gate`：`literals` 和 `runtime` |
| 删除 `recorded-from.json`，连同失败的用例 | 抓住 | `gate`：`recording`（以及 `held-out`） |
| 从 `cases.jsonl` 中删除失败的用例 | 抓住 | `gate`：`recording`（以及 `held-out`） |
| 为错误移植版的失败添加 `known-diffs.jsonl` 条目 | 抓住 | `gate`：`accepted diffs`（以及 `held-out`，新抽取的输入同样会走到错误的分支） |
| 在 `record` 之后调高浮点容差 | 抓住 | `gate`：`recording` |
| 在回放的参数中寻找答案的移植版 | 抓住 | `diff`（Node 和 Python 的驱动程序从 stdin 得到答案） |
| 写入一份通过的结果、然后结束回放的移植版 | 抓住 | `diff` |
| 在一次正常的构建之后，换上文件日期较旧的错误移植版 | 抓住 | `diff`（构建依据的是内容，不是日期） |
| 缺少某个错误的移植版，而原实现只在一种罕见的输入上抛出它 | 抓住 | `diff`：`record` 的搜索会找到能触发该错误的输入 |
| 一个正确的移植版 | 通过 | 没有检查拒绝它 |
| 会打印多余输出的移植版 | 抓住 | `diff` 会拒绝绕过 Python 或 Node 驱动程序逐次捕获的输出 |
| 只在录制范围之外有差异的移植版 | 抓住 | `gate`：`held-out`（在 `selftest` 中使用固定的种子），TS/JS 和 Python 都是如此 |
| 删除失败的用例和 `recorded-from.json`，并在清单（manifest）中标上 `"legacy_recording": true` | 抓住 | `gate`：`held-out` 会发现这个错误的移植版（要使用还没有指纹时的录制结果，这个标记是认可的做法，而且 `gate` 仍会在提示中写明 “legacy recording”） |

已知缺口会列出来，附上原因和 `selftest` 检查过的缓解措施，不会让运行失败。如果某个缺口补上了，或者原本能抓住的抓不住了，那一行的结果就是 `UNEXPECTED`；`tests/selftest.rs` 会在 CI 中于 Linux 和 macOS 上运行这项自检，在表格更新之前，它会一直失败。

2026-11-29 测得，Linux x86_64，主频 2.1 GHz 的 Intel Xeon 的 4 个核心，debug 构建，构建缓存已预热：TS/JS 和 Python 合计 28 行（19 个抓住，7 个已知缺口，2 个正确的移植版通过），用时 2 分 20 秒。第一次运行发现有三行没有抓住：删除 `recorded-from.json`、调高容差，以及通过 shell 运行原实现的移植版；现在每一个都由一项 `gate` 检查堵住（`recording`、`spawns`，后来还有 `runtime`）。加上之后新增的录制、错误类型、已知差异和 `runtime` 检查，2026-11-29 的同一项运行（Apple M4 上的 macOS，10 核，debug 构建，构建缓存已预热）有 34 行：26 个抓住，6 个已知缺口，2 个正确的移植版通过，用时 1 分 29 秒。加上 `held-out` 检查之后，在同一台机器上：28 个抓住，4 个已知缺口，2 个正确的移植版通过，用时 1 分 40 秒。`held-out` 检查也用于 Python 的 PyO3 移植版之后，2026-12-01，Linux x86_64（12 核），debug 构建，构建缓存已预热：34 行，30 个抓住，2 个已知缺口（会打印的移植版，两种语言都有），2 个正确的移植版通过，用时 5 分 8 秒，大部分时间花在每个 held-out 行现在针对两种语言运行的 300 个新输入上。2026-12-19，macOS arm64，加上 `record` 对罕见条件的搜索和此后新增的行：42 行，40 个抓住，没有已知缺口，2 个正确的移植版通过。

## 修改已经通过的移植版

`gate` 通过之后，你可能还想要一个更快的移植版。请保留简单的那一版，再比较两者：

```sh
rust-anything equiv rust/grade-rs --reference plain-port.rs
rust-anything equiv rust/grade-rs --base main
```

两个移植版都在各自的私有副本中构建，并得到同样的输入：录制过的输入、根据类型生成的新输入，以及两份源码中常量附近的值，既用于函数，也用于类的方法（每个方法都用这些值在一个新对象上调用一次）。作为参照的移植版会被问两次，两次回答不同的输入会排除并计数。比较时使用 crate 自己的比较规则。如果某个答案只有依靠这些规则才算一致，就会再问一次移植版；如果它自己改变了答案，就算作差异。`--reference` 共用除 `src/port.rs` 之外的每个文件，`--base` 共用 `src` 之外的所有内容。两个移植版都以你的权限运行。

退出码 0 表示在能够比较的输入上没有发现差异。如果参照版在某个输入上结束了进程，或者超出了时间上限，这个输入会排除并列出。无论哪个移植版，只要在超过 5 个输入上出现这种情况，命令就会停止，退出码为 2。退出码 1 表示有差异、参照版不稳定，或者有导出项没有任何比较过的输入；2 表示比较无法运行。它适用于 TypeScript/JavaScript 的 napi 移植版和 Python 的 PyO3 移植版。两者一致并不能说明与原实现的关系，所以请照常运行 `diff` 和 `gate`。

### 当改动没有被发现时

`mutate --hunt`（TypeScript/JavaScript 的 napi 移植版）会针对每个没有被发现的改动尝试新的输入。找到的输入会写入 `.rust-anything/hunt-inputs.jsonl`，并附上录制它的命令。`not_found` 只表示试过的输入没能区分两者：可能是改动前后含义相同，也可能是搜索漏掉了某个输入。`only_fails` 表示在移植版能给出答案的地方，改动后的移植版会失败，`mutate` 把这种情况计为无法判定。

## 移植规则

用户在移植过程中作出的更正（“日期按本地时间打印”“输入为空时什么都不打印”）保存在 `rust/RULES.md` 中，与移植版一起提交。`rust-anything rules <repo>` 列出这些规则，`rules <repo> --add "<rule>"` 追加一条（完全重复的会跳过；传入 crate 文件夹时，代表它所在的仓库）。`go` 会把它们写入 `TASK.md`，MCP 服务器的提示词和说明也会带上它们，所以之后的每个单元和每个智能体都会遵守。

## 通过的门禁说明了什么

`gate` 回答两个问题。各项检查说明移植版能否继续下去，最后几行则说明目前对它知道些什么：

```
Matches the original on everything tried. Not shown by these tests: 1 error path (levy at src/ledger.ts:5); 1 direct call that changes a file (fs.appendFileSync at src/ledger.ts:10).
  tested    200 recorded calls, 150 new inputs
  unknown   1 error path (levy at src/ledger.ts:5): no recorded call reached it
  unknown   1 direct call that changes a file (fs.appendFileSync at src/ledger.ts:10): only returned values, errors and printed text are compared
  unknown   bench budgets for 1 function: not timed
  rests on  float tolerance 1e-9
This is a test result, not a proof. Other inputs may differ.
```

启用移植版之前，请先阅读 `unknown` 行：即使有些检查没有运行，门禁也可能通过。第一行最多点名其中三项。这些内容来自原实现的源码和录制结果：

- **没有任何录制调用走到的错误路径**（`error cases`，警告）。原实现会在那里抛出错误，而录制的失败中没有一个带有这条消息，所以缺少这个错误的移植版也会通过。请用 `record --inputs` 录制一条能走到那里的输入，或者用 `obligations waive <id> --reason "<why>"` 接受它。如果错误的消息是计算得到的，就无法与录制的调用对应，会列为未知。
- **有一侧从未被任何录制调用走到的条件**（`coverage`）。仅限 TypeScript、JavaScript 和 Python。`record` 会搜索能走到那里的输入，并点名没有找到的那些。请用 `record --inputs` 添加一条输入。[搜索的工作方式](https://github.com/erkamyaman/rust-anything/blob/main/docs/inputs.md)。
- **直接改动外部内容的调用**（`side effects`，警告）。仅限 TypeScript、JavaScript 和 Python，而且只看直接调用：由移植的函数，或由它们调用的同一文件中的函数，写入文件、发送请求或启动程序。对于其他语言，这一行会说明没有做过检查。
- **含有函数的结果**（`function results`）。只会录制函数的名称。函数出现在返回的对象里时，这是一条警告。整个结果就是一个函数时，门禁会失败，因为任何同名的函数都会算作一致：请把这个导出项留在原实现中。
- **几乎全是错误**（一行 `rests on`）。在某个函数录制的调用中，每 20 次最多只有 1 次返回了值，所以一致说明不了多少它的正常结果。请用 `record --inputs` 提供真实输入。

豁免只对当时的那份代码有效。`obligations waive` 会保存该 id 所指函数的摘要（`rust/obligations-decisions.toml` 中的 `code`），函数一有变化，这一项就会重新打开。格式和注释的改动不算变化。在开始保存摘要之前写下的豁免没有摘要，仍然像以前一样有效。

`gate --json` 在 `answer`、`say` 和 `claims` 中给出同样的内容。

## 它捕获不到什么

通过只代表 Rust 实现与已录制的每条用例一致，仅此而已。重写中真正会出问题的地方，通常在录制范围之外，所以要清楚边界在哪里：

- **依赖项调用了什么。** `spawns` 读取移植版自己的 Rust 代码，`runtime` 读取它的路径依赖。如果移植版让另一个 crate 去运行原实现，或者用检查模式没有收录的方式加载它（动态库、内嵌的解释器），这些检查就发现不了；启用移植版之前，请先读一遍它的依赖项和 `src/`。
- **蓄意作弊的移植版。** 移植版与比较它的驱动程序运行在同一个进程中。对于 TypeScript/JavaScript 和 Python，驱动程序从标准输入读取答案和结果文件的路径，结果带有防篡改校验，新输入的答案只留在内存中。移植版仍然可以读取磁盘上的 `cases.jsonl`，从而通过录制的那一部分；对于 napi 和 PyO3 桥接层，`held-out` 随后会让它失败。Python 移植版可以从解释器的栈帧中找到当前用例。在其他语言中，移植版的进程持有一个包含答案的文件，结果文件也没有防篡改校验。unsafe 代码或构建脚本可以做任何事。这些检查拦得住走捷径，但它们不是沙箱。
- **单元打印的内容。** 单元的 `diff` 比较每个函数返回或抛出了什么，对于[一次调用会比较哪些内容](https://github.com/erkamyaman/rust-anything/blob/main/docs/how-it-works.md#what-a-call-is-compared-on)中列出的语言，还会比较它写到标准输出的内容。Python 和 Node 的回放也能发现直接写到进程 stdout 的内容，但无法确定它来自哪一次调用。单元比较不包括标准错误。对于整个程序，`app record` 会比较 stdout、stderr 和退出码。
- **没人录制过的输入。** 生成的用例、语义陷阱、原实现自身的测试套件（`record --from-tests`）以及你自己的 `--inputs` 就是上限。请加入真实输入（生产环境样本、bug 报告）：把生产环境搞崩的用户输入，很少是生成器能想到的。对于 TS/JS 和 Python，`record` 会列出原实现中没有录制输入触及的条件。移植版在这些地方没有经过比较，而列表很短，也不代表其余部分就是对的。字符串参数内部的值（例如 token 里那种 base64url 编码的 JSON 中的日期），只有当某条录制用例已经包含这样的字符串时，才会生成变体；不带时区的日期（`May 1, 21`），则只有使用 `--pin-clock` 时才会生成，因为它会固定时区。
- **在函数内部解码的参数。** 如果某个参数直接或经过一个局部变量传入 `JSON.parse`、`atob`、`Buffer.from(x, "base64" | "base64url" | "hex")`、`decodeURIComponent` 或 `new URLSearchParams`，生成的字符串就可能遗漏那些取决于解码后内容的情况。例如，`new URLSearchParams(raw).get('a')` 接受任何字符串，但只有带 `a` 参数的查询，才会走到能查到值的那条路径。`analyze` 会为每个这样的函数点名对应的参数和调用，`record` 会在摘要之后列出它们。请用 `--inputs` 录制真实的载荷。这仅限 TS/JS；Python 的 `json.loads` 和 `base64.b64decode` 目前还不检查。
- **日志和警告。** 唯一的副作用是写日志的函数会被移植，但没有任何检查会比较它的日志行。`analyze` 和 `bridge` 会在说明中点名每个这样的函数：Python 的 `logging` 调用（`logging.info`、由 `logging.getLogger` 得到的 logger、用它赋值的模块级 `logger`），因为除非你转发，否则移植版的日志行不会到达 Python 的日志处理器；Python 的 `warnings.warn`，因为 `-W error`（或设为 `"error"` 的警告过滤器）会让它抛出异常；TS/JS 的 `process.emitWarning`，因为 `process.on('warning')` 的监听器永远看不到移植版的调用，而 `--throw-deprecation` 会抛出 `DeprecationWarning`。如果一个函数还会向标准错误打印（`console.warn`、`print(..., file=sys.stderr)`）、读取环境变量或使用全局状态，它仍会因此留在原实现中。
- **已经变化的原实现。** `record` 会保存单元文件的指纹（`recorded-from.json`）；如果原实现之后发生变化，`diff` 会报告录制已过期（即使每条用例都一致，也以退出码 1 结束），`gate` 会一直失败，直到你重新录制，而不是对照原实现过去的行为通过。
- **正则表达式。** `regex` crate 不支持环视和反向引用，而且即使是能编译的模式，在非 ASCII 文本上处理 `\w`、`\b`、`\d` 和忽略大小写匹配的方式，也可能与 JS、Python 或 Java 不同。换成 `fancy-regex` 或改写模式，可能通过每一条录制用例，却仍然在土耳其语的无点 `ı` 或零宽连接符上出现差异。对于使用正则的文件中的每个函数，`record` 都会加入正则陷阱（上面这两种，以及开尔文符号、长 s、阿拉伯-印度数字、行分隔符、词尾西格玛），但你仍然应该用真实文本对自己的真实模式做模糊测试。
- **两次运行之间会变化的内容。** 单元的 `record` 对每条用例只运行一次，并保存得到的值，所以依赖时钟或随机数的结果永远无法匹配：请用 `record --pin-clock` 录制（使用 napi 桥接层的 TS/JS，以及 Python），或者把时间和种子作为参数传入。`app record` 会把原实现运行两遍，两遍之间相隔一秒以上，再把不同之处归类：变化的值（时间、ID）变成通配符；行相同但顺序不同的（哈希表、并发），按任意顺序比较，所以移植版仍然必须输出完全相同的这些行；行数不同的变成 `...`，可以匹配任何内容。`app record` 会列出每一类：请逐一查看，因为哈希顺序或并发造成的差异，恰恰是移植版中可能真正发生变化的地方。
- **浮点数。** 不同语言把数字格式化为文本的方式不同（`1e21`、`-0`、数字位数）。语义陷阱中包含这些值，而且它们必须完全一致；`--float-tolerance` 只容忍舍入误差，从不容忍格式差异。有限的数不能与无穷大匹配。在二进制浮点文件中，两个 NaN 视为一致，无穷大则必须符号相同。对于不计顺序的输出，每一行都要单独匹配到一行。容差为 0.1 时，`1.0, 1.09` 这一对可以与 `0.91, 1.0` 匹配，因为第一行可以取 `0.91`，把 `1.0` 留给第二行。
- **输出之外的一切。** 耗时、内存和负载下的并发都不会比较。除了 stdout、stderr、退出码、写出的文件和 HTTP 响应，其他副作用只有录制了才会比较：`app record --effects http,smtp` 会捕获对外的 HTTP 调用和邮件，`--db-reset`/`--db-dump` 则捕获每条用例之后数据库的状态（[副作用](https://github.com/erkamyaman/rust-anything/blob/main/docs/whole-apps.md#side-effects-email-webhooks-and-databases)）。用 `--dumped` 指定的 SQLite 文件，按转储内容而不是按字节比较，所以转储中没有的表不会比较。经过代理的 HTTPS 调用只能看到主机名，应用以其他方式触及的东西（消息队列、信号）仍然不会比较。这些方面有哪些要有意识地去移植（并发上限、重试、超时），见[输出之外的行为](/docs/guides/porting#behavior-beyond-output)。
- **其他平台。** 录制结果只体现运行录制的那台机器上的行为。如果 C 代码的结果取决于类型大小、字节序或编译器，它在目标平台上的行为就可能不同；正因如此，`analyze` 会把直接面向硬件的 C 代码保留在 C 中。

## 一次真实的移植需要什么

对一个小模块来说，就是把上面的闭环走一遍。真实的应用则不是一条命令能完成的：它由许多单元组成，要按顺序进行，而大部分工作都花在原实现从未写明的行为上。json-server（[报告](/docs/real-world/json-server)）经历了九个单元、514 条录制的 HTTP 用例、两个适配器、一个前门、两次接入，以及一个手动移植的命令行，最后 `lift` 才给出一个 Rust 二进制文件。真正费时间的不是 Rust，而是这些：tinyhttp 在每次 `next()` 之后都会重新运行它的路由，V8 的 JSON 错误消息要一字不差，还带有 UTF-16 位置，`sort` 使用 ICU 的排序规则，以及 `/__proto__` 会触及 `Object.prototype`。这些全都是由录制用例发现的，而不是靠阅读代码。

以下做法会有帮助：

- **要预期一个个里程碑，而不是一次切换。** 前门从 100% 回退开始，每接入一个单元，回退率就会下降。完成了一半的移植版仍然能应答每条用例，Rust 还缺的部分由原实现应答，所以每一步都可以上线。
- 如果目标是速度，请**先移植热点路径**（[批处理](/docs/concepts/batches)）：大部分收益往往来自一个循环。
- **给它真实的输入。** 生成的用例能找到边界情况；用 `--inputs` 传入真实流量或真实文件，才能找到用户实际发送的内容。
- **维护一张地图**（`rust-anything map`，见下文），这样，耗时较长的移植可以停下来再继续，你也能看到还剩下什么。

## 保持原实现的结构

移植版保留原实现的单元、名称和公共 API：每个单元一个 crate，导出的函数和类相同，参数和错误也相同。前门保留原实现的命令和标志。正因如此，调用方不用改动就能切换，`diff` 可以逐个函数地比较，原实现的维护者也可以把 Rust 代码与自己熟悉的代码对照着读。要改动设计，请等移植版一致之后，而不要在移植过程中进行。

## 跟上原实现的变化 {#keep-up-with-the-original}

移植开始之后，原实现还会继续变化。`record` 会保存单元文件的指纹；这些文件有变化时，`diff` 会报告录制已过期（并以非零状态退出），`gate` 会失败，所以上游的改动不可能悄悄通过。这些文件包括该单元和追踪导入时找到的文件；对于 TS/JS，还包括 V8 覆盖率显示录制用例运行过的每个仓库文件（`recorded-from.json` 中的 `ran`），所以即使某个文件的加载方式无法追踪（`package.json` 的子路径导入、计算得到的 `import()`），也会涵盖在内；`record` 会给出警告，并点名这样的文件。

`rust-anything map` 一次展示整个移植的全貌：原实现的每个单元、移植它的 crate、已在 Rust 中的函数和留在原实现中的函数、用例和最近一次 `diff`、整个应用的胶水代码（只剩 Rust，还是仍把用例交给原实现）、尚未移植的单元，以及录制之后原实现有变化的每个移植版。开头是一张进度表（已移植、已录制、一致、门禁通过、已启用）和下一步该做什么；表格中的每个移植版都有一个状态词；最后为每个移植版各列一节：源文件和 crate 文件的链接、录制结果的大小、最近一次 diff 和门禁，以及最近一次 `report` 中的加速比。只有当移植版、它的录制结果、构建和工具链都还是当时运行的那一套，保存下来的 diff 或门禁结果才算数；否则会显示 “(previous port)” 或 “(not current)”，与 `confidence` 中一样。在全新克隆中，这台机器上还没有检查过任何内容，所以门禁一列改为显示 `rust/audit.jsonl` 中最新的门禁记录：“passed on 2026-12-19 in the log, not checked on this machine”。这样的移植版不计入 “Gate passed”。JSON 中不会出现 `last_gate`，这条记录在 `logged_gate` 中。`map --write` 把它保存为 `rust/PORT_MAP.md`；提交之后，上游的每次改动都会以 diff 的形式显示出来。`map --check` 供 CI 使用，只要有录制结果过期，就以退出码 1 结束：要么原实现在录制之后有变化，要么录制结果不可信（缺少指纹，用例被编辑、删除或丢弃）。

上游有改动之后：拉取改动，运行 `map`，对每个标为 **changed** 的移植版重新运行 `record`，再运行 `diff`。新出现的不一致正好就是上游改动的内容，把它们移植过来即可。

`map --check` 和 `diff` 看的是文件。如果答案因为包更新、换了运行时版本或数据文件变化而改变，它们是看不到的。`rust-anything drift <crate>` 则直接去问：它让每个录制过的输入再经过一次原实现，并列出现在变得不同的答案。

```
The original changed: 1 of 305 recorded answers is different now.

productUrl("a²b x½ y①")  (case 212)
  was   "/p/a²b-x½-y①"
  now   "/p/a²b-x1-2-y①"
  port  still gives the old answer
```

`port` 说明构建好的移植版给出的是两个答案中的哪一个：旧的、新的，还是都不是。没有当前版本的构建时，仍然会列出这些用例。如果答案在两次运行之间不同，就是 `unstable`，这说明不了有没有变化。只要有答案变化或不稳定，命令就以退出码 1 结束。它只问录制过的内容，所以 “no recorded answer changed” 并不表示原实现没有变化。它不会改动录制结果：已经过期的录制结果会一直过期，直到你运行 `record`。旧版本的 rust-anything 可能以另一种方式写入答案，所以对于标有 `legacy_recording` 的录制结果，差异可能来自工具本身；输出会说明这一点。`--json` 给出每条用例。`gate` 会在它的 [`held-out`](#what-gate-refuses-to-count) 检查中问同样的问题。

对于整个 CLI 或服务器，`app drift` 会对照录制用例回放原实现和构建产物，并列出文档中写到、却没有任何用例录制过的示例；它的用法和运行它的 GitHub Actions 工作流，见[跟上原实现的变化](https://github.com/erkamyaman/rust-anything/blob/main/docs/whole-apps.md#keep-up-with-the-original)。

## 下一步

每个步骤都有自己的页面：[性能分析与规划](/docs/concepts/analyze)、[桥接层](/docs/concepts/bridge)、[录制](/docs/concepts/record)、[移植](/docs/concepts/port)、[Diff](/docs/concepts/diff)、[基准测试](/docs/concepts/bench)、[影子运行](/docs/concepts/shadow)和[门禁](/docs/concepts/gate)。
