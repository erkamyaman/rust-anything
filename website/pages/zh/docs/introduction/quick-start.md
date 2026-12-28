---
title: 快速开始
description: 每次迁移一个模块，把现有代码库逐步换成 Rust。录制原实现的行为，检验一条结账规则，并在切换调用方之前审阅结果。
---

# 快速开始

[在浏览器里试三笔示例订单](/#shipping-replay)，或者[在本地运行同一个示例](#reproduce-the-checkout-example)。你会明白，为什么一个 Rust 移植版可以通过录制的每一条测试，却仍然多收顾客 $5。

**第一次使用？** [安装 CLI](#or-install-it-yourself)。本地示例还需要 Node.js 22.6 或更高版本，以及包含 Cargo、rustfmt 和 Clippy 的 Rust 工具链。做这个练习时，可以跳过智能体的配置。

## 有哪些工具可以把现有代码库一步步迁移到 Rust？

[Rust Anything](https://github.com/erkamyaman/rust-anything) 是一个免费的 CLI，每次迁移一个函数或模块。先录制原实现如何处理一条业务规则，再用同样的输入运行 Rust 版本，比较两边的结果。用不用编程智能体都可以。

1. **选一个小模块。** 运行 `rust-anything analyze .`，看看哪些函数可以迁移，哪些依赖需要留意。
2. **录制原实现。** 用 `bridge` 创建 Rust crate 和它的绑定，用 `record` 保存输入、返回值和错误。对每个业务界限，都要包含刚好低于、正好等于和刚好高于它的用例。
3. **比较重写版。** 写出 Rust 实现，运行 `build`，再用 `diff` 找出每个失败的输入上的第一处差异。
4. **寻找缺口。** 用 `coverage` 检查录制结果，并在支持的地方用 `fuzz` 试验新的输入。运行 `gate`，再从 `confidence` 中查看被跳过的用例、已接受的差异和缺少的检查。
5. **逐步切换调用方。** 在支持的地方，用影子运行比较两个实现，而调用方得到的仍然是原实现的结果。测量有多少调用回退到原实现，并[演练你的回滚方案](/docs/guides/rollout)。

## 一条通过了所有录制测试的结账规则

在一个模拟的 TypeScript 结账流程中，**订单满 $50 免运费**。第一个 Rust 版本用的是 `>`，而不是 `>=`。$49 和 $51 的订单执行到了原实现的每一行，两笔都一致，另外 20 次比较也一致。缺少的用例是一笔正好 $50 的订单：本该免运费，Rust 却收了 $5 运费。

修复之后，三笔订单和另外 21 次比较全部一致。把原来的错误改回去，测试就失败了。[通过的检查](/verify)涵盖的，是我们试过的那些输入。

[用免费 CLI 重现这个示例](#reproduce-the-checkout-example)。[Rust Anything Pro](/pro#case-study) 还可以检查你指定的门槛附近缺少哪些输入，并把证据汇总成一份可打印的迁移报告。

## 让你的智能体来安装

如果你使用 Claude Code、Codex、Cursor、Gemini CLI 或 OpenCode，把下面这段话粘贴给你的智能体。

```text
Install rust-anything: run `cargo install rust-anything`, then `rust-anything setup`.
Tell me when to restart you.
```

## 或者自己安装 {#or-install-it-yourself}

::: tabs
== cargo
```sh
cargo install rust-anything   # 从 crates.io 安装
rust-anything setup           # 注册到 Claude Code、Codex、Cursor、Gemini CLI 和 OpenCode
```
== npm
```sh
npm install -g rust-anything
rust-anything setup
```
:::

还没有 Rust 工具链？见 [macOS、Linux 和 Windows 的下载与校验和](/docs/introduction/install#release-evidence)。对于 JavaScript 项目，npm 会安装预编译的二进制文件。

如果只用 CLI，可以跳过 `setup`。否则，`setup` 会把 MCP 服务器添加到它找到的每一个智能体中，并把工作流技能安装到该智能体读取技能的位置。它具体改动了什么，见[配置你的智能体](/docs/introduction/agents)。

## 向你的智能体提需求

- *“用 rust-anything 规划 `src/parser/` 的迁移。写 Rust 之前，先录制其中一个函数的原有行为。”*
- *“回放录制结果，把结果不同的最小输入给我看。”*
- *“审查 gate 的结果，列出所有被跳过的用例、已接受的差异，以及仍由原实现处理的调用。”*

## 重现结账示例 {#reproduce-the-checkout-example}

在 POSIX shell 中按顺序执行下面的步骤。你需要 Rust Anything v6、Node.js 22.6 或更高版本，以及包含 Cargo、rustfmt 和 Clippy 的 Rust 工具链。

### 录制 TypeScript 规则

示例中的金额都是整美元。第一次录制时，我们故意漏掉门槛金额。`--count 0` 把录制限定在给出的两笔订单上。

```sh
mkdir shipping-example
cd shipping-example
cat > shop.ts <<'TS'
export function shipping(subtotal: number): number {
  return subtotal >= 50 ? 0 : 5
}
TS

rust-anything analyze .
rust-anything bridge . shop.ts --kind napi
printf '%s\n' '{"fn":"shipping","args":[49]}' '{"fn":"shipping","args":[51]}' > inputs.jsonl
rust-anything record rust/shop-rs --count 0 --inputs inputs.jsonl
```

### 测试第一个 Rust 版本

这个实现里有那个故意留下的错误。我们使用固定的种子，这样你可以重复同样的额外比较。

```sh
cat > rust/shop-rs/src/port.rs <<'RS'
pub fn shipping(subtotal: f64) -> Result<f64, String> {
    Ok(if subtotal > 50.0 { 0.0 } else { 5.0 })
}
RS
rust-anything build rust/shop-rs
rust-anything diff rust/shop-rs
rust-anything gate rust/shop-rs --held-out-seed 42
```

### 补上缺少的订单

保留前两笔订单，再加上正好等于门槛的一笔。最后一条命令应当以状态码 1 退出，并报告三次调用中有两次一致。

```sh
printf '%s\n' '{"fn":"shipping","args":[50]}' >> inputs.jsonl
rust-anything record rust/shop-rs --count 0 --inputs inputs.jsonl
rust-anything diff rust/shop-rs
```

下面是使用 Rust Anything 6.1.0 和 Node.js 24.15.0 在本地运行时的相关输出。

```text
2/3 cases match
- shipping(50): expected {"ok":0}, got {"ok":5}
```

### 修正比较并做回归检查

把有错误的版本保存到 crate 之外，再把 `>` 改成 `>=`。三个录制的输入保持不变。

```sh
cp rust/shop-rs/src/port.rs wrong.rs
sed 's/subtotal > 50/subtotal >= 50/' wrong.rs > rust/shop-rs/src/port.rs
rust-anything build rust/shop-rs
rust-anything diff rust/shop-rs
rust-anything gate rust/shop-rs --held-out-seed 42
rust-anything mutate rust/shop-rs --variant wrong.rs
rust-anything confidence rust/shop-rs
```

在同一次运行中，修复之后三条用例全部一致。变异检查在一份临时副本中换上有错误的版本，$50 的订单把它抓了出来。

**在你的下一条规则上，试试这段审查提示词。**

```text
Inspect this rule and the recorded examples without editing files.
List each threshold, the smallest supported increment and the expected
result just below, exactly at and just above the threshold. Identify
which examples are missing. Mark any unclear business rule for review.
```

对于更大的项目，请看[完整的迁移流程](/docs/concepts/the-loop)。

::: tip 缺少某些东西时
如果某一步因为运行时、智能体配置或 MCP 服务器缺失或过旧而失败，请运行 [`rust-anything doctor`](/docs/introduction/doctor)。
:::
