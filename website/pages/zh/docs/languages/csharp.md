---
title: 把 C# 移植到 Rust
description: 把 C# 的公共静态方法桥接到 Rust，或者录制并回放 CLI 或 ASP.NET 服务端。
---

# C#

| | |
| --- | --- |
| 单元 | 包含 `public static` 方法的文件夹 |
| 桥接层 | 基于 P/Invoke 的 JSON 分发器 |
| 目前可用 | 单元桥接层和整个应用。CLI 和 ASP.NET 服务端（`dotnet <app>.dll`）请使用 `app record`、`app replay` 和前门。 |
| 状态 | 已在 Google.Protobuf 3.29.0 的 `CodedOutputStream.ComputeSize.cs` 上验证：2,941/2,941，其中 2 条孤立代理项用例列在 `known-diffs.jsonl` 中，门禁通过；不支持 `shadow`、`profile` 和 `--batch` |

## analyze 读取哪些内容

`analyze` 会读取 `.csproj` 项目及其 NuGet 包（映射为 crate），把 `using` 指令解析到对应文件夹，并标出 C# 行为不同的地方：`decimal`、`dynamic`、LINQ 的延迟查询、`Task`、`lock`、反射。

## 迁移整个 C# 应用

录制一个已构建的应用：

```sh
rust-anything app record . -- dotnet out/app.dll
rust-anything app record . --http -- dotnet out/app.dll --urls http://127.0.0.1:{port}
rust-anything app replay .
rust-anything app front-door .
```

## 哪些内容能跨越桥接层

公共静态方法会通过 P/Invoke 桥接；无法跨越桥接层的会保留在 C# 中，并注明原因。

CI 只在 macOS 上安装 .NET，所以 C# 测试在 CI 的 macOS 上运行，在 Linux 和 Windows 上则会跳过。[Kotlin](/docs/languages/kotlin)、[PowerShell](/docs/languages/powershell) 和 [Swift](/docs/languages/swift) 有各自的页面；如果缺少你需要的语言，请提一个 issue（或为已有的 issue 点赞）。
