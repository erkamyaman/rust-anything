---
title: Rust 版 validator.js
description: 移植到 Rust 的 validator.js。128,200 次录制调用中有 128,175 次结果相同，21 个常用校验中有 17 个更快。
---

# Rust 版 validator.js

[validator.js](https://github.com/validatorjs/validator.js) 用于在 JavaScript 中校验字符串：邮箱、URL、电话号码、税号等等。[validatorjs-rs](https://github.com/erkamyaman/validatorjs-rs) 用 Rust 提供同样的校验，这样 Rust 后端接受的输入就与它前面的 JavaScript 表单一致。

## 使用方法

它没有发布到 crates.io，请直接从仓库引入：

```toml
[dependencies]
validatorjs-rs = { git = "https://github.com/erkamyaman/validatorjs-rs" }
```

```rust
use validatorjs_rs::{is_email, is_mobile_phone, EmailOptions, MobilePhoneOptions};

assert!(is_email("foo@bar.com", &EmailOptions::default()));
assert_eq!(is_mobile_phone("+905551234567", "tr-TR", &MobilePhoneOptions::default()), Ok(true));
```

每个函数都沿用 validator.js 的名称，只是改成蛇形命名：`isEmail` 对应 `is_email`。

## 结果相同

每次调用都先在 validator.js 13.15.35 中运行。移植版必须返回相同的值，或抛出相同的错误。

| 调用 | 结果相同 |
| --- | ---: |
| 来自 validator.js 自身测试的 9,792 次，加上生成的 118,408 次 | 128,175/128,200 |
| 191,998 次新的随机调用 | 全部 |

另外 25 次调用的输入里含有半个 emoji，也就是孤立代理项。JavaScript 字符串可以存放它，Rust 的 `&str` 不行。

## 速度

21 个常用校验中有 17 个在 Rust 中更快。平均为 1.93x（几何平均），不计 `isJSON` 则为 1.49x。下表列出其中几个更快的，以及全部四个更慢的：

| 函数 | validator.js | validatorjs-rs | 加速比 |
| --- | ---: | ---: | ---: |
| `isJSON` | 2,267 ns | 6.3 ns | 362x |
| `isEmail` | 851 ns | 156 ns | 5.5x |
| `isIP` | 132 ns | 44 ns | 3.0x |
| `isStrongPassword` | 1,670 ns | 982 ns | 1.7x |
| `isURL` | 747 ns | 466 ns | 1.6x |
| `isMobilePhone` | 79 ns | 73 ns | 1.1x |
| `isBase64` | 541 ns | 566 ns | 0.96x |
| `isCreditCard` | 169 ns | 237 ns | 0.71x |
| `isMACAddress` | 110 ns | 167 ns | 0.66x |
| `isISO8601` | 65 ns | 251 ns | 0.26x |

以上是单次调用的耗时，2026 年 12 月 6 日在 Apple M4 上用 Node 24.15.0 和 Rust 1.100.0 测得。JavaScript 调用 validator.js，Rust 调用移植版。如果从 Node 应用调用移植版，还要加上往返 Rust 的开销。[完整表格](https://github.com/erkamyaman/validatorjs-rs#speed)和基准测试都在仓库中。

## 简单重写会出错的地方

下面每一条都是由录制的调用发现的：

- 在 JavaScript 中，`/s/i` 不匹配长 s（`ſ`）；在 Rust 的 `regex` crate 中会匹配。
- `isLength` 按 UTF-16 码元计数，再减去代理对的数量；`isByteLength` 按 UTF-8 字节计数。
- `min` 和 `max` 是字符串时，`isInt` 会逐个字符比较。
- `toDate("50")` 返回 1950 年。
- `isPassportNumber` 的第一步检查接受国家代码 `us`，随后却抛出 `TypeError`。

## 与原版的不同

- 没有时区的日期按 UTC 处理，而 validator.js 使用系统时区。
- 参数有类型。在需要字符串的地方传入数字，validator.js 也会给出结果；而在这里，Rust 不允许这样写。

## 自己验证

```sh
git clone https://github.com/erkamyaman/validatorjs-rs
cd validatorjs-rs
cargo test -p validatorjs-verify --test recorded -- --nocapture
```

它会输出 `128175/128200 cases match, 25 known differences, 0 mismatches`。这一步不需要 Node。

想移植你自己的库，请从[把 TypeScript 迁移到 Rust](/docs/migrate/typescript-to-rust) 开始。
