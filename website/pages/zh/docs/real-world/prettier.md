---
title: 用 Rust 重写的 Prettier
description: "移植到 Rust 的 Prettier，输出与原实现字节级一致，在命令行中快约 18 倍。它是如何检验的，以及目前该用什么。"
---

# 用 Rust 重写的 Prettier

**我们把 Prettier 3.6.2 移植到 Rust，并在 17,224 次录制运行上与原实现对比。每一次输出都字节级一致。其中 92.1% 的运行由 Rust 独立完成，另外 7.9% 回退到 Prettier。** 在命令行中，它快约 18 倍。

这是在一个大型真实程序上对 Rust Anything 的检验。它没有发布到 npm，也不是 Prettier 的官方项目。如果你的团队现在就需要一个快速的格式化工具，请看[目前该用什么](#what-to-use-today)。

## 它有多快？

| 测试 | Prettier | Rust 移植版 | 加速比 |
| --- | ---: | ---: | ---: |
| 三个真实仓库中的 59 个文件，每个文件一个进程 | 3.63 s | 0.20 s | 18x |
| 2,360 个 JavaScript 和 TypeScript 文件，每个文件一个进程 | 128.6 s | 6.9 s | 18.8x |
| 2,004 个 CSS、SCSS 和 Less 文件，每个文件一个进程 | 107.5 s | 12.7 s | 8.5x |
| 6,305 个 Markdown 文件，每个文件一个进程 | 352.2 s | 22.5 s | 15.6x |
| 同样的 2,360 个 JavaScript 和 TypeScript 文件，已经预热 | 600 ms | 143 ms | 4.2x |

**命令行上的提升大部分来自 Node 的启动时间**，每个文件约 55 ms，而 Rust 是 3 ms。如果在一次 Prettier 运行中格式化很多文件，Node 只启动一次，所以实际的提升会更接近最后一行。

在 Apple M4 上使用 Node 24.15.0 测得。共运行两次，表中是第一次的结果，第二次与之接近。

## 移植版更慢的地方

负责输出排版的部分，由 JavaScript 单独调用时更慢：每次调用 134 µs，而原来是 65 µs。每次调用都要把整个文档转换成 JSON，再转换回来。最终的移植版把整个文件都放在 Rust 中处理，避开了这个问题。

## 哪些部分在 Rust 中运行

| 语言 | 在 Rust 中运行的部分 |
| --- | --- |
| JavaScript、TypeScript、JSX | 大多数文件。新的语法提案，以及内嵌的 CSS、GraphQL、HTML 或 Markdown 交给 Prettier |
| JSON | Prettier 会格式化的 1,019 条用例中的 995 条 |
| GraphQL | 全部 787 条 |
| YAML | 3,310 条中的 3,309 条 |
| Markdown | 6,350 条中的 6,305 条 |
| CSS、SCSS、Less | 全部 2,004 条 |
| HTML、Vue、Angular | 无，交给 Prettier |

它会读取 JSON 格式的 `.prettierrc`、`package.json`、`.editorconfig` 和忽略文件。用 YAML、TOML、JSON5 或 JavaScript 编写的配置则交给 Prettier。

## 它是如何检验的

1. **录制。** `rust-anything app record` 用真正的 Prettier 处理它自己的测试文件、真实仓库中的文件和损坏的输入，并保存输出、错误和退出码。
2. **转发。** 一个 Rust 程序接管了命令，并把每个文件都交给 Prettier。这时还没有迁移任何东西。
3. **移植。** 一次把一种语言迁移到 Rust。移植版遇到不认识的内容时，会把整个文件交给 Prettier，而不是去猜。
4. **回放。** 每一步之后，都重新比对每一次录制的运行。
5. **攻击。** 约 600 万次随机运行在录制范围之外寻找差异，找到了约 75 处。每一处现在都已修复，或者交给 Prettier 处理。

17,224 次运行全部一致是有力的证据，但不是证明。没人录制过的文件，格式化结果仍然可能不同。

你也可以对自己的工具采用同样的步骤：[迁移整个应用](/docs/whole-apps/overview)。

## 目前该用什么 {#what-to-use-today}

下面这些格式化工具用 Rust 编写，并且为日常使用持续维护：

| 工具 | 简介 |
| --- | --- |
| [Biome](https://biomejs.dev/) | 格式化工具和 linter 合二为一。官方称与 Prettier 的兼容性为 97% |
| [Oxfmt](https://oxc.rs/docs/guide/usage/formatter.html) | 来自 Oxc 项目的格式化工具，沿用 Prettier 的命令行用法 |
| [dprint](https://dprint.dev/) | 一个工具，每种语言一个插件 |

请先在仓库的副本上试用，并仔细查看 diff。如果你依赖 Prettier 插件，请继续使用 Prettier。

## 常见问题 {#questions}

### 有官方的 Rust 版 Prettier 吗？

这个移植版不是。它是 Rust Anything 制作的示例，而 Prettier 本身是用 JavaScript 编写的。

### Prettier 能格式化 Rust 代码吗？

它自己不能。Rust 代码请用标准的格式化工具 [rustfmt](https://github.com/rust-lang/rustfmt)：运行 `cargo fmt`。

### 我能试用这个移植版吗？

可以，需要从源码构建。[代码和构建步骤](https://github.com/erkamyaman/rust-anything/tree/main/demo/real-world/prettier-rs)在 GitHub 上，旁边还有重新生成录制结果的脚本。

### 为什么要移植它？

为了找出我们自己的工具会在哪里出问题。这次移植促成了几处修复：Rust Anything 如何读取深层嵌套的数据、如何为录制用例命名，以及如何回退到原实现。[完整总结](https://github.com/erkamyaman/rust-anything/blob/main/docs/real-world.md#prettier)中有全部数字。

下一步：[用 Rust 重写指南](/docs/migrate/rewrite-in-rust) · [Rust 版 json-server](/docs/real-world/json-server) · [所有真实项目迁移](/docs/real-world/overview)
