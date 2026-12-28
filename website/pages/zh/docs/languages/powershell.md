---
title: 把 PowerShell 移植到 Rust
description: 通过基于 P/Invoke 的 JSON 分发器，把 PowerShell 函数桥接到 Rust，并用 enable 原地启用。
---

# PowerShell

| | |
| --- | --- |
| 单元 | 由带 `param()` 块的函数组成的 `.psm1` 模块或 `.ps1` 脚本（按 `Export-ModuleMember` 导出） |
| 桥接层 | 基于 P/Invoke 的 JSON 分发器，加载时用 Reflection.Emit 声明，位于一个 `.ps1` 中，它会用原来的 `param()` 块重新声明每个函数 |
| 目前可用 | 单元桥接层，用 `enable` 原地启用。由命令运行的整个应用，请使用 `app record` 和 `app replay`。 |
| 状态 | 已在一个 `.psm1` 模块测试夹具上测试：`analyze`、桥接、录制、构建、diff、gate、`enable` 和 `disable`，使用 `pwsh` 7.4+；不支持 `shadow`、`--batch` 和 `profile` |

## analyze 读取哪些内容

`analyze` 会读取 `.psm1` 模块、`.ps1` 脚本和 `.psd1` 清单（`RequiredModules`），跟踪 `Import-Module`、`using module` 和点源（dot-source）引入的文件，并标出 PowerShell 行为不同的地方：隐式输出和数组展开，不区分大小写的 `-eq`、`-match` 和哈希表键，`$null`，以及隐式转换（`5 / 2` 是 2.5，`[int]2.5` 是 2）。

## 哪些内容能跨越桥接层

参数为 `[string]`、整数、`[double]`、`[bool]`/`[switch]`、数组、`[hashtable]` 或未标注类型的函数，会由生成的 `ps/<crate>.ps1` 通过 P/Invoke 桥接；filter、`begin`/`process` 块、管道输入、`[scriptblock]`、`[ref]` 和其他 .NET 类型会保留在 PowerShell 中，并注明原因。`diff` 通过之后，`rust-anything enable <crate>` 会在原文件末尾以点源方式引入包装层，`disable` 会把它移除。

## 一次调用的开销

每次调用都以 PowerShell 代码编码的 JSON 跨边界：在 Apple M4 上，几个标量约为 0.1 ms，数组和哈希表更多，所以只有每次调用的工作量超过这个开销的函数才会变快（`bench` 会测量你的函数）。工具中的 PowerShell 之所以慢，多半是因为每条命令都要启动一个新的 `pwsh` 或 `powershell.exe`，这是任何移植都解决不了的：请让一个 shell 保持打开，并把命令发给它（见[常见问题](/docs/project/faq)）。
