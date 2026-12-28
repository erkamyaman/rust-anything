---
title: 把 Swift 移植到 Rust
description: 通过基于 C ABI 的 JSON 分发器，把 Swift 顶层函数桥接到 Rust，trap 和抛出的错误也会比较。
---

# Swift

| | |
| --- | --- |
| 单元 | SwiftPM target 或文件夹中由顶层函数组成的文件 |
| 桥接层 | 基于 C ABI 的 JSON 分发器，位于 `swift/<Crate>.swift`，它会连同参数标签、默认值和 `throws` 重新声明每个函数，并导入生成的 C module map |
| 目前可用 | 单元桥接层。由命令运行的整个应用，请使用 `app record` 和 `app replay`。 |
| 状态 | 已在一个 SwiftPM 测试夹具上测试：`analyze`、桥接、录制、构建、diff、gate 和 bench，在 macOS arm64 上运行（尚未在 Linux 或 Windows 上运行过）；不支持 `shadow`、`--batch` 和 `profile` |

## analyze 读取哪些内容

`analyze` 会读取 SwiftPM 包（`Package.swift` 及其 `.package(url:)` 依赖，映射为 crate），把 `import` 解析到包内的 target，把导入了 SwiftUI、UIKit 或 AppKit 的文件作为 UI 放在一边，并标出 Swift 行为不同的地方：`Int` 溢出、`!` 和越界下标会触发 trap，字符串按字素簇计数和比较，以及 `Double` 的文本形式。

## 哪些内容能跨越桥接层

文件中的顶层函数，如果参数和返回值是 `String`、整数、`Double`/`Float`、`Bool`、可选值、数组和 `[String: T]`，包括带 `throws` 的，会通过 C module map 桥接（录制和 diff 需要 PATH 中有 `swiftc`；Xcode 或 Swift 5.9+ 工具链）。方法、扩展、闭包、`inout`、泛型、`async`、`Set` 和项目自己的类型会保留在 Swift 中，并注明原因。

## 在你的 target 中使用移植版

`diff` 通过之后，把生成的 `swift/<Crate>.swift`（`foo-rs` 对应 `swift/FooRs.swift`）编译进 target，代替原文件，并加上 `-I swift`（用于 `swift/<Crate>Native/` 中的 module map）和 `-L swift`（用于构建好的库）。保留在 Swift 中的函数（例如可变参数函数）不在包装层中：crate 的 README 和包装层的文件头会指出它，你需要先把它从原文件移到另一个留在 target 中的文件里。

crate 以 `overflow-checks = true` 构建，所以在 Swift 会触发 trap 的地方，移植版的 `+` 会 panic，而包装层会把 Rust 的 panic 变成 `fatalError`：`diff` 是拿 trap 与 trap 比较。移植版的 `Err("Type: message")` 会作为带有该类型名和消息的 `<Crate>Error` 抛出，`diff` 会把两者都与原实现的错误比较。
