---
title: Rust Anything 与 Hurl
description: Hurl 按你写的规则测试 HTTP API。Rust Anything 录制现有的服务端，再在它的 Rust 移植版上回放同样的请求。两者如何选择。
---

# Rust Anything 与 Hurl

**如果你能写清楚正确的响应是什么样子，就用 Hurl。如果正确的响应就是当前服务端返回的内容，就用 Rust Anything。** 许多正在重写服务的团队两个都想要。

[Hurl](https://hurl.dev) 是一个命令行工具，用来运行以纯文本编写的 HTTP 请求。它可以把请求串联起来，从一个响应中捕获值并用于下一个请求，还能用 JSONPath、XPath 等查询检查状态码、响应头和响应体。它用 Rust 编写，基于 libcurl 运行，可以生成 JUnit、TAP、JSON 和 HTML 报告。

## 各自能做什么

| | Hurl | Rust Anything |
| --- | --- | --- |
| 期望结果从哪里来 | 你编写的规则 | 原服务端 |
| 登录流程和串联请求 | 支持，而且易读 | 支持，以录制流程的形式 |
| 检查内容 | 你断言什么，就检查什么 | 状态码、响应头和整个响应体 |
| 会变化的值，例如时间和 ID | 由你选择不去断言它们 | 每条用例运行两次，并标记出不同之处 |
| 副作用：邮件、对外 HTTP 请求、数据库 | 通过 API 能看到的部分 | 可选，借助本地接收端和数据库转储 |
| 把路由逐个迁移到 Rust | 不支持 | 支持，通过[前门](/docs/whole-apps/servers) |
| 用于已部署的 URL | 支持 | 面向可随时丢弃的本地副本 |
| 完全不涉及重写时是否有用 | 有用 | 用处不大 |

## 什么时候只用 Hurl 更合适

- 你测试的是 API 契约，而不是重写。
- 你想对预发布环境或生产环境做冒烟测试。
- 你想要能让人逐行阅读和评审的测试。
- 新服务端本来就应该给出不同的响应。

## 什么时候该加上 Rust Anything

手写的测试检查的是作者想到的内容。在 [json-server 的迁移](/docs/real-world/json-server)中，514 条录制的 HTTP 用例在一个 Rust 二进制上回放，其中包括 29 个格式错误的 JSON 请求体、CORS 预检和文件范围请求。错误响应体、响应头的细节和键的顺序，写测试时很容易漏掉，改代码时又很容易不小心改变。

```sh
rust-anything app record . --http -- node server.js    # 用例来自原服务端
rust-anything app replay .                             # 原实现必须 100% 通过
rust-anything app front-door .                         # Rust 在前，原实现在后
```

请求来自你文档中的 `curl` 示例、你提供的文件，以及由这两者生成的语义陷阱。录制会运行真实的服务端，所以请使用可随时丢弃的副本和合成数据。

## 搭配使用

用 Hurl 文件守住 API 作出的承诺：登录可用、条目不存在时返回 404、价格是数字。旧服务端那些没人承诺过、却可能有人依赖的行为，都交给录制用例。在原服务端和 Rust 服务端上运行同一批 Hurl 文件。如果某个文件在两边都失败，要么是测试写错了，要么是早就存在的 bug。

## 常见问题 {#questions}

### Rust Anything 能读取我的 Hurl 文件吗？

不能。使用合成数据时，你可以把 `rust-anything app capture --save-cases` 作为本地代理运行，再让 Hurl 指向它。它看到的请求和响应会保存为回放用例。

### CI 里该放哪一个？

两个都适合。Hurl 检查正在运行的服务端。`rust-anything app replay` 会启动你指定的构建产物，出现任何不一致都会报错退出。

### 它们算负载测试工具吗？

都不算。Hurl 可以对请求耗时做断言，Rust Anything 比较的是行为。要测容量，请用负载测试工具。

## Pro 能帮你做什么

录制、前门和回放都是免费的。[Rust Anything Pro](/pro#port-web-server) 另外提供一些技能，涵盖逐个路由迁移 HTTP 服务、部分更新、重试和数据库访问。

下一步：[移植 HTTP 服务端](/docs/whole-apps/servers) · [渐进式 Rust 重写](/docs/migrate/incremental-rewrite) · [所有工具对比](/docs/compare/overview)
