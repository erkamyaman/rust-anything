---
title: 把 PHP 移植到 Rust
description: 把 PHP 函数和受支持的静态方法桥接到 Rust，或者录制并回放 PHP CLI 或服务端。
---

# PHP

| | |
| --- | --- |
| 单元 | 由顶层函数或受支持的 `final` 类组成的文件或文件夹 |
| 桥接层 | 基于 `ext-ffi` 的 JSON 分发器 |
| 目前可用 | 单元桥接层和整个应用。CLI 和服务端（`php -S`）请使用 `app record`、`app replay` 和前门。 |
| 状态 | 已在门面后的 PEAR `XML_Util` 1.4.5 上验证：1,838/1,838，门禁通过；不支持 `shadow`、`--batch` 和 `profile` |

## analyze 读取哪些内容

`analyze` 能为 PHP 应用制定计划：Composer 包和 PSR-4 自动加载，松散比较、整数溢出变成浮点数等风险，以及 Composer 包到 crate 的映射。类型来自 PHP 类型和 phpdoc。

## 迁移整个 PHP 应用

PHP CLI 或服务端可以被录制、回放，并放到 Rust 前门之后：

```sh
rust-anything app record . -- php cli.php
rust-anything app record . --http -- php -S 127.0.0.1:{port} router.php
rust-anything app replay .
rust-anything app front-door .
```

## 哪些内容能跨越桥接层

参数为标量、字符串、列表和关联数组的顶层函数，会通过 PHP 的 FFI 桥接。受支持的 `final` 类也可以桥接它们的公共静态方法。按引用传递的参数（`int &$n`）同样会桥接：移植版以 `&mut` 接收它，`diff` 会比较它在调用之后的值。使用对象、可变参数、callable 或生成器的函数会保留在 PHP 中，并注明原因。

CI 只在 macOS 上安装 PHP，所以 PHP 测试在 CI 的 macOS 上运行，在 Linux 和 Windows 上则会跳过。
