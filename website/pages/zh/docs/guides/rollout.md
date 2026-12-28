---
title: 逐步上线（灰度发布）
description: "把流量从原实现切换到移植版，每一步都可以撤销；切换之前先做镜像；缺陷上线的每种途径，各由哪项检查拦住。"
---

# 逐步上线（灰度发布）

如何把真实流量从原实现切换到移植版，让每一步都可以撤销，以及缺陷上线的每种途径，各由哪项检查拦住。如何编写移植版，见[移植指南](/docs/guides/porting)。

Shopify 通过边缘代理上的路由规则，把店铺前台逐个店铺地从 Ruby 切换到 Rust，每条规则都可以撤回（[90 days to Black Friday](https://shopify.engineering/rust)）。下面的做法来自 Shopify；给出的命令，则是 Rust Anything 为你的应用做同一件事的方式。Rust Anything 自己不路由生产流量：按百分比分流和金丝雀发布，是负载均衡器或代理的工作。

## 在路由层使用绞杀者模式

在两个系统前面放一个路由器，每次只迁移一块：新系统围绕旧系统生长，直到再也没有什么需要路由到旧系统。对整个应用来说，Rust 前门就是这个路由器：它掌管入口点，把尚无单元应答的命令或路由全部交给原实现。`app wire` 迁移一个单元，每次迁移之后 `app replay` 都必须保持 100%，回退率只降不升（[迁移整个应用](/docs/whole-apps/overview)）。对单个单元来说，`enable` 会把原实现的函数原地重新绑定到 Rust（TS/JS、Python、PowerShell）；对其他语言，由影子模块或生成的包装层取代原实现的位置。

## 每次切换都是一条可撤销的规则

不能在几秒内撤回的流量切换，本身就是风险。使用 Rust Anything：

- `RUST_ANYTHING_UNIT_<NAME>=original` 把一个单元切回原实现，在前门和除 C 以外的每个影子模块中都有效，无需重新构建；
- `RUST_ANYTHING_MODE=old` 为影子模块关闭 Rust，`shadow` 则同时运行两者，并返回原实现的结果；
- `disable <crate>` 逐字节移除 `enable` 加入的代码块；
- `log <repo>` 根据 `rust/audit.jsonl` 列出每一次启用或停用、接入、收口和门禁结果。

这些开关改变的是由哪份代码应答，不会撤销数据。

## 回滚管不到的数据 {#data-a-rollback-does-not-cover}

移植版已经写出的文件、数据库行、缓存和排队中的消息，会保持移植版写下的样子。切回去之后，读取它们的是原实现，它可能因此崩溃，也可能读错。`app replay` 不检查这一点：每条 CLI 用例都从同一个快照开始，所以没有用例会读到另一个构建产物写下的内容；服务端则从头到尾用同一个构建产物回放。移植版可以通过每一条用例，却仍然写出原实现读不了的文件，在归一化规则掩盖了差异的地方最容易发生：`--normalize timestamps` 会接受以另一种格式写出的时间。

对于用 `--fresh` 录制的 CLI，`app handoff` 会用录制用例把两个方向都试一遍：

```sh
rust-anything app handoff . --build rust/app/target/release/app
```

它会报告构建产物读取原实现所写内容的情况（对应你的上线），以及原实现读取构建产物所写内容的情况（对应你的回滚），出现差异时以退出码 1 结束。它只是一次抽样：先写一次，再读一次，使用录制用例写入的值（[它覆盖哪些内容](https://github.com/erkamyaman/rust-anything/blob/main/docs/whole-apps.md#check-that-both-versions-read-each-others-files)）。

对于服务端、它够不到的数据，以及更长的历史，请在会写入数据的命令或路由上线之前，用一份数据副本手动把两个方向都试一遍。以一个把笔记保存在 `data/` 中的 CLI 为例：

```sh
mkdir handoff && cp -R data handoff/ && cd handoff
../rust/app/target/release/app add "from the port"     # 移植版写入
python3 ../journal.py last                             # 原实现读取：对应你的回滚
python3 ../journal.py add "from the original"          # 原实现写入
../rust/app/target/release/app last                    # 移植版读取：对应你的上线
```

每条会写入的命令都要这样做，后面分别接上每条读取同一份数据的命令，并与原实现读取自己所写内容的结果比较。有几对没问题，并不说明所有组合都没问题。

- 只要还有可能回滚，就让移植版继续写原实现的格式。等原实现移除之后再改格式。
- 在移植版第一次线上写入之前做好备份，并记下时间。切回去并不会修复写错的行，而这个时间能告诉你该检查哪些行。
- 移植版发出的邮件、webhook 或扣款，同样无法收回。

## 把每个会话固定在一侧

Shopify 对每位买家的会话做哈希来选择渲染器，所以买家在整个访问期间都留在同一侧。如果用户在一个页面上看到旧系统，在下一个页面上看到新系统，就可能碰到任何单个请求都体现不出来的差异（购物车、分页的结果、分两步填写的表单）。分流时，请在路由器上对一个稳定的键（会话、用户或租户 ID）做哈希，绝不要按请求选择。

## 切换之前先演练应急开关

在切换任何真实流量之前，Shopify 先让一个 Ruby 进程顶替 Rust，测试了它的应急开关。在第一个单元上线之前：

- 把退路走一遍：先 `enable`，再 `disable`，确认 `git diff` 什么都不显示；
- 把一个已接入的单元切回去并回放：`app replay . --build "env RUST_ANYTHING_UNIT_<NAME>=original rust/app/target/release/app"` 必须仍然通过；
- 写下由谁来切换、在哪里切换，以及需要多长时间。

## 主动演练一次故障切换

在第十一周，Shopify 主动把流量从 Rust 切到 Ruby，再切回来，并与站点可靠性工程师（SRE）一起，针对恢复步骤做了一次 Game Day 演练。只在风平浪静时测试过的退路，真出乱子时会让你措手不及。请安排一次：在真实负载下把一个线上单元切回原实现，观察错误和延迟，然后再切过去。

## 切换只读流量之前先做镜像

Shopify 的代理在 Ruby 应答买家的同时，把只读请求复制给 Rust，总数超过 5000 万个，其中的差异都变成了 spec。副本只能发往能够正确处理它的地方，否则就不发：有一次，副本被发到了一个读不到店铺数据的区域，结果全部失败，而原因与移植版毫无关系。

- `shadow` 在应用内部为单元做这件事：调用方得到原实现的结果，Rust 的结果则拿来比较。对于 TS/JS 和 Python，`--sample` 只比较一部分调用，`--until` 在指定日期之后停止比较，`--side-effects` 让移植版远离会写入、发送或扣款的导出项。`RUST_ANYTHING_SHADOW_JOURNAL=<file>` 会记录每次不一致的函数调用，`fuzz --journal <file> --keep` 会把其中原实现两次结果相同、移植版却不对的调用保留为录制用例。类方法或构造函数中的不一致会打印出来，但不写入日志。只在单元停用（`disable`）时加载 TS/JS 或 Python 的影子模块：`enable` 之后，原实现的文件自己就在运行 Rust，所以这些调用会计为 `alreadyRust`（Python 中为 `already_rust`）并给出警告，而不算作已比较。6.3 或更早版本生成的影子模块察觉不到这一点：请重新生成。
- `app shadow` 为服务端做这件事：代理用原实现应答每个客户端，随后把同一个请求发给构建产物，比较两者的应答，并把每处不一致记录到 `rust/app-cases/shadow/mismatches.jsonl`。构建产物对外的 HTTP 和邮件会进入本地接收端，它的文件会写到一份全新的副本中。构建产物通过网络访问的数据库不会被隔离：请让它指向一个副本，否则比较结果只是噪声。
- `--keep` 会把每个不一致的请求保存为 `app record` 的输入，这样，在线上见过的差异从此都会带着完整的 diff 回放。

## 一套系统，而不是两种模式

Shopify 选择全面转向 Rust，这样只需要管理一套系统，而不是并存的两种模式。让两者永远共存的开关，会使每次修复、每个测试和每次事故都翻倍。应急开关是为上线过程准备的，不该永久保留：当不再有任何回退、且每个单元都通过 `gate` 时，`app lift` 会移除回退路径；用 `--end-state replace` 桥接的单元，会在切换完成后删除它的原实现。

## 缺陷上线的途径，以及什么能拦住它

Shopify 的文章列出了缺陷上线的八种途径，以及拦住每一种的手段。这里对用 Rust Anything 完成的移植做同样的梳理。每一行都写明拦住它的检查；最后几行是 Rust Anything 拦不住的。

| 缺陷如何上线 | 什么能拦住它 |
| --- | --- |
| 移植版在录制过的输入上结果不同 | `diff`，以及 `gate` 的 `behavior` 检查；整个应用用 `app replay` |
| 移植版在没人录制过的输入上结果不同 | `gate` 的 `held-out` 检查、`fuzz --keep`、`record --from-tests`，以及用 `record --inputs` 提供的真实输入 |
| 移植版的阈值不对（把 `>=` 写成了 `>`） | `record` 和 `gate` 的 `held-out` 检查，它们会尝试源码和移植版中每个常量附近的值（TypeScript/JavaScript 和 Python） |
| 原实现读取时钟或随机数 | `held-out` 和 `fuzz` 会报告它两次运行结果不同的输入；请用 `--pin-clock` 录制 |
| 录制的结果并不是原实现给出的结果 | `held-out` 每次运行都会用每个录制过的输入重新询问原实现（原实现太慢时只问其中 50 个，并会说明） |
| 已通过的移植版有了更快的版本，却改变了某个结果 | `equiv` 把它与你保留的移植版或某个 commit 比较；`gate` 仍然把它与原实现比较 |
| 智能体自行接受了自己的差异 | MCP 服务器拒绝 `force`、`accept_*`、`allow_large_tolerance` 和 `dumped`。对无人看管的智能体，请不要开启 `--allow-loosening`；当智能体报告 `owner_decision_required` 时，请看清这个标志涉及什么，同意的话由你自己运行 |
| 只有生产流量才会暴露的差异 | 带日志的 `shadow` 和 `fuzz --journal --keep`、`app shadow --keep`，以及由 `obligations fallbacks` 读取的前门回退日志 |
| 错误类型不对，或者移植版从未走到某条错误路径 | `diff` 比较错误的类型（`record --messages` 会加上消息）；`gate` 的 `error cases` 和 `panics` 检查。没有任何录制调用到达的错误路径会给出带文件和行号的警告，并在结论中点名 |
| 被遗忘的副作用：webhook、邮件、数据库行 | `app record --effects` 和 `--db-dump`，由 `app replay` 比较。对单个单元，`gate` 会指出 TypeScript、JavaScript 和 Python 中直接的文件、网络和进程调用（`side effects`，一条警告），但一个都不比较 |
| 移植版照着录制结果作答，而不是自己计算 | `gate` 的 `literals`、`runtime` 和 `spawns` 检查；对 TypeScript/JavaScript 的 napi 移植版和 Python 的 PyO3 移植版，还有 `held-out`，它的答案在移植版运行期间只留在内存中。在每种语言中，`canary` 都会回放改动过的答案，适用于返回纯文本、数字或布尔值的函数。其他语言的移植版如果打开磁盘上的 `cases.jsonl`，只会得到一条 `runtime` 警告 |
| 检查被削弱了：用例被修改、测试被删除、差异被接受、失败被列入名单 | `gate` 的 `recording`、`tests`、`tests baseline`、`known diffs`、`accepted diffs` 和 `known failures` 检查；没有测试基线时（全新克隆或 CI），`known-failures.txt` 中的每一项都视为新增，需要用 `--accept-known-failures <N>` 明确接受；没有任何代码读取的用例字段会被拒绝，所以拼错的检查绝不会被跳过。在 CI 中，`gate --base <ref>` 会与某个 commit 比较，所以删除测试、录制变少，在那里同样会失败 |
| 检查本身不再能抓住它该抓的问题 | `selftest` 会放入错误的移植版，并要求每一个都被拒绝 |
| 原实现在录制之后发生了变化 | 它的源码：`gate` 的 `recording` 检查和 `map --check`。它的结果，包括在包或运行时更新之后：`drift` 和 `gate` 的 `held-out` 检查，针对录制过的输入。整个应用用 `app drift` |
| 用户做过的纠正，到下一个单元就丢了 | `rules`：之后的每个提示词都会带上 `rust/RULES.md` |
| 原实现提供的某样东西没有任何用例用到（导出项、标志、路由、环境变量） | 导出项由 `gate` 的 `coverage` 检查负责；还有 `obligations --check`，`app lift` 也会运行它 |
| 按调用方的调用方式，移植版更慢 | 包含桥接开销的 `bench`，以及 `gate` 的 `budgets` 检查，对照 `gate-settings.json` 中的预算 |
| 无法撤销的切换 | `RUST_ANYTHING_UNIT_<NAME>=original`、`disable`、`log`：只管代码，不管数据 |
| 回滚之后，原实现读不了移植版写下的内容 | `app handoff`，适用于 CLI 以及它的录制用例写入的值。其他情况不检查：在会写入数据的命令上线之前，请手动把两个方向都试一遍（[回滚管不到的数据](#data-a-rollback-does-not-cover)） |
| 原实现取自标准库的例程，移植版却手写了一份（Ruby 认为 `..png` 没有扩展名） | `gate` 的 `stdlib copies` 检查会指出这份手写代码，以及它通常在哪些输入上不同（一条提示；设置 `"block_stdlib_copies": true` 后则为失败）；用 `--inputs` 加入一条使用该输入的用例，就能证实 |
| 负载、并发、内存和故障时的行为 | 不比较。请用负载测试、故障注入和故障切换演练（[输出之外的行为](/docs/guides/porting#behavior-beyond-output)） |
