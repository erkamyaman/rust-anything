---
title: 影子运行
description: 针对单个模块的影子测试。一个可直接替换的模块同时运行原实现和 Rust，返回原实现的结果，并报告不一致。
---

# 影子运行

```sh
rust-anything shadow <crate>
```

`shadow` 生成一个与原实现 API 相同、可以直接替换的模块：TS 或 Python 模块、Go 包、Ruby 文件、Java 类（用于 Java 和 Kotlin），或者 C 文件。在应用原本加载原实现的地方加载它；C 的影子则要编译并链接进构建。它同时运行两者，返回原实现的结果，并在你于生产环境中建立信心的过程中，报告 Rust 的不一致。

有四种语言目前还没有影子模块。对它们，`shadow` 会停下来，并说明 `diff` 通过之后应该改用什么做法：

| 语言 | 替代做法 |
| --- | --- |
| PHP | PHP 加载原实现之后，就无法重新定义函数：请 require 生成的 PHP 包装层，代替原文件 |
| C# | C# 在编译时就绑定了调用：请把生成的包装层编译进项目，调用 `<namespace>.Rust` 中的类（或者用 `using` 为它们起别名），并把构建好的库放在应用旁边 |
| PowerShell | `rust-anything enable <crate>` 会在原文件末尾以 dot-source 方式加载生成的包装层 |
| Swift | Swift 在编译时就绑定了调用：请把生成的包装层编译进 target，代替原文件 |

## 选择模式

| 模式 | 行为 |
| --- | --- |
| `shadow`（默认） | 同时运行两者，返回原实现的结果，报告不一致 |
| `new` | 切换到 Rust |
| `old` | 关闭 Rust |

| 语言 | 如何设置模式 |
| --- | --- |
| TS、Python、Go、Ruby | 环境变量 `RUST_ANYTHING_MODE=old\|shadow\|new` |
| Java、Kotlin | JVM 属性 `-Drust-anything.mode=old\|shadow\|new`；不会读取 `RUST_ANYTHING_MODE` |
| C | 没有开关：生成的 C 影子始终同时调用两者，并返回原实现的结果 |

`RUST_ANYTHING_UNIT_<NAME>=original` 会在读取模式之前，就把一个单元交给原实现，在除 C 以外的每种影子中都有效：Java 类会读取它，TS、Python、Go 和 Ruby 模块也会。

当 TS/JS 或 Python 单元用 `enable` 启用之后，就没有什么可以比较的了：影子不会把这些调用计入 `calls`，而是计为 `alreadyRust`（Python 中为 `already_rust`），并对每个函数提示一次。请先运行 `disable`。

公共 API 不会改变。调用方导入的是相同的函数，或者改为导入影子模块；C 的影子则编译并链接进构建。

## 有限度地镜像（TS/JS 和 Python）

```sh
rust-anything shadow <crate> --sample 0.05 --until 2026-12-31 --side-effects send_mail,charge
```

- `--sample` 只比较这个比例的调用（大于 0，最大为 1），其余调用只运行原实现。
- `--until` 在这个日期（UTC）过后停止比较，这样，被遗忘的影子就不会继续增加调用的开销。
- `--side-effects` 列出会写入、发送或扣款的导出项或类：对它们只运行原实现，绝不调用移植版，所以什么都不会发生两次。

## 从不一致到录制用例

在应用运行的地方设置 `RUST_ANYTHING_SHADOW_JOURNAL=<file>`，影子就会按 `record --inputs` 的格式，把每次不一致的函数调用追加到该文件。类方法或构造函数中的不一致会打印出来，但不写入日志，所以只导出类的单元不会有日志。日志中保存的是真实输入：请把它放在允许存放这类数据的地方。然后：

```sh
rust-anything fuzz <crate> --journal <file> --keep
```

这条命令会让日志中的每次调用在原实现上运行两遍，只有两次结果相同时才拿来比较，所以依赖时钟或外部状态的调用会被丢弃，不会保留。`--keep` 会把移植版仍然答错的调用追加到 `cases.jsonl`，每条都在 `from` 中注明日志文件和行号，从此由 `diff` 检查它们。
