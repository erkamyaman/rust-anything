---
title: 移植到 Rust 的真实应用与程序库
description: rust-anything 遇到真实代码时发生了什么，慢的结果与快的结果并列，以及工具因此做了哪些改变。
---

# 真实项目迁移

rust-anything 遇到真实代码时发生了什么，以及工具因此做了哪些改变。下面的每个数字都来自一个会先校验结果完全一致的基准测试，慢的情况也与快的情况并列列出。

## 各项目的结果

| 移植 | 是什么 | 结果 |
| --- | --- | --- |
| [Prettier](/docs/real-world/prettier) | 代码格式化工具，从命令行运行 | 17,224/17,224 次录制运行一致，其中 92.1% 由 Rust 独立完成；在 59 个真实文件上快约 18 倍 |
| [json-server](/docs/real-world/json-server) | 一个完整的 Node 服务端，用 `app record`、`front-door`、`wire` 和 `lift` 端到端移植 | 一个通过全部 514/514 条录制 HTTP 用例的纯 Rust 二进制；六个单元通过 `gate` |
| [Fuse.js](/docs/real-world/fuse-js) | 模糊搜索，移植的是搜索耗时所在的路径 | 3,414/3,414 条用例一致；在 50,000 个字符串上快 32 倍（单核为 5.3x） |
| [validator.js](/docs/real-world/validator-js) | 约一百个字符串校验，以 Rust crate 的形式提供 | 128,175/128,200 次录制调用一致；21 个常用校验中 17 个更快，4 个更慢 |
| [humanize](/docs/real-world/humanize) | 把 Python 中的数字、大小和时间变成文字，支持 36 种语言，以 Rust crate 的形式提供 | 43,911/43,911 次录制调用一致，错误信息也一致；10 个常用函数中 8 个更快 |
| [vercel/ms](/docs/real-world/vercel-ms) | 一个很小的时长解析器，端到端移植 | 975/975 条用例一致；逐次调用更慢，耗时是原来的 1.8 倍，`parse` 批处理 18x，`format` 批处理更慢，耗时约为原来的 1.2 倍 |
| [x18n](/docs/real-world/x18n) | 案例研究仓库 | `packages/core` 上每个门禁都通过，经过桥接层后比 TS 慢；它的搜索以批处理方式快 18-22 倍 |
| [六种语言](/docs/real-world/six-languages) | Go 的 `path`、Ruby 的 `shellwords`、Python 的 `colorsys`，以及放在小型门面后的 JDK 和 glibc 行为 | 每个移植版都通过门禁，共 13,010 条录制用例 |
| [测试夹具与静态运行](/docs/real-world/fixtures) | 为给工具施压而编写的测试夹具，以及只做了分析而没有运行的库 | |

## 分享你自己的移植

移植过真实项目？欢迎写一篇总结：见[参与贡献](/docs/project/contributing#share-a-real-port)。
