---
title: 把 Go 移植到 Rust
description: 通过类型化 cgo 调用和生成的二进制传输协议，把 Go 包移植到 Rust，放在保持原 API 的包中。
---

# Go

| | |
| --- | --- |
| 单元 | 一个包 |
| 桥接层 | 类型化 cgo 调用与生成的二进制传输协议，放在保持原 API 的包中 |
| 录制与回放方式 | 生成的 Go 驱动，作为独立模块构建 |
| 依赖 | Go 1.22+ |
| 状态 | 已在 Go 1.24 的 `path` 上验证：2,642/2,642（其中 542 条来自 Go 自身的测试表），门禁通过 |

`profile` 通过 `go test` 工作：`rust-anything profile <repo> -- go test -run X -bench . ./pkg`。`rust-anything record <crate> --from-tests -- go test ./pkg` 会加入你的测试发出的调用。批处理通过 `NewFnBatch(items)` 创建；用完后需要关闭。

## 移植版必须做对的地方

- 参数或返回值是匿名结构体的函数会保留在 Go 中。要桥接这样的函数，请在同一个文件中声明一个导出的结构体，字段都用受支持的类型，并在函数签名中使用它的名称。
- `path.Clean`：Go 的 `lazybuf` 在写入索引回退后读取的是该索引处的字节，而不是最后保留的字节（9 条用例，来自 Go 自身的测试表）。
- `strings.ToLower` 逐个 rune 转小写：`ΣΊΣΥΦΟΣ` 变成 `σίσυφοσ`，而 Rust 的 `to_lowercase` 会应用词尾西格玛规则。Go 还会把 `İ` 映射为 `i`，而 Rust 得到的是 `i̇`。
- Go 按字节切分字符串；切断一个 rune 后，到 JSON 中每个字节都会变成一个 U+FFFD。

## 速度

Go 运行叶子函数只需几纳秒，而单次 cgo 调用本身就要约 80 ns。在 `path` 上，`bench` 测得移植版逐次调用更慢，耗时约为 Go 的 25 倍：请移植更大的单元。改成批处理后，工作移到 Rust 中，并在全部核心上运行：`Slugify` 处理 50,000 个字符串在 Go 中耗时 49 ms，逐次调用的移植版更慢，耗时是它的 1.1 倍。早先的 4x 批处理数据已经撤回，还没有重新测量过。批处理 crate 使用 mimalloc 分配内存：使用系统分配器时，Go 批处理比单线程还慢。

详情：[六种语言](/docs/real-world/six-languages)。

Go 代码究竟该不该移植？见[把 Go 迁移到 Rust](/docs/migrate/go-to-rust)。
