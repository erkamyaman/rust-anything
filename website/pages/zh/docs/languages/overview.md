---
title: 可以移植到 Rust 的语言
description: TypeScript/JavaScript、Python、C、Go、Ruby、Java、Kotlin、PHP、C#、PowerShell 和 Swift 各自的单元、桥接层和录制器。
---

# 支持语言

rust-anything 可以为 TypeScript/JavaScript、Python、C、Go、Ruby、Java、Kotlin、PHP、C#、PowerShell 和 Swift 桥接单元并录制行为。

| 语言 | 单元 | 桥接层 | 录制与回放方式 |
| --- | --- | --- | --- |
| <img src="/langs/typescript.svg" width="16" height="16" alt=""> TypeScript | 文件夹或单个文件 | napi-rs 或 wasm-bindgen，配合生成的二进制传输协议；支持类和异步 | Node，直接运行 `.ts` 源码 |
| <img src="/langs/javascript.svg" width="16" height="16" alt=""> JavaScript | 文件夹或单个文件 | napi-rs 或 wasm-bindgen，配合生成的二进制传输协议；支持类和异步 | Node，直接运行 `.js` 源码 |
| <img src="/langs/python.svg" width="16" height="16" alt=""> Python | 包或模块 | PyO3（abi3），直接类型转换，类型化异常 | Python，导入原实现 |
| <img src="/langs/c.svg" width="16" height="16" alt=""> C | `.c` 文件 | 与原函数同名的 `extern "C"` 函数及头文件 | 将原实现编译为共享库，通过 ctypes 调用，每条用例一个 fork |
| <img src="/langs/go.svg" width="16" height="16" alt=""> Go | 包 | 类型化 cgo 调用与生成的二进制传输协议，放在保持原 API 的包中 | 生成的 Go 驱动，作为独立模块构建 |
| <img src="/langs/ruby.svg" width="16" height="16" alt=""> Ruby | 包含模块函数的文件或文件夹 | 挂载在原模块下的 magnus 扩展 | 生成的 Ruby 驱动 |
| <img src="/langs/java.svg" width="16" height="16" alt=""> Java | 包含 `public static` 方法的包 | 类型化 JNI 与生成的二进制传输协议，放在保持原方法的包装类中 | 生成的反射驱动 |
| <img src="/langs/kotlin.svg" width="16" height="16" alt=""> Kotlin | 由顶层函数和 `@JvmStatic` 方法组成的 Gradle 模块 | Java 桥接层：放在 Java 包装类中的类型化 JNI，调用编译后的 Kotlin 静态方法 | 生成的反射驱动，Kotlin 源码由 `kotlinc` 编译 |
| <img src="/langs/php.svg" width="16" height="16" alt=""> PHP | 文件或文件夹，内容为顶层函数，以及公共成员全部是静态方法的 `final` 类 | 基于 `ext-ffi` 的 JSON 分发器，位于一个文件中，它会用原来的参数重新声明这些函数和静态方法 | 生成的 PHP 驱动；整个应用使用 `app record`、`app replay` 和前门，适用于 CLI 与服务端（`php -S`） |
| <img src="/langs/powershell.svg" width="16" height="16" alt=""> PowerShell | 由带 `param()` 块的函数组成的 `.psm1` 模块或 `.ps1` 脚本（按 `Export-ModuleMember` 导出） | 基于 P/Invoke 的 JSON 分发器，加载时用 Reflection.Emit 声明，位于一个 `.ps1` 中，它会用原来的 `param()` 块重新声明每个函数 | 生成的 `pwsh` 驱动（PowerShell 7.4+） |
| <img src="/langs/csharp.svg" width="16" height="16" alt=""> C# | 包含 `public static` 方法的文件或文件夹 | 基于 P/Invoke 的 JSON 分发器，放在保持原方法的 `<namespace>.Rust` 类中 | 生成的反射驱动，由 `dotnet build` 与项目源码一起编译；整个应用使用 `app record`、`app replay` 和前门，适用于 CLI 与 ASP.NET 服务端（`dotnet <app>.dll`） |
| Swift | SwiftPM target 或文件夹中由顶层函数组成的文件 | 基于 C ABI 的 JSON 分发器，位于 `swift/<Crate>.swift`，它会连同参数标签、默认值和 `throws` 重新声明每个函数，并导入生成的 C module map | 生成的 `main.swift` 驱动，由 `swiftc` 与 target 的源码一起编译；触发 trap 的用例会录制为 trap |

