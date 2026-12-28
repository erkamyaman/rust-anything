---
title: 把 Kotlin 移植到 Rust
description: 通过 Java 桥接层，把 Gradle 模块的顶层函数和 @JvmStatic 方法移植到 Rust，可用于桌面 JVM 或 Android。
---

# Kotlin

| | |
| --- | --- |
| 单元 | 由顶层函数和 `@JvmStatic` 方法组成的 Gradle 模块 |
| 桥接层 | Java 桥接层：放在 Java 包装类中的类型化 JNI，调用编译后的 Kotlin 静态方法 |
| 目前可用 | 单元桥接层，支持桌面 JVM 和 Android。由命令运行的整个应用，请使用 `app record` 和 `app replay`。 |
| 状态 | 已在一个 Gradle 单元的测试夹具上测试：`analyze`、语言检测、JNI 形式的导出项、桥接、录制和 diff；PATH 中需要有 `kotlinc`；CI 仅在 macOS 上运行 |

有 `.kt` 源码而没有 `.java` 源码的 Gradle 模块视为 Kotlin；两者混用的模块仍视为 Java，`--lang` 可以覆盖这一判断。类型来自 Kotlin 签名。桥接层就是 Java 的桥接层：`record` 和 `diff` 用 `kotlinc` 编译 Kotlin 源码，并通过生成的反射驱动调用它们；移植版则由 Java 包装类中的类型化 JNI 调用。批处理通过 `FnBatch(items)` 创建，也就是不带 `new` 调用生成的 Java 类；用完后需要关闭。

对于 Android，`rust-anything build <crate> --profile android` 会用 NDK 为 `arm64-v8a`、`armeabi-v7a` 和 `x86_64`（或你传入的 `--abi` 值）构建同一个 JNI 库，输出到 `<crate>/jniLibs/<abi>/`；`--api` 设置 API 级别（最低 26）。Gradle 默认在 `src/main/jniLibs` 中查找，所以请传入 `--jni-libs app/src/main/jniLibs`，或者把 `<crate>/jniLibs` 加入 `sourceSets.main.jniLibs.srcDirs`。`record --profile android` 在已连接的设备上以 ART 运行原来的 Kotlin 单元，`diff --profile android` 则在为该设备的 ABI 构建的 `.so` 上回放用例；两者都需要 `adb`、一台设备、`kotlinc`，以及带有 build-tools 和 platform 的 SDK。这个 profile 覆盖的是逻辑单元：Activity、Compose 或 XML UI、生命周期和仅存在于 SDK 中的类都保留在 Kotlin 中。在主机上，`record` 和 `diff` 仍然使用桌面 JVM。

## 额外的编译器选项

设置 `RUST_ANYTHING_KOTLINC_ARGS`，可以在编译原来的 Kotlin 源码时追加选项。只使用可信的选项。例如，`-Xjvm-default=all;-Xfriend-paths=C:\project files\build\classes` 会传入两个参数。请使用绝对路径。空格会留在各个参数内部，空项会被跳过，不支持 shell 引号。每个分号都会分隔参数，所以选项中不能出现字面的分号。

`kotlinc` 的命令行很长时，会改用参数文件。在 Windows 上，很长的 `java` 和 `javac` 命令也是如此。每一项都必须能写在一行内。Kotlin 编译器和 `javac` 以 UTF-8 读取这些文件。对于 Windows 上很长的 `java` 命令，请让项目和依赖使用 ASCII 路径，或者缩短 classpath，让启动器可以直接接收参数。

完整细节见 [`docs/languages.md`](https://github.com/erkamyaman/rust-anything/blob/main/docs/languages.md) 和[类型](https://github.com/erkamyaman/rust-anything/blob/main/docs/types.md#kotlin)。
