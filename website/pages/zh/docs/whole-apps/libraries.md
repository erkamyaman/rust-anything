---
title: 把程序库移植到 Rust
description: 程序库没有可以回放的进程。它的公共 API 就是前门，每个单元的录制用例就是证明。
---

# 程序库

程序库没有可以回放的进程：它的公共 API 就是前门，每个单元的录制用例就是证明。

```sh
rust-anything app front-door .        # rust/app：包含公共 API 的 Rust crate
# 每个单元走一遍核心闭环：bridge、record、port.rs、build、diff、gate；然后：
rust-anything app wire . textkit-rs   # 从 rust/app 重新导出；原实现导入它的影子模块
rust-anything app replay .            # 所有已接入单元的用例；回退 = 仍在原实现中的导出项
rust-anything app lift .
```

- 当仓库既没有 `main` 也没有服务端时（否则使用 `--library`），`app front-door` 会找出公共 API（每个单元的导出项），并把 `rust/app` 搭建为一个库 crate。每个已接入的单元都会成为它的一个模块：`pub use textkit_rs::port as textkit;`。
- `app wire` 接收由 `bridge` 生成的 crate，运行 `gate`，并写出该单元可直接替换的影子模块：原来的包会导入它来代替该单元，这样调用方继续使用原有 API，并调用到 Rust。`RUST_ANYTHING_UNIT_<NAME>=original` 可以把该单元切回原实现（C：构建时不加影子模块的编译参数）。PHP、C#、PowerShell 和 Swift 的程序库单元目前还没有影子模块。对于这些单元，`app wire` 会停下来，并告诉你如何切换到生成的包装层。
- `app replay` 通过绑定代码运行每个已接入单元的录制用例。回退率是 Rust 尚未应答的公共导出项所占的比例，包括未接入的单元，以及 `bridge` 保留在原语言中的导出项。JSON 会把 `fallback.basis` 设为 `library_exports`。即使使用 `--case`，这个比例描述的也是整个 API；通过数只涵盖选中的调用。
- `app lift` 要求回退率为 0 且每个单元都通过 `gate`；它会剥离各单元的绑定代码、包装层和影子模块，让 `rust/app` 成为一个纯 Rust 程序库。它不会改动任何 `port.rs`，所以之前通过绑定代码一致的用例仍然描述着它；检查清单会对原项目中仍在导入影子模块的文件发出警告。