除 C、PHP、C#、PowerShell 和 Swift 之外，其他语言都支持批处理类（`--batch`）：数据只跨边界一次并留在 Rust 中，每次调用都会在全部核心上处理所有数据。

语言会根据仓库自动检测（`go.mod`；`pom.xml`；`build.gradle`/`build.gradle.kts`；`.csproj`、`.sln`、`.slnx` 或 `Directory.Build.props`；`pyproject.toml`、`setup.py` 或 `setup.cfg`；`Gemfile`；`composer.json`；`package.json`；`Package.swift`；否则按最常见的源码文件判断）；有 `.kt` 源码而没有 `.java` 源码的 Gradle 模块视为 Kotlin，两者混用的模块仍视为 Java。`--lang` 可以覆盖检测结果。类型来自源码：TS 类型，Python 类型注解，C、Go、Java、Kotlin 和 C# 签名，Ruby YARD 标签，PHP 类型和 phpdoc。对于函数体中按数值使用的未标注参数，只有 Python 和 Ruby 会把它推断为数值（`f64`）。在 TS/JS 中，它采用 JSDoc 类型，或者可识别的默认值的类型（布尔值、数字、字符串或模板字面量；`function f(xs = [])` 仍为未知，所以是 `Option<serde_json::Value>`）；在 PHP 中，它采用 phpdoc 类型，没有 phpdoc 时采用默认值的类型（`/** @param float $n */ function f($n = 0)` 是 `f64`，而不是 `i64`）；如果这些都没有，就是 `serde_json::Value`。[类型](https://github.com/erkamyaman/rust-anything/blob/main/docs/types.md)列出了每种类型在移植版中会变成什么，以及哪些类型会让函数保留在原语言中。

Java 单元会与它所在源码树的其余部分一起编译，Kotlin 单元则用 `kotlinc` 编译。如果这些源码导入了源码树之外的类（该模块的库，或者另一个模块），请在运行 `record`、`diff` 和 `bench` 之前，把 `CLASSPATH` 设为项目构建时所用的 jar 和 class 文件夹；编译器和驱动都会使用它。使用 Gradle 时，可以从模块的编译 classpath 打印出来（`configurations.compileClasspath.asPath`，Android 上为 `<variant>CompileClasspath`）；使用 Maven 时，运行 `mvn dependency:build-classpath`。如果没有设置，`javac` 或 `kotlinc` 会因缺少类型而失败，错误信息会提示你设置它。

对于 Android，`rust-anything build <crate> --profile android` 会用 NDK 为 `arm64-v8a`、`armeabi-v7a` 和 `x86_64`（或你传入的 `--abi` 值）构建同一个 JNI 库，并安装到 `<crate>/jniLibs/<abi>/`；`--api` 设置 API 级别（最低 26，这是生成的 Java 运行时所要求的）。它根据 `ANDROID_NDK_HOME`/`ANDROID_NDK_ROOT` 或 SDK 找到 NDK，需要相应的 Rust target（`rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android`），以 16 KB 页对齐链接 64 位库，并检查每个 JNI 入口点都已导出。Gradle 默认在 `src/main/jniLibs` 中查找，所以请传入 `--jni-libs app/src/main/jniLibs`，或者把 `<crate>/jniLibs` 加入 `sourceSets.main.jniLibs.srcDirs`。`rust-anything record <crate> --profile android` 在已连接的设备上（adb）以 ART 运行原来的 Kotlin 单元，用 SDK 的 build-tools 中的 `d8` 把生成的驱动转换为 dex，再把结果取回，存为同样的 `cases.jsonl`；`diff <crate> --profile android` 则在为该设备的 ABI 构建的 `.so` 上回放它们。两者都需要 `adb`、一台设备、`kotlinc`，以及带有 build-tools 和 platform 的 SDK；连接了多台设备时，还需要 `--device <serial>`。这个 profile 覆盖的是逻辑单元：Activity/Compose/XML UI、生命周期和仅存在于 SDK 中的类都保留在 Kotlin 中。每次调用都要跨 JNI，所以热点循环请优先使用生成的批处理包装类。在主机上，`record` 和 `diff` 仍然使用桌面 JVM。

