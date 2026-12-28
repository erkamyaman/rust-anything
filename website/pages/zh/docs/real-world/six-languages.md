---
title: 六种语言
description: 在 Go、Ruby、Python、Java 和 C 的真实代码上端到端运行 rust-anything，包括逐次调用和批处理的速度，以及这些运行发现的 bug。
---

# 六种语言的真实代码

rust-anything 在下表每种语言的真实代码上都端到端运行过（analyze、bridge、record、port、diff、gate、bench）。代码必须已经在这台机器上：从互联网下载的代码不会被执行。所以目标是随已安装的工具链附带的标准库模块；对于 Java 和 C，磁盘上没有合适的库源码，就把 JDK 和 glibc 本身放在一层很薄的门面之后，充当参照基准。PHP 的代码是 PEAR 的 `XML_Util`，由 Homebrew 的 PHP 安装，放在一层由顶层函数组成的门面之后（PHP 桥接层支持顶层函数，从 #1046 起也支持成员全部为静态的 final 类的公共静态方法）。C# 的代码是 Google.Protobuf 的 C# 运行时（protobuf v29.0），它的源码此前已经由一次 Bazel 构建拉取到这台机器的 Bazel 缓存中；没有门面，用的就是这个库自己的公共静态方法。

移植版、录制用例和额外输入位于 [`demo/real-world`](https://github.com/erkamyaman/rust-anything/blob/main/demo/real-world/README.md)。

| 语言 | 代码 | 函数 | 录制用例 | 结果 |
| --- | --- | ---: | ---: | --- |
| Go | Go 1.24 标准库中的 `path` | 7（另有 1 个保留） | 2,642（542 条来自 Go 自身的测试表） | 2,642/2,642，门禁通过 |
| Ruby | Ruby 3.3 的 `shellwords.rb` | 3 | 1,617（446 条抛出异常） | 1,617/1,617，门禁通过 |
| Python | CPython 3.13 的 `colorsys.py` | 6 | 2,400 | 2,400/2,400，门禁通过 |
| Java | 门面后的 JDK 21（`Integer`、`Long`、`Math`、`Double.toString`、`URLEncoder`、`Base64`、`toUpperCase`） | 11 | 4,492（226 条抛出异常） | 4,492/4,492，门禁通过 |
| C | 门面后的 glibc（`strtol`、`atoi`、`strtod`、`strspn`、`strcmp`、ctype） | 9 | 1,860（6 条崩溃） | 去掉一条未定义行为用例后 1,859/1,859，门禁通过 |
| C | aklomp/base64（内置于 mypyc 的运行时中） | 7 个中的 0 个 | - | 仅规划：每个函数都接收输出缓冲区或状态结构体 |
| PHP | 门面后的 PEAR `XML_Util` 1.4.5（New BSD，Stephan Schmidt），PHP 8.5.12 | 7 | 1,838（41 条抛出 `TypeError`；286 条来自专门编写的输入） | 1,838/1,838，门禁通过 |
| C# | Google.Protobuf 3.29.0 的 `CodedOutputStream.ComputeSize.cs`（BSD-3-Clause，Google），.NET SDK 11.0.100 | 16（另有 6 个保留） | 2,941（1 条抛出异常；2,528 条来自专门编写的输入） | 2,941/2,941，其中 2 条列在 `known-diffs.jsonl` 中（孤立代理项），门禁通过 |

## 速度

Python、Go、Ruby 和 Java 的第一版桥接层把每个参数和结果都以 JSON 文本传递，开销是这些函数实际工作的 10-50 倍。之后它们被重写为直接转换值。现在 `bench` 只为调用计时（参数在进程内只解码一次），并给出是否上线的结论。

| 语言 | 之前的逐次调用 | 现在的逐次调用 | Rust 相比原实现（`bench`，几何平均） | 结论 |
| --- | ---: | ---: | --- | --- |
| Ruby | 6.9-9.5 µs（Fiddle + JSON） | 0.36-1.15 µs（magnus 扩展） | **快 4.4 倍**（各函数为 3.6-7x） | 上线 |
| Python | 11.7 µs（JSON） | 约 0.3 µs（直接 PyO3 转换） | **快 1.35 倍**（大多数调用为 1.5-1.9x） | 上线 |
| C | - | 没有跨边界开销：直接链接 | 更慢，耗时是原来的 1.1 倍：ctype 快 1.1-1.4 倍，glibc 精心调优的 `strtod`、`strspn`、`strcmp` 耗时是原来的 1.4-2.0 倍 | 优化，或把较慢的函数留在 C 中 |
| Java | 约 1.7 µs（JNI + JSON） | 30-800 ns（类型化 JNI 和二进制传输协议） | 更慢，耗时是原来的 5.6 倍 | 移植更大的单元 |
| Go | 2.6 µs（cgo + JSON） | 0.11-0.42 µs（类型化 cgo 和二进制传输协议） | 更慢，耗时约为原来的 25 倍 | 移植更大的单元 |
| PHP | - | 1.1-2.6 µs（`ext-ffi` + JSON，第一版 PHP 桥接层） | 更慢，耗时约为原来的 11 倍（各函数为 2.4-20 倍） | 移植更大的单元 |
| C# | - | 0.56-3.3 µs（P/Invoke + JSON，第一版 C# 桥接层） | 更慢，耗时约为原来的 33 倍（各函数为 17-100 倍） | 移植更大的单元 |

Go 和 Java 中的列表、Map、结构体和多返回值，通过按类型生成的二进制传输协议跨边界：Go 的 `WordFreq`（一个 map）从 5.1 µs 降到 1.0 µs，`Midpoint`（一个结构体）从 7.2 µs 降到 1.0 µs；Java 的 `frequencies`（一个 `Map`）从 8.4 µs 降到 1.0 µs，`words`（一个 `List<String>`）从 6.0 µs 降到 0.57 µs，比 Java 本身快 1.39 倍。

TypeScript（x18n core，九个单元，27 个函数，使用相同的用例）：二进制传输协议把桥接开销平均降低了三分之一（`rangeContains` 3.6 -> 1.1 µs，`applyTextEdits` 10.4 -> 5.7 µs，`toWireRange` 5.0 -> 2.6 µs），`buildTree` 从与 TS 持平变为比 TS 快 2.0 倍。其他函数都是 V8 只需 15-600 ns 就能运行的叶子函数：与 Go 和 Java 一样，在 Rust 中仍然更慢。

决定因素是：

- **解释型原实现（Python、Ruby）**：调用 Rust 的开销约为 100-300 ns，而 Rust 代码比解释器快得多，所以即使是小函数也能获益。
- **编译型原实现（Go、经过 JIT 的 Java）**：原实现的叶子函数只需 4-90 ns；单次 cgo 调用本身就要约 80 ns，带字符串的 JNI 调用更多。没有任何桥接层能让一个 5 ns 的函数更快。这些语言只有在一次调用完成大量工作时才能获益：把函数和它的调用方一起移植。`bench` 会这样告诉你。
- **PHP**：第一版桥接层通过 `ext-ffi` 以 JSON 传递每个参数和结果，还没开始任何工作，每次调用就要约 1.1 µs。`XML_Util` 的函数在 PHP 8.5 中只需 78-102 ns（`attributes_to_string` 约 1.1 µs），所以经过 Rust 之后，每个函数都更慢。用 `bench` 在 Apple M4（10 核）上测量，当时还有其他构建在运行（平均负载 10-16）：第二次运行得到 0.04-0.29x。结论不受这些噪声影响，但具体的比值会受影响。
- **C**：没有跨边界开销；Rust 代码直接与 C 代码对比，结果反映的是移植版本身的特性。
- **C#**：第一版桥接层通过 P/Invoke 以 JSON 传递每个参数和结果。Google.Protobuf 计算大小的函数在 .NET 11 中需要 29-87 ns，而且两侧都通过反射（`MethodInfo.Invoke`）调用，这部分开销包含在这 29-87 ns 之内。用 `bench` 在 Apple M4（10 核）上测量，当时还有其他构建在运行（平均负载 11-20），所以具体的比值有噪声，但结论没有。

### 批处理：x18n 的搜索

上面的叶子函数移植是按逐次调用测量的。在 x18n 的侧边栏搜索中（50,000 个键，逐字母输入），`rust-anything profile` 显示 `fuzzyScore` 约占整个运行时间的四分之一，由 `matched` 按键逐个调用，并建议使用 `--batch fuzzyScore:text`。生成的 `FuzzyScoreBatch` 把键留在 Rust 中；`port.rs` 中的 `FuzzyScoreIndex` 只做一次把它们小写化为 UTF-16 的处理，并为每个键保存一个 64 位码元掩码，因此大多数不可能匹配的键无需读取即可跳过。对于每个查询，结果都与 TS 流水线完全一致：

| | 每次查询 ms | 相比 TS |
| --- | ---: | ---: |
| TS 流水线 | 10 | 1x |
| 采用相同缩小范围策略的 TS | 4.1-5.4 | 2x |
| 批处理，默认索引（逐条移植，4 核） | 5.1 | 1.7x |
| 批处理配合 `FuzzyScoreIndex`（掩码），napi，4 核 | 1.2 | 7x |
| 批处理配合自行排序的 `FuzzyScoreIndex`，napi，4 核 | 0.45-0.56 | 18-22x |
| 同上，wasm，单线程 | 0.95 | 11.5x |

从 7x 到 20x 的提升：在 1.2 ms 中，有 0.4 ms 是基准测试自身的 `Array.from(order, i => keys[i])`（普通循环只需 0.02 ms）。其余的提升来自让索引自行排序：当新查询是上一次查询的延伸时，它只重新给上一次查询的匹配结果打分（不匹配 `s` 的键不可能匹配 `se`），单字母查询从首次出现位置表中读取，ASCII 键按字节打分，并用计数排序对整数分数排序。Callgrind 显示，在 30 字节的键上，库函数调用（`memchr`、`memcmp`）比普通循环开销更大。部分提升来自算法本身，所以基准测试也运行了采用相同缩小范围策略的 TS：Rust 比它快 7-12 倍（wasm 为 5 倍）。

其他语言中的相同模式：4 核上的 Rust 批处理与单线程的原实现对比，结果和错误完全一致。Java 一行已经撤回，Go 一行还没有重新测量：见下面的更正。

| 语言 | 工作负载 | 原实现（单线程） | 逐次调用的移植版 vs 原实现 | 批处理（4 核） vs 原实现 |
| --- | --- | ---: | ---: | ---: |
| Python | 测试夹具 `slugify`，20,000 个字符串 | 98 ms | - | 17x |
| Ruby | 测试夹具 `slugify`，20,000 个字符串 | 110 ms | - | 12.7x |
| Ruby | `Shellwords.shellescape`，50,000 个混合值 | 88 ms | - | 11.8x |
| Go | 测试夹具 `Slugify`，50,000 个字符串 | 49 ms | 0.93x | 未重新测量（最初的数据已撤回，见下面的更正） |

Go 批处理最初比单线程还慢：移植版为每个数据项分配内存，而 glibc 的分配器在 Go 进程内让各线程串行执行。现在批处理 crate 使用 mimalloc。shellescape 批处理还发现了一个逐次调用录制遗漏的移植版 bug：Ruby 符号（`shellescape(:sym)`）返回的是它们的 JSON 标记。已在移植版中修复。

随后，Go 和 Java 的批处理比它们自己的早期版本更快了（当时的 4x 和 3x 数据后来已撤回：见下面的更正）。在批处理内部，有一半时间并不是实际工作：结果在单个线程上拼接和释放，Go 又复制了一次，Java 对每个字符串都通过 modified UTF-8 做一次 JNI 调用。现在字符串结果批量返回，在全部核心上直接写入 Go 自己的缓冲区或一个 Java `char[]`。另一半来自移植版本身：在单线程上，Rust 的 `slugify` 只比 Go 快一点点，比 Java 的 JIT 还慢。处理 ASCII 小写化时不查表、不生成中间字符串，解决了这个问题；Java 的移植版为了保留词尾西格玛规则，只把包含 `Σ` 的那个以空白分隔的片段作为整体转小写。逐次调用时，Go 移植版从 0.73x 提升到 0.93x，Java 移植版从 0.46x 提升到 0.68x。

**更正（2026-11-19，[#110](https://github.com/erkamyaman/rust-anything/issues/110)）。** 上面的 Java `slugify` 数据站不住脚：

- **移植版在某些文本上是错的。** Java 的 `Character.isLetterOrDigit` 按 UTF-16 码元判断字母和十进制数字；移植版使用的是 Rust 的 `char::is_alphanumeric`，它还会接受 `²`、`Ⅰ`、`½`、`ि` 这样的元音符号，以及 U+FFFF 以上的字符。`slugify("a²b", 0)` 得到的是 `a²b`，而不是 `a-b`。基准测试用的 50,000 个字符串中没有这些字符，录制中也没有。现在移植版按 UTF-16 码元检查通用类别，`record` 会把这些字符加入每个字符串陷阱，该测试夹具的录制结果为 1,596/1,596。
- **这场比较并不公平。** 批处理在 4 核上运行，对手却是 Java 的串行循环；批处理在开始计时之前就已经构建好；而且两侧报告的都是 15 次调用中最快的一次。问题的报告者改用 JMH，采用相同的输入、相同数量的 worker，并把复制也计入时间，测得使用 4 个 worker 时，Java 原实现为 9.8 ms，Rust 批处理为 24.7 ms；使用 1 个时分别为 34.1 ms 和 43.0 ms（50,000 个字符串，Windows，Core i5-12450H）。Java 原实现更快。Go 一行是用同样的方法测量的，还没有重新运行。

## 这些运行发现了什么

### rust-anything 中的 bug，已修复

- **浮点数变化了一个 ULP**（Java 运行）。`serde_json` 默认的浮点解析器并不总是正确舍入。rust-anything 在读取录制的输入时扰动了它们，生成的 crate 又扰动了一次。43 条 `Double.toString` 用例在移植版正确的情况下失败。通过在 rust-anything 及其生成的每个 crate（napi-rs、wasm 和 JSON 分发器）中启用 `serde_json` 的 `float_roundtrip` 特性修复。
- **C 崩溃中断了录制**（C 运行）。超出 C 函数约定范围的输入（`isalpha(INT_MAX)`）会让 glibc 段错误。现在 C 驱动会在 fork 出的子进程中运行每条用例，并记录 `crash: SIGSEGV`；对这类用例，`diff` 接受移植版的任何行为，因为 C 的行为本身就是未定义的。
- **没有识别 `module_function :name`**（Ruby 运行）。`shellwords` 在方法之后用符号参数声明它的模块函数；导出项识别器只认识不带参数的 `module_function` 形式。现在两种形式都能识别。
- **无类型代码得到了无效输入**（Python 运行）。`colorsys` 没有类型注解，所以 1,800 条生成用例中有 1,709 条是 `TypeError`。现在在 Python 和 Ruby 中，未标注但按数值使用的参数（`r - g`、`max(r, g, b)`、`x < 1`）会被标为 `number` 类型：剩下 94 个错误，全都是真实的（`ZeroDivisionError`）。
- **从未录制以浮点数位置传入的整数**（Python 运行）。Python 调用方传 `1` 和传 `1.0` 一样常见，而 `colorsys` 会原样传递整数（`hsv_to_rgb(0, 0, 7)` 是 `(7, 7, 7)`）。现在录制时，Python 用例中每四条就有一条把整数值作为 int 传入；这暴露了一个类型为 `f64` 的移植版中的 134 处不一致。
- **TypeScript 时代遗留的消息**：“must stay in JS”、“kept in TS”、“characterization tests against the TS code” 现在都会写出实际的源语言。
- **重新打开的核心类**（`shellwords.rb` 中的 `class String`）现在会被标为猴子补丁风险。
- **一个不可能失败的测试**（PHP 运行）。一个会解码 `&#39;` 的移植版通过了，因为唯一含有 `&#39;` 的输入同时含有 `&nbsp;`，后者的 ISO-8859-1 结果不是 UTF-8，所以 PHP 的结果从未被录制下来。换成能让结果保持为 ASCII 的输入之后，这个有问题的移植版在 2 条用例上失败。录制会跳过 JSON 无法容纳的结果；请确认你所依赖的用例确实在 `cases.jsonl` 中。

### 移植版必须匹配的行为，由 `diff` 发现

每一行都是第一版移植中的一处不一致，由录制用例发现。标有 *fixture* 的行来自 `tests/fixtures/` 中为每种语言编写的小型测试项目；其余的来自上面的真实运行。

- Go `path.Clean`：Go 的 `lazybuf` 在写入索引回退后读取的是该索引处的字节，而不是最后保留的字节（9 条用例，来自 Go 自身的测试表）。
- *fixture* Go 的 `strings.ToLower` 和 Ruby 的 `downcase` 逐个 rune 转小写：`ΣΊΣΥΦΟΣ` 变成 `σίσυφοσ`，而 Rust 的 `to_lowercase` 会应用词尾西格玛规则。Go 还会把 `İ` 映射为 `i`，而 Rust 得到的是 `i̇`。
- *fixture* Go 按字节切分字符串；切断一个 rune 后，到 JSON 中每个字节都会变成一个 U+FFFD。
- *fixture* Ruby 的 `slugify` 在 `max` 为负数时抛出 `NoMethodError`（`slug[0, -1]` 是 `nil`）：这是原实现中的 bug，移植版要么保留它，要么先修复调用方。
- *fixture* Ruby 的 `Array#sum` 使用 Kahan-Babuska 求和，并从整数 0 开始，所以 `[-0.0].sum` 是 `0.0`。
- Ruby 的 `Float#to_s` 从 1e15 起使用指数形式（`1e15.to_s` 是 `1.0e+15`，`1e14.to_s` 是 `100000000000000.0`）；数组中的 `nil.inspect` 是 `nil`。
- *fixture* Java 的 `\s` 只匹配 ASCII；Rust 的 `split_whitespace` 还会在 U+00A0 处切分。
- Python 的“整数或浮点数”结果：`colorsys` 在 `+`、`-` 和 `*` 运算中保留整数，所以忠实的移植版使用一个小型的“整数或浮点数”类型而不是 `f64` 来计算（录制了 int 之后发现 134 条用例）。
- glibc 的 `strtod("-")` 什么都不转换，返回 `+0.0`，而不是 `-0.0`。
- PHP 的 `html_entity_decode($s, ENT_COMPAT, 'ISO-8859-1')` 会让 `&#0;`-`&#8;`、`&#11;`、`&#12;`、`&#14;`-`&#31;`、`&#39;` 和 `&#127;`-`&#159;` 保持原样。
- PHP 以 14 位有效数字输出浮点数，小于 1e-4 以及舍入后达到 1e14 时使用指数形式：`0.00001` 是 `1.0E-5`，`99999999999999.9` 是 `1.0E+14`，`-0.0` 是 `-0`。
- *fixture* PHP 自己的参数类型在生成的包装层中同样生效：`top(0, 1)` 在调用 Rust 之前就会抛出相同的 `TypeError`，所以即使函数还没有移植，这些用例也会通过。
- *fixture* C# 的 `null` 传给 record 或 POCO 参数时仍然是 `null`，原实现会抛出 `NullReferenceException`；移植版必须返回这个错误，而不是带着缺失的字段继续计算。

在第一版移植中就已处理、并由录制用例确认的：

- Java 的 `Integer.parseInt` 通过 `Character.digit` 接受任何 Unicode 十进制数字（`١٢`、`２`）。
- Java 的 `Double.toString`（JDK 19+）输出最短的十进制表示，但至少两位数字：`4.9E-324`，而 Rust 的最短形式是 `5e-324`。
- Python 的 `max(nan, 1, 2)` 是 `nan`（除非后面的值比较结果更大，否则第一个值胜出）；`-0.0 % 1.0` 是 `0.0`。
- glibc 的 `toupper(-128)` 是 `128`（它的表接受有符号 `char` 值）；`strtol` 在 base 为 0 时把 `077` 读作八进制，把不带十六进制数字的 `0x` 读作 `0`。
- .NET 的 `Encoding.UTF8.GetByteCount(null)` 会抛出 `ArgumentNullException`，所以 `ComputeStringSize(null)` 也会抛出；移植版接收 `Option<String>` 来保留这一行为。一个按字符数而不是 UTF-8 字节数计算的移植版，在 123 条用例上失败。

### 这些运行暴露的限制

- **传递缓冲区的 C API。** aklomp/base64 的公共函数接收 `char *out, size_t *outlen` 或 `struct base64_state *`。C 桥接层只支持标量和 `const char *`，所以把它们全部保留在 C 中，并注明原因。支持输出缓冲区模式是 C 的下一步。
- **C 宏。** base64 的 51 个文件中有 43 个通过宏定义函数（`BASE64_ENC_FUNCTION(arch)`）；解析器在这些地方报错，规划会注明这些单元的结果不完整。SIMD 内建函数目前还不会被标为风险。
- **不会导致崩溃的未定义行为。** `ispunct(1000)` 越过 glibc 的表读取并返回 1。任何移植版都不应该照搬这一点；这条用例是手动从 `cases.jsonl` 中删除的。目前还没有内置的方式把用例标记为未定义。
- **动态类型会带来额外代码。** `shellwords` 移植版为数字、nil、数组和哈希重新实现了 Ruby 的 `to_s` 和 `inspect`，因为 `shellescape` 什么都接受。`colorsys` 移植版需要 Python 的数值塔。带类型的移植版更短，但会改变某些调用方看到的行为；`diff` 会准确指出是哪些。
- **门面。** Java 和 C 的运行测试的是真实的 JDK 和 glibc 行为，PHP 的运行测试的是真实的 `XML_Util` 代码，但经过的都是为本次运行编写的门面，而不是某个库自己的 API。PHP 门面按 `XML_Util` 的 phpdoc 为参数加上原生类型，用字面量作为默认值来代替 `XML_Util` 的常量（`XML_UTIL_ENTITIES_XML` 是 `1`），并省去了 `$encoding` 参数，以及 `attributesToString` 的选项数组形式。
- **PHP 移植版的大小。** `gate` 的大小检查会统计单元下的每个 PHP 文件，这里是门面和整个 `XML/Util.php`（440 行）：381 行 Rust，0.9x。与移植版取代的七个方法加上门面（185 行）相比则是 2.1x，因为移植版重新实现了 PHP 的内置函数（针对 ISO-8859-1 的 `htmlentities` 和 `html_entity_decode`、`ksort` 的键比较、浮点数转字符串）。
- **JSON 无法承载的 PHP 值。** `array` 或未标注类型的参数中的 NaN、无穷大和 `-0.0`，到达移植版时是编解码器的 `{"$num": "NaN"}` 标记，而不是数字；移植版必须读取这个标记（`XML_Util` 移植版对属性值就是这样做的）。
- **没有 PHP 影子模块。** 原文件一旦加载，PHP 就无法重新定义函数，所以 `shadow` 会拒绝 PHP 单元；做法是用生成的 `php/<crate>.php` 代替原文件来 require。
- **C# 中的孤立代理项。** .NET 字符串可以含有孤立的 UTF-16 代理项（`ComputeStringSize("\ud800")` 是 4：编码器写出的是 U+FFFD）；Rust 的 `String` 则不行。C# 桥接层把这样的字符串作为 `{"$utf16": [...]}` 传递，而 `String` 参数会拒绝它，所以专门编写的两条含孤立代理项的用例会失败，并连同这一原因列在 `known-diffs.jsonl` 中。如果在传递途中把它们改成 U+FFFD，这两条会通过，但其他地方的差异都会被掩盖。

## 各语言如何运行

| | 录制 | Diff | 桥接层 | 影子运行 |
| --- | --- | --- | --- | --- |
| Go | 生成的驱动，作为独立模块构建，并用 `replace` 指向原实现 | 同一个驱动，运行在 cgo 包装层之上 | 使用二进制传输协议的类型化 cgo + 保持原 API 的包 | 保持原 API 的包，同时运行两者 |
| Ruby | 生成的驱动加载原来的文件 | 同一个驱动加载 magnus 扩展 | 定义相同模块的 magnus 扩展 | 在原实现之后 require 的文件：对两者都使用 `prepend` |
| Java | 与原来的源码一起编译的反射驱动 | 同一个驱动，与 JNI 包装类一起编译 | 使用二进制传输协议的类型化 JNI + 保持原静态方法的包装类 | `<Class>Shadow` 类 |
| Python | 进程内驱动导入原实现 | 同一个驱动导入 PyO3 包 | PyO3 | 保持原 API 的模块 |
| PHP | 生成的 `driver.php` 会 require 原来的文件（如果存在 `vendor/autoload.php`，则先加载它） | 同一个驱动 require 生成的包装层 | 基于 `ext-ffi` 的 JSON 分发器 + 一个在各自命名空间中用原来的参数重新声明这些函数的文件 | 无：`shadow` 会拒绝 PHP |
| C | 用 `cc -shared` 编译原实现，通过 ctypes 调用，每条用例一个 fork | 基于 Rust `cdylib` 的 ctypes | 与原函数同名的 `extern "C"` 函数及头文件 | 使用 `-D` 重命名的影子 `.c` 文件；crate 的 `shadow` 特性只导出 `rust_anything_` 开头的名称 |
| PowerShell | 生成的 `driver.ps1` 导入 `.psm1`（或以点源方式引入 `.ps1`），并把录制的参数按名称展开（splatting）来调用每个函数 | 同一个驱动以点源方式引入生成的包装层 | 基于 P/Invoke 的 JSON 分发器，在包装层加载时用 Reflection.Emit 声明 + 一个用原来的 `param()` 块重新声明每个函数的 `.ps1` | 无：`enable` 会在原文件末尾以点源方式引入包装层 |
| C# | 与项目源码一起编译的反射驱动（`dotnet build`） | 同一个驱动，与 P/Invoke 包装层一起编译 | 基于 C ABI 的 JSON 分发器 + 保持原静态方法的 `<namespace>.Rust` 类 | 目前还没有：C# 在编译时绑定调用；请调用 `.Rust` 类，或者用 `using` 为它们起别名 |
