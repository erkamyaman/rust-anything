---
title: 检查 HTTP 服务端重写后的行为是否一致
description: 验证旧 HTTP 服务端与它的 Rust 重写版输出是否一致。录制状态码、响应头和响应体，在新的构建产物上回放，并比较实时请求。
---

# 检查 HTTP 服务端重写后的行为是否一致

**把同样的请求发给旧服务端和新服务端，比较状态码、响应头和响应体。** 客户端依赖的不只是响应体，还有状态码、内容类型，以及它们读取的响应头。

## 录制与回放

```sh
rust-anything app record . --http -- node server.js
rust-anything app replay .                                     # 原实现必须 100% 通过
rust-anything app replay . --build ./target/release/server     # 重写版的应答是否相同？
```

第二条命令让原实现跑一遍它自己的录制结果。它必须 100% 通过，第三条命令才有意义。新的构建产物可以是任何程序：Rust 移植版、用另一种语言重写的版本，或者手写的版本。

## 比较哪些内容

| 内容 | 是否比较 | 说明 |
| --- | --- | --- |
| 状态码 | 是 | |
| 响应头 | 是 | 原实现发送的每个响应头，但 `Date`、`Server`、`Connection`、负责报文分帧的头、`Server-Timing` 和 `X-Powered-By` 除外。`ETag` 和 `Last-Modified` 只需要存在 |
| `Content-Type` | 按媒体类型比较 | 字母大小写、空格和参数顺序不计 |
| 响应体 | 是 | 原实现两次运行不同的地方用 `[..]` 代替 |
| 服务端写入的文件 | 仅在使用 `--db-dump` 时 | 不使用它时，把所有内容都留在内存中的构建产物也能通过 |

## 请求从哪里来

- 文档中的 `curl` 命令。
- 由你自己的请求组成的 `--inputs` 文件。
- 语义陷阱：把路径段和查询参数的值换成边界情况，文本和 JSON 请求体，以及一个未知路由。
- 在你所控制的本地服务端前面运行 `app capture --save-cases`，使用合成数据。

每次运行都会全新启动服务端，并按顺序发送请求，所以写入之后的读取本身就是一条用例。把状态保存在文件中的服务端，可以用 `--fresh db.json` 得到一份全新的副本。

## 实时请求

```sh
rust-anything app shadow . --build ./server-rs --path-prefix /catalog --sample-every 20 --requests 1000
```

`app shadow` 把每个请求发给原实现，并把它的应答返回给客户端。它还会把选中的请求转发给构建产物，并比较两者的应答。使用采样标志时，构建产物只会收到 GET、HEAD 和 OPTIONS 请求。`--keep` 会保存每个实时发现的不一致所对应的请求，再用 `app record --inputs` 把它变成用例。请求是逐个处理的，所以请在测试服务端上使用它，不要用于全部生产流量。所有标志见[服务端](/docs/whole-apps/servers)。

## 其他可用的工具

[Hurl](/docs/compare/hurl) 检查你编写的规则。Schemathesis 对照 OpenAPI schema 检查服务端。[GoReplay](/docs/compare/goreplay) 把生产流量发送到测试服务端。它们都不从旧服务端获取预期应答。见[工具对比](/docs/compare/overview)。

## 常见问题 {#questions}

### 怎样检查用 Rust 重写的 API 返回的响应是否相同？

用 `app record --http` 录制原实现，然后在 Rust 服务端上运行 `app replay --build`。它会比较每个录制请求的状态码、响应头和响应体，并列出每一处差异。

### 原来的服务端必须用某种语言编写吗？

不需要。它被当作黑盒，由它自己的命令启动，不需要任何改动。

### “通过”没有告诉你什么？

它只涵盖录制过的请求。没人发送过的请求、并发，以及未使用 `--db-dump` 时写入的文件，都不会检查。完整清单见[它捕获不到什么](/docs/concepts/limits)。

下一步：[CLI 一致性检查](/docs/migrate/cli-parity) · [渐进式重写](/docs/migrate/incremental-rewrite) · [服务端](/docs/whole-apps/servers)