对于 PHP，`analyze` 能为 PHP 应用制定计划（Composer 包和 PSR-4 自动加载，松散比较、整数溢出变成浮点数等风险，以及 Composer 包到 crate 的映射），PHP CLI 或服务端也可以被录制、回放，并放到 Rust 前门之后。单元中参数为标量、字符串、列表和关联数组的顶层函数，以及公共成员全部是静态方法的 `final` 类的公共静态方法，都通过 PHP 的 FFI 扩展桥接（需要带 `ext-ffi` 的 `php`，CLI 默认启用）。`diff` 通过之后，在应用原来 require 原文件的地方，改为 require 生成的 `php/<crate>.php`（文件名是把 crate 名中的 `-` 写成 `_`，所以 `foo-rs` 对应 `php/foo_rs.php`），并让两个文件都留在原处：包装层会相对于自己所在的文件夹加载原生库，移动它就会加载失败。包装层会无条件地声明每个已桥接的函数或静态方法，没有 `function_exists` 判断，所以它是取代原文件，而不是与原文件并存。原文件中的其他内容不会一起带过来：桥接层保留在 PHP 中的类（例如含有实例方法、不是 final 类，或者默认值不受支持）、桥接层保留在 PHP 中的函数（例如带有 `callable` 或 `Closure` 参数），以及 `define('FEATURE_ENABLED', true)` 这样的顶层语句，都不在包装层中；而同时 require 两个文件，会重复声明已桥接的函数。请把这些内容放在一个仍会被 require 的文件中：crate 的 README、包装层的文件头和 `shadow` 的拒绝信息，都会指出保留下来的函数，以及应该把它们从哪些文件中移出来。每次调用都以 JSON 跨边界，约 1 µs，所以 `bench` 会显示小函数比在 PHP 中更慢；PHP 目前还不支持 `shadow`（[issue #200](https://github.com/erkamyaman/rust-anything/issues/200)）。

C# 的方式相同：`analyze` 会读取 `.csproj` 项目及其 NuGet 包（映射为 crate），把 `using` 指令解析到对应文件夹，并标出 C# 行为不同的地方（`decimal`、`dynamic`、LINQ 的延迟查询、`Task`、`lock`、反射）。C# CLI 或 ASP.NET 服务端可以被录制、回放，并放到 Rust 前门之后。单元中参数为标量、字符串、数组、列表、字典，以及 record 或普通类的公共静态方法，会通过 P/Invoke 桥接（录制和 diff 需要 PATH 中有 `dotnet`）。`diff` 通过之后，把生成的 `cs/` 包装层（一个以 crate 命名的文件：`foo-rs` 对应 `cs/FooRs.cs`）编译进项目，并让构建好的原生库与应用放在一起，然后调用 `<namespace>.Rust` 命名空间中生成的类（`Acme.Text.Slug.Slugify` 变为 `Acme.Text.Rust.Slug.Slugify`），或者用 `using` 为它们起别名。每次调用都以 JSON 跨边界，约 1-3 µs，所以 `bench` 会显示小方法比在 .NET 中更慢；C# 目前还不支持 `shadow`（[issue #200](https://github.com/erkamyaman/rust-anything/issues/200)）。

对于 PowerShell，`analyze` 会读取 `.psm1` 模块、`.ps1` 脚本和 `.psd1` 清单（`RequiredModules`），跟踪 `Import-Module`、`using module` 和点源（dot-source）引入的文件，并标出 PowerShell 行为不同的地方：隐式输出和数组展开，不区分大小写的 `-eq`、`-match` 和哈希表键，`$null`，以及隐式转换（`5 / 2` 是 2.5，`[int]2.5` 是 2）。单元中参数为 `[string]`、整数、`[double]`、`[bool]`/`[switch]`、数组、`[hashtable]` 或未标注类型的函数，会由生成的 `ps/<crate>.ps1` 通过 P/Invoke 桥接；filter、`begin`/`process` 块、管道输入、`[scriptblock]`、`[ref]` 和其他 .NET 类型会保留在 PowerShell 中，并注明原因。`diff` 通过之后，`rust-anything enable <crate>` 会在原文件末尾以点源方式引入包装层。每次调用都以 PowerShell 代码编码的 JSON 跨边界：在 Apple M4 上，几个标量约为 0.1 ms，数组和哈希表更多，所以只有每次调用的工作量超过这个开销的函数才会变快（`bench` 会测量你的函数）。工具中的 PowerShell 之所以慢，多半是因为每条命令都要启动一个新的 `pwsh` 或 `powershell.exe`（在同一台 M4 上，`pwsh -NoProfile -c 1` 需要 0.24 到 0.45 s），这是任何移植都解决不了的：请让一个 shell 保持打开，并把命令发给它（见[常见问题](/docs/project/faq)）。

对于 Swift，`analyze` 会读取 SwiftPM 包（`Package.swift` 及其 `.package(url:)` 依赖，映射为 crate），把 `import` 解析到包内的 target，把导入了 SwiftUI、UIKit 或 AppKit 的文件作为 UI 放在一边，并标出 Swift 行为不同的地方：`Int` 溢出、`!` 和越界下标会触发 trap，字符串按字素簇计数和比较，以及 `Double` 的文本形式。文件中的顶层函数，如果参数和返回值是 `String`、整数、`Double`/`Float`、`Bool`、可选值、数组和 `[String: T]`，包括带 `throws` 的，会通过 C module map 桥接（录制和 diff 需要 PATH 中有 `swiftc`；Xcode 或 Swift 5.9+ 工具链）。`diff` 通过之后，把生成的 `swift/<Crate>.swift`（`foo-rs` 对应 `swift/FooRs.swift`）编译进 target，代替原文件，并加上 `-I swift`（用于 `swift/<Crate>Native/` 中的 module map）和 `-L swift`（用于构建好的库）。保留在 Swift 中的函数（例如可变参数函数）不在包装层中：crate 的 README 和包装层的文件头会指出它，你需要先把它从原文件移到另一个留在 target 中的文件里。crate 以 `overflow-checks = true` 构建，所以在 Swift 会触发 trap 的地方，移植版的 `+` 会 panic，而包装层会把 Rust 的 panic 变成 `fatalError`：`diff` 是拿 trap 与 trap 比较。移植版的 `Err("Type: message")` 会作为带有该类型名和消息的 `<Crate>Error` 抛出，`diff` 会把两者都与原实现的错误比较。方法、扩展、闭包、`inout`、泛型、`async`、`Set` 和项目自己的类型会保留在 Swift 中；Swift 目前还不支持 `shadow`、`--batch` 和 `profile`（[issue #200](https://github.com/erkamyaman/rust-anything/issues/200)）。

## 各语言状态

| 语言 | 状态 | 真实运行或测试夹具 |
| --- | --- | --- |
| [TypeScript/JavaScript](/docs/languages/typescript) | 已验证 | json-server、Fuse.js、vercel/ms、x18n 的 `packages/core` |
| [Python](/docs/languages/python) | 已验证 | CPython 3.13 的 `colorsys.py`：2,400/2,400 |
| [Go (Golang)](/docs/languages/go) | 已验证 | Go 1.24 的 `path`：2,642/2,642 |
| [Ruby](/docs/languages/ruby) | 已验证 | Ruby 3.3 的 `shellwords.rb`：1,617/1,617 |
| [Java](/docs/languages/java) | 已验证 | 门面后的 JDK 21：4,492/4,492 |
| [C](/docs/languages/c) | 已验证 | 门面后的 glibc：去掉一条未定义行为用例后 1,859/1,859 |
| [Kotlin](/docs/languages/kotlin) | 已测试 | 一个 Gradle 单元的测试夹具 |
| [PHP](/docs/languages/php) | 已验证 | PEAR `XML_Util` 1.4.5：1,838/1,838，门禁通过 |
| [C#](/docs/languages/csharp) | 已验证 | Google.Protobuf 3.29.0 的 `CodedOutputStream.ComputeSize.cs`：2,941/2,941，门禁通过 |
| [PowerShell](/docs/languages/powershell) | 已测试 | 一个 `.psm1` 模块的测试夹具 |
| [Swift](/docs/languages/swift) | 已测试 | 一个 SwiftPM 单元的测试夹具 |

包含命令的完整表格见[项目状态](/docs/project/status)页面。
