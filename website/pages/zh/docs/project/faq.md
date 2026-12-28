---
title: 常见问题
description: 它会自动重写我的代码吗？Rust 一定更快吗？浮点数能一致吗？常见问题解答。
---

# 常见问题

关于 rust-anything 的常见问题。返回 [README](/)。

## 常见问题

**它会自动重写我的代码吗？** 不会。它找出该迁移什么，生成桥接层，录制原实现的行为，并对照它校验 Rust。`port.rs` 中的 Rust 代码由你或你的智能体编写；由 `diff` 和 `gate` 判定它何时正确。

**除了输出，它也比较副作用吗？** 取决于你录制了什么。

对于单个单元（`record`、`diff`、`gate`），不比较。它们比较的是每次调用返回什么、抛出什么，以及在大多数语言中打印了什么。一个漏掉写文件、发请求或启动子进程的移植版，仍然会通过。在 TypeScript、JavaScript 和 Python 中，`gate` 会列出它在被移植的函数里找到的这类直接调用（`side effects`），并在结论中点名，方便你自己检查。它只看直接调用：另一个对象的方法、另一个文件或某个包做了什么，它看不到。在另外九种语言中，没有任何检查会去找这些调用，`gate` 也会说明这一点。

对于整个应用（`app record`、`app replay`），会比较：stdout、stderr、退出码、应用写出的文件和 HTTP 响应，始终都会比较。对外的 HTTP 调用（webhook、API）、邮件和数据库，在你要求时才比较：`app record --effects http,smtp` 会运行本地的模拟服务，并按顺序记录每条用例发给它们的内容；`--db-reset` 和 `--db-dump` 会在每条用例之前重置数据库，并在之后记录它的状态。回放也会比较这些内容，所以如果重写版返回同样的 JSON，却把一封邮件发了两次，或者写入了不同的行，这条用例就会失败。见[副作用](https://github.com/erkamyaman/rust-anything/blob/main/docs/whole-apps.md#side-effects-email-webhooks-and-databases)。

**Rust 代码出错时会怎样？** 它会作为调用方语言中的普通错误返回，绝不会让程序崩溃。移植版返回 `Result`，在语言允许的地方，`Err("TypeName: message")` 会抛出该类型：

| 语言 | `TypeName` 是什么 | 如何查找 | 找不到时 |
| --- | --- | --- | --- |
| Python | 带点号的类路径 | 导入该模块（`mypkg.errors.ParseError`） | `ValueError` |
| Ruby | 常量，或以 `::` 分隔的类路径 | 从 `Object` 开始沿 `::` 路径查找（`Errors::ParseError`） | `RuntimeError` |
| JavaScript | 内置错误的名称 | `globalThis`（`TypeError`、`RangeError` 等） | `Error` |
| Go | 不是类型：这个字符串就是 `error` 的值 | 无 | 无 |
| Java、Kotlin | 类名，可以带包名 | 先查 JDK 的包，再查它自己的包 | `RuntimeException` |
| C# | 完整的 .NET 类型名 | 所有已加载的程序集（`Acme.Errors.ParseError`，嵌套类型写作 `Acme.Parser+ParseException`） | `InvalidOperationException` |
| PHP | 以 `\` 分隔的类名 | `class_exists`，而且必须是 `Throwable` | `RuntimeException` |
| PowerShell | .NET 类型名 | `-as [type]`，而且必须是 `Exception` | `RuntimeException` |
| Swift | 一个名称，作为文本保留 | 不查找：始终作为 `<Crate>Error` 抛出（`foo-rs` 对应 `FooRsError`），名称放在 `typeName` 中，消息放在 `message` 中 | 无 |

对于错误，`diff` 比较的是它的**类型**：如果原实现在某条录制用例中抛出了 `Acme.Errors.ParseError`，移植版就需要返回 `Err("ParseError: ...")`；如果类型不同，或者在原实现抛出错误的地方返回了值，这条用例就会失败。**消息文本默认不比较**（消息里常常带有路径、行号或某个库的措辞），所以移植版在这里可能与原实现不同，而 `diff` 不会发现；调用方会读取的消息，请手动检查。`record --messages` 会开启这项比较，之后的每次 `diff` 和 `gate` 都会沿用。**Go 和 Swift 始终比较消息**：Go 的 `error` 值是一个字符串，当一次调用返回错误时，对 Go 比较的是它的消息、调用之后的状态（参数和打印的内容）以及录制下来的 sentinel 名称，不比较其他返回值（录制时没有 `post` 的用例不比较调用之后的状态）；没有返回错误的调用则比较每一个值。Swift 会比较消息，除非类型是 trap；录制的 trap 与 Rust 的 panic 或返回的错误都算一致。所以在这两种语言中，消息不同就会失败，加不加 `--messages` 都一样。Python 有一个例外，只存在于标量比较中：如果原实现抛出了任意错误，那么一个不同的错误只要消息以 `TypeError: argument '` 开头，就会被接受（这只是检查前缀，并不检查是什么拒绝了参数）。批处理检查比较类型时没有这个例外。常见的原因是孤立代理项：原实现打印它时会抛出 `UnicodeEncodeError`，而 Rust 会拒绝这个参数（不过，只读取长度的调用不会抛出错误，所以两者在那里可能一致）。即便如此，如果 Rust 代码还是 panic 了，桥接层会在边界处捕获它，并返回一个错误（“Rust panic: ...”），而 panic 永远不会算作原实现的错误。Swift crate 是例外：在那里，panic 就是一次 trap，它与录制的 trap 一致（而且只与 trap 一致），见 DECISIONS M14。如果移植版在原实现抛出错误的地方使用了 `unwrap`、`expect` 或 `panic!`，`gate` 会判为失败，并且要求每个会有意失败的函数都有一条录制的失败用例。

**我的应用的 API 会变吗？** 不会。调用方导入的是相同的函数（或者影子模块，它同时运行两者，并在你建立信心期间返回原实现的结果）。

**Rust 一定更快吗？** 不一定，rust-anything 也会如实告诉你。每条数据调用一次的小函数，在 Rust 里往往更慢，因为每次调用都要跨过桥接层；V8、JVM 和 Go 运行这类函数只需纳秒级时间。`profile` 会找到包在它外层的循环，`--batch` 把整个循环迁过去，`bench` 则在上线之前给出结论。已经由 numba、Cython 或 JAX 编译的代码同样以机器码运行：`profile` 和 `analyze` 会把它标出来，因为移植它几乎换不来提速。

**能不能把我所有的工具都交给它，一次全变成 Rust？** 不能一步到位。`go` 只迁移你所运行的命令中最花时间的那一个函数，然后就停下；要迁移下一个，请再运行一次。整个应用则在前门之后逐块迁移（[迁移整个应用](/docs/whole-apps/overview)），每一块在启用之前都要对照录制结果校验。录制无法检查的东西，不会被重写。

**它能让运行 shell 命令（PowerShell、bash）的工具变快吗？** 通常不能，而且原因很少出在语言上。如果工具为每条命令都启动一次 `powershell.exe` 或 `bash`，时间就花在启动进程上，往往比命令本身还长，同样的命令换成 Rust，还是要等这次启动。请让一个 shell 保持打开并把命令发给它，或者把多条命令合并成一次调用，或者在代码中直接调用命令所包装的 API（文件系统、注册表、HTTP）。在 Apple M4 上，`pwsh -NoProfile -c 1` 需要 0.24 到 0.45 s，比它要运行的大多数命令都长。Shell 脚本（bash）不在支持的语言之列。PowerShell 模块和脚本则在其中：它们的函数可以像其他单元一样桥接、录制和启用，但只有自身逻辑就很慢的函数才划算，因为每次调用 Rust，PowerShell 一侧的编码都要花大约 0.1 ms 或更多。`profile` 目前还不能运行 PowerShell 工作负载，但对于 Node 和 Python 工作负载，它已经会按调用位置报告等待子进程所花的时间（[issue #208](https://github.com/erkamyaman/rust-anything/issues/208)）。这段等待包括启动和子进程自己的工作，它不会把两者分开。这些调用周围的代码（Electron 主进程、Node 或 Python 的工具运行器）可以照常移植。

**我的代码偏数值计算，浮点数能完全一致吗？** 往往不能：运算顺序、乘加融合（FMA）和数学库在不同编译器之间都不同。请用 `--float-tolerance 1e-9` 录制（`record` 或 `app record`），浮点数相差在较大值的这一比例之内即视为一致（小于 1 时按绝对误差）。整数、文本和结构仍然必须完全一致。应用写出的原始浮点数文件（numpy `tofile`、`.f32` 导出文件），只要你指明，也会逐个值比较：`app record --float-file out.f32=f32le`（或 `f64le`）。

**我只有 APK、JAR 或 .exe（甚至是 Windows 本身），它能移植吗？** 不能。它移植的是源码：它解析函数，录制每个函数的行为，并对照运行中的原实现校验 Rust。编译后的应用没有这些可用的东西，`analyze` 也会直接说明。根据二进制文件的可见行为编写一个全新的 Rust 应用，是另一类项目。

**久经考验的 C 代码应该移植吗？** 往往不该，`analyze` 会告诉你具体是哪些地方。操作硬件寄存器、依赖编译器的类型大小或内存布局，或者使用内联汇编的 C 代码（`volatile`、位域、紧凑结构体、`__asm__`、强制转换为地址的整数）会被标记为 “keep in C”（留在 C 中）：在你的机器上录制的结果，证明不了目标平台上的任何事情，而稳定的驱动或固件代码从重写中得不到多少好处。适合迁移的，是它周围可移植的逻辑（解析、协议、数据处理）。

**它能移植我的 Electron 应用吗？** 逻辑可以；窗口仍然是网页。`analyze --whole-app` 会识别出 Electron，并规划把主进程逐块迁移，渲染进程则保持原样。把 UI 迁到 Tauri（同一套 Web UI 跑在 Rust 后端上）是单独的一步，等逻辑变成 Rust 之后再做。

**它能移植我的 Laravel 应用吗？** 它会规划这次迁移并加以校验，但不会替你编写 Laravel Rust 代码。`analyze --whole-app` 会在 `composer.json` 中看到 `laravel/framework`，并建议使用 [Laravel Rust](https://laravel.com/rust)（`laravel-rust` crate，测试版），它基于 axum，让路由、中间件、模型、验证、任务和邮件保持 Laravel 的形式。请先录制 PHP 应用的每条路由（`app record --http`），这样，Rust 应用提供的每条路由都能对照原实现校验。请固定到确切的 0.x 版本：在 1.0 之前，API 可能会变。

**C#、Kotlin 或 Swift 呢？** C# 已验证：支持由 `public static` 方法组成的单元（通过 P/Invoke），也支持整个应用。Kotlin 经过测试：支持由顶层函数和 `@JvmStatic` 方法组成的 Gradle 模块（以及 Android JNI；见[支持语言](/docs/languages/overview)）。Swift 经过测试：支持由 SwiftPM 顶层函数组成的单元（在 macOS arm64 上，`analyze`、`bridge`、`record`、`build`、`diff` 和 `gate` 通过 C ABI 的 module map 运行；方法、扩展、闭包、`inout`、泛型、`async`、`Set` 和项目自己的类型会留在 Swift 中，不捕获打印的输出，不支持 `shadow`、`--batch` 或 `profile`，并且 `PATH` 中需要有 `swiftc`），也支持整个应用（`app record`/`app replay`）。对其他尚不支持的语言（例如 C++、Dart、CUDA 或汇编）的请求，在 issue 中跟踪。

**移植出来的 Rust 会不会比原实现大很多？** 不应该。`gate` 会比较移植版与原实现的行数，超过 3 倍（另加 50 行用于导入和签名）就会失败：这通常意味着在手写某个 crate 已经提供的功能，或者在逐个应付各种情况。`analyze` 会列出应该使用的 crate。

**移植版经过形式化验证吗？Anneal 又是怎么回事？** 没有，两者回答的是不同的问题。Rust Anything 用录制用例、留出的输入（held-out）和 `gate` 的各项检查，校验移植版与原程序是否一致；对于它从未运行过的输入，它什么也证明不了。[Anneal](https://github.com/google/anneal) 则对照你用 Lean 4 编写的规范证明 Rust 代码，例如证明某个 `unsafe` 块没有未定义行为。保留了 `unsafe` 的移植版可以两者都用：如果安装了 Anneal（x86-64 Linux，alpha 版），并且 crate 中有 `anneal/request.json`，`gate` 就会运行它，并打印一行 `anneal`；这一行只是警告，除非 `gate-settings.json` 设置了 `"anneal": "require"`。见[门禁](https://github.com/erkamyaman/rust-anything/blob/main/docs/how-it-works.md#what-gate-refuses-to-count)。

**逐块移植会不会把 Rust 锁死在旧应用的设计里？** 只在两者并行运行期间才会。录制结果检查的是应用边界上的行为（CLI 的输出、服务端的响应、模块导出的函数），而不是内部实现。在单元仍需跨越桥接层时，请沿用旧的结构；一旦 `app lift` 移除了到原实现的回退，你就可以自由重构 Rust 代码，`app replay` 依然会检查行为。也不会有任何东西反过来调用原实现：前门把原实现作为独立进程运行（或把 HTTP 请求转发给它），桥接的单元由原实现调用，绝不会反过来，回调函数也始终留在源语言中。

**我的代码会离开我的机器吗？** 不会：rust-anything 在本地运行，不会把你的任何代码发送到任何地方。Cargo 会照常下载 crate；你的智能体发送的内容，它的模型提供商能够看到，并按该提供商自己的政策处理。

**需要安装什么？** Rust，你要移植的语言的运行时，再加上几样只有部分语言才需要的东西；`rust-anything doctor` 会列出它们，并给出每一项的安装命令：

| 组件 | 用途 |
| --- | --- |
| Ruby 3.0+（不是 macOS 自带的 2.6）、Java 17+ | Ruby 和 Java 的桥接层；magnus 和 JNI 在更旧的版本上无法构建 |
| `kotlinc` | Kotlin 单元，以及在本机 JVM 上运行 `record`/`diff` |
| Android NDK、`adb`、`d8`、`kotlinc` 和三个 Rust Android target | `build`/`record`/`diff --profile android` |
| `wasm32-unknown-unknown` 和对应版本的 `wasm-bindgen` CLI | `bridge --kind wasm`，以及 wasm 演示 |
| 允许在 `NODE_OPTIONS` 中使用 `--cpu-prof` 的 Node（22.23 和 24 允许，22.14 不允许） | 通过 `npx` 或 `npm run` 运行 `profile`（其他一切用 22.6+ 就能运行，包括 `profile -- node ...`） |
| PHP 8+ 和 FFI 扩展（`ext-ffi`） | PHP 单元（record、diff 和生成的 `php/` 包装层），以及迁移整个 PHP 应用 |
| .NET SDK（`dotnet`） | C# 单元（record、diff 和生成的 `cs/` 包装层），以及迁移整个 C# 应用 |
| PowerShell 7.4+（`pwsh`） | PowerShell 单元（record、diff 和生成的 `pwsh` 驱动） |
| Swift 5.9+（`swiftc`） | Swift 单元（record、diff 和生成的 `swift/` 包装层） |

缺少某个可选的运行时，只会跳过它的测试，不会让测试失败；设置 `RUST_ANYTHING_REQUIRE` 则会让它们失败。见[安装](/docs/introduction/install)。

**有条命令因为运行太久被停止了。是哪个限制？** 主要的限制由下面几个环境变量设置，时间以秒为单位（必须是大于零的数字；其他任何值都会被忽略，并使用默认值）：

- `RUST_ANYTHING_COMMAND_TIMEOUT` 限制 rust-anything 替你运行的每条命令：你的测试运行器、构建，以及快速的辅助命令。测试和构建默认是 30 分钟，快速命令默认是 60 秒。命令超过限制时会被停止，错误信息会给出这个变量的名称。处于 watch 模式的测试运行器永远不会结束，所以请只运行一次（例如 `vitest run`），而不是调高限制。
- `RUST_ANYTHING_CASE_TIMEOUT` 限制原实现运行单条录制用例的时间，默认 10 秒。如果某个输入让原实现陷入死循环或不停地分配内存，它会被停止，不进入录制结果，其他输入照常继续；输出会列出被排除的输入。
- `RUST_ANYTHING_CASE_MAX_BYTES` 限制驱动为一个输入记录的那一行的大小（在 `record` 加上输入来源之前）：默认 64 MiB（Python）。结果超过它的输入，例如宽度为 `2147483647`，会被排除并列为已丢弃（dropped），所以 `record` 会失败，除非用 `--allow-dropped` 接受。遇到这样的输入之后，驱动会结束，`record` 会用一个新的驱动继续，新驱动只重新运行已经录制的输入，与超时之后一样。

另外，`RUST_ANYTHING_SEARCH_TIME` 限制 `record` 花多长时间去寻找能走到原实现中罕见条件的输入（TS/JS 和 Python）：默认 20 秒，设为 0 则关闭。见[输入和取值](https://github.com/erkamyaman/rust-anything/blob/main/docs/inputs.md#inputs-for-conditions-no-input-reached)。

```sh
RUST_ANYTHING_COMMAND_TIMEOUT=3600 rust-anything gate        # 给较慢的测试套件一个小时
RUST_ANYTHING_CASE_TIMEOUT=60 rust-anything record           # 给较慢的用例每条 60 秒
```

**遇到问题了。** 请提交 issue，附上命令、它的输出以及你的平台信息。
