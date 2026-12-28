---
title: "用 Rust 重写：什么时候值得，具体怎么做"
description: 该不该用 Rust 重写你的应用？真实的重写项目收获了什么，什么时候不该动代码，以及如何一次迁移一块并逐块校验。
---

# 用 Rust 重写：什么时候值得，具体怎么做

**如果程序中有一部分在做大量计算，或者内存和启动时间会让你多花钱，用 Rust 重写就值得。如果程序大部分时间都在等数据库或网络，重写很少有帮助。** 先测量，一次迁移一块，每一块都与旧代码对照校验。

## 真实的重写项目收获了什么

| 项目 | 迁移的部分 | 他们公布的结果 |
| --- | --- | --- |
| [Cloudflare Pingora](https://blog.cloudflare.com/how-we-built-pingora-the-proxy-that-connects-cloudflare-to-the-internet/) | 一个代理服务，取代原来基于 NGINX 和 Lua 的服务 | 流量相同的情况下，CPU 用量减少约 70%，内存用量减少 67% |
| [Figma](https://www.figma.com/blog/rust-in-production-at-figma/) | 只有 TypeScript 服务端中慢的那部分 | 把文档转换成字节的过程快了 10 倍以上。他们放弃了重写整个服务端的计划 |
| [fish shell](https://fishshell.com/blog/rustport/) | 57,000 行 C++ | 通常略快一些。原计划半年，实际用了将近两年 |

这些项目都没有使用 Rust Anything。把它们放在一起看：大幅提升来自迁移繁忙的那部分代码，而完整重写所花的时间远超计划。

我们也测量了自己的移植版。[Prettier 命令行](/docs/real-world/prettier)的 Rust 移植版在 59 个真实文件上快了约 18 倍。很小的 [`ms` 库](/docs/real-world/vercel-ms)移植之后，每次调用反而**更慢**，耗时是原来的 1.8 倍，因为在 Node 和 Rust 之间跨一次边界的开销比实际工作还大。

## 该不该重写？

| 你的情况 | 要重写吗？ |
| --- | --- |
| 一个函数或模块占了大部分运行时间 | 要，但只重写这一部分 |
| 命令行工具因为 Node 或 Python 而启动缓慢 | 往往要，整个程序一起重写 |
| 服务端占用的内存太多 | 也许。请测量整个服务 |
| 时间花在数据库查询或其他服务上 | 不要。优化查询，或者加缓存 |
| 很多极小的函数，每个都要调用数百万次 | 只有把外层的循环也一起迁移时才值得 |
| 代码很乱，没有人看得懂 | 还不到时候。先录制它的行为 |
| 觉得 Rust 很有意思 | 先拿小东西练练手 |

动手写 Rust 之前，先为你自己的项目找到答案：

```sh
npm install -g rust-anything
rust-anything worth-it . -- python3 bench.py
```

把 `python3 bench.py` 换成你的程序在真实使用中跑得慢的那条命令。答案可能是“keep the original”（保留原实现）。这一步是免费的，也没有任何内容会离开你的机器。[如何解读结果](/docs/concepts/worth-it)

## 如何用 Rust 重写一个应用

### 1. 选一块代码

选一块运行慢、输入和输出都很清楚的代码。让性能分析器来选，不要挑最老的文件。

### 2. 录制旧代码的行为

```sh
rust-anything bridge . src/search.ts
rust-anything record rust/search-rs
```

`bridge` 会创建一个 Rust crate，其中包含与原实现相同的函数。`record` 会运行原实现并保存它的结果，包括错误。这些结果就是你的测试，所以那些没人写下来的特殊情况也算在内。

### 3. 编写 Rust 代码

可以自己写，也可以交给编程智能体。要移植的是行为，而不是一行行代码。途中不要顺手修旧 bug：先换语言，之后再改行为，这样你始终知道问题是哪次改动引入的。

### 4. 对比

```sh
rust-anything build rust/search-rs
rust-anything diff rust/search-rs
rust-anything gate rust/search-rs
rust-anything bench rust/search-rs
```

`diff` 会用每个录制的输入运行 Rust 版本，并显示哪里不同。`gate` 会拦住不一致的移植版。`bench` 会告诉你它是否真的更快。如果不是，就保留原实现。

### 5. 切换过去，再做下一块

在新代码跑过真实流量之前，先留着旧代码。如果迁移的是整个程序，就在旧程序前面放一个 Rust 入口点，每次迁移一条命令或一个路由。具体做法见[渐进式重写指南](/docs/migrate/incremental-rewrite)。

## 容易出问题的地方

- **一次全部重写。** 直到最后都拿不出成果，而旧程序一直在变。
- **没有录制旧代码的行为。** 单元测试通过了，剩下的问题由用户来发现。
- **细小的差异。** 数字格式、排序、日期、文本长度和错误消息，在不同语言之间会有差别。
- **单独跑很快，放在一起就慢。** 通过桥接层调用的 Rust 函数，每次调用都要付出代价。
- **轻信智能体的话。** 编程智能体能写出不错的 Rust，却还是会过早地说“完成了”。要与原实现对比，而不是与智能体自己写的测试对比。

## 常见问题 {#questions}

### “用 Rust 重写”（rewrite it in Rust）是什么意思？

它既是一个认真的方案，也是一个玩笑。Rust 爱好者提得太多，它就成了一个梗。对于大量计算、必须快速启动的工具，以及存在内存 bug 的 C 或 C++ 代码，这个方案是合理的。

### 用 Rust 重写需要多长时间？

取决于代码的规模，也取决于你能多可靠地校验结果。fish 的 57,000 行代码用了将近两年，而原计划是半年。先移植一块，再用它的实际成本来规划下一块。[我们记录的移植花了多少成本](/docs/migrate/cost-and-speedup)

### AI 能用 Rust 重写我的代码吗？

能，但要校验结果。在我们有记录的运行中，32 个智能体移植版里有 21 个与原实现一致，而且更快。5 个一致但更慢，还有 6 个始终没有做到一致。

### 必须把所有代码都重写吗？

不必。Figma 让服务端继续跑在 Node 上，只迁移了慢的那部分。你可以在任何一步之后停下来，保留已经完成的部分。

### 哪些应用已经用 Rust 重写了？

除了上面那些，我们还移植了 [Prettier](/docs/real-world/prettier)、[json-server](/docs/real-world/json-server) 以及 [Fuse.js](/docs/real-world/fuse-js) 的搜索，用来测试我们自己的工具。[完整列表](/docs/real-world/overview)把慢的结果与快的结果并列展示。

下一步：[从 Python 迁移](/docs/migrate/python-to-rust) · [从 TypeScript 迁移](/docs/migrate/typescript-to-rust) · [从 Go 迁移](/docs/migrate/go-to-rust) · [快速开始](/docs/introduction/quick-start)
