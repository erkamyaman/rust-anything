---
title: 项目状态
description: rust-anything 目前哪些功能可用，以及每一部分最近一次是如何检验的。
source: docs/STATUS.md
---

# 项目状态

哪些功能可用，以及每一部分最近一次是如何检验的。

- **Verified（已验证）**：在由他人编写的真实代码上端到端运行过（bridge、record、port、diff、gate），并且只针对该行写明的语言和工具。TypeScript/JavaScript、Python、Go、Ruby、Java、C、PHP 和 C# 的单元移植属于这一类。
- **Tested（已测试）**：由本仓库中专门编写的测试夹具覆盖，尚未在真实项目上运行过。Kotlin（包括 Android 上的 Kotlin）、PowerShell 和 Swift 的单元移植属于这一类。
- **整个应用**（`app record`、`front-door`、`lift`）：在 Node 服务端和 CLI 上已验证，在其他语言上由测试夹具测试。

只看一种语言：`rust-anything explain status <lang>`（`ts`、`python`、`go`、`ruby`、`java`、`kotlin`、`c`、`php`、`csharp`、`powershell`、`swift`）会打印下面的摘要（Summary）、前两张表中该语言的各行，以及适用于它的每条命令的状态。

各语言状态的中文表格见[支持语言](/docs/languages/overview)。以下内容和表格为英文，来自仓库中的 [docs/STATUS.md](https://github.com/erkamyaman/rust-anything/blob/main/docs/STATUS.md)。

<!-- include: docs/STATUS.md -->
