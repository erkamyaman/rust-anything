---
title: Rust Anything 与 GoReplay
description: GoReplay 把实时 HTTP 流量复制到另一台服务器。Rust Anything 逐个响应地比较 Rust 移植版和原实现。重写时，两者各自适合用在哪里。
---

# Rust Anything 与 GoReplay

**要把真实的生产流量发送到测试服务器，用 GoReplay。要弄清新服务端给出的响应是否相同，用 Rust Anything。** GoReplay 关注的是贴近真实的流量，Rust Anything 关注的是行为一致。

[GoReplay](https://github.com/probelabs/goreplay)（命令是 `gor`）像 `tcpdump` 一样监听网络接口，把看到的 HTTP 请求回放到另一个地址，或者保存到文件。它不是代理，所以用户的请求不会经过它。它可以对流量进行过滤、改写、限速和加速。

## 各自能做什么

| | GoReplay | Rust Anything |
| --- | --- | --- |
| 所在位置 | 在服务端旁边，读取网络数据 | 在本地副本前面，或者在代码旁边 |
| 用于实时生产流量 | 支持，这正是它的用途 | [`app shadow`](/docs/whole-apps/servers) 是针对选定请求的串行代理，不适用于全部流量 |
| 负载测试 | 支持 | 不支持 |
| 比较原响应和新响应 | 通过你编写的中间件，并开启响应跟踪 | 内置：状态码、响应头和响应体 |
| 指出第一处差异 | 由你的中间件决定 | 支持，精确到行和列 |
| CLI、程序库和单个函数 | 不支持 | 支持 |
| root 权限 | 默认需要，用于读取网络数据 | 不需要 |
| HTTPS | 放在 TLS 代理之后 | 相同：本地 HTTP |
| 许可证 | LGPLv3，另有付费的 Pro 版本 | MIT，另有付费的 Pro 服务 |

GitHub 上最新的 GoReplay 版本是 1.3.3，发布于 2021 年 10 月。在依赖它之前，请先到它的仓库查看目前的活跃情况。

## 什么时候只用 GoReplay 更合适

- 你想在发布前了解新构建如何应对真实负载。
- 你测试的是配置或基础设施的变更，而不是重写。
- 你的流量种类太多，没法手写，而且你只需要观察错误和延迟。

## 什么时候该用 Rust Anything

- 你需要知道究竟是哪个响应不同，而不只是一个错误率。
- 程序是 CLI 或程序库，没有流量可以复制。
- 你想把用例保存在仓库中，让 CI 在每次改动时都运行它们。

## 搭配使用

1. 接入任何流量之前：录制原实现，并在移植版上回放，直到每条用例都一致。
2. 用 [`app shadow`](/docs/guides/rollout) 比较一小部分安全的读请求，并把每一处不一致保存为新用例。
3. 在测试环境中，用 GoReplay 向移植版发送贴近真实的负载。
4. 用负载均衡器分步切换真实用户，每一步都可以撤销。

回放的写操作是真正的写操作。请让两个工具都指向可随时丢弃的数据库，并在保存流量之前去除个人数据。

## 常见问题 {#questions}

### GoReplay 会比较响应吗？

它可以把原响应和回放得到的响应传给一个中间件程序，比较逻辑要由你来写。只有加上 `--input-raw-track-response`，它才会捕获原响应。

### Rust Anything 能回放 GoReplay 文件吗？

不能直接回放。使用合成数据时，可以把这个文件回放到 `rust-anything app capture --save-cases`，它会把请求和响应保存为回放用例。

### Rust Anything 会在生产环境中运行吗？

不会作为流量路由器运行。[逐步上线](/docs/guides/rollout)介绍了如何用你自己的代理切换流量。

## Pro 能帮你做什么

[Rust Anything Pro](/pro#verify-shadow-replay) 另外提供一些技能，用于只调用一次真实依赖并回放其响应、检查重试和限流，以及找出重复的作业副作用。

下一步：[逐步上线](/docs/guides/rollout) · [渐进式 Rust 重写](/docs/migrate/incremental-rewrite) · [所有工具对比](/docs/compare/overview)
