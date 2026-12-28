---
title: 桥接层
description: bridge 为一个单元搭建 Rust crate，生成绑定代码和包装层，让调用方继续使用原有 API。
---

# 桥接层

```sh
rust-anything bridge <repo> <unit-id>          # crate 位于 <repo>/rust/<name>；从不覆盖
rust-anything refresh <crate>                  # 修改 port.rs 中的签名之后运行
```

`bridge` 会创建一个 crate，其中包含绑定代码（`lib.rs`，以及源语言加载的包装层）和待移植的桩函数（`port.rs`）。你只需要在 `src/port.rs` 中编写移植代码；`src/lib.rs` 和各种包装层都是生成的，`refresh` 会根据 `port.rs` 中的签名重新生成它们，并加入新的批处理类。它从不改动 `port.rs`。

选项：

- `--batch fn:param` 会添加一个把大量 `param` 值留在 Rust 中的类。见[批处理](/docs/concepts/batches)。
- `--as-json T` 把应用只用来装数据的类型参数（`paginate<T>(items: T[])` 中的 `T`）作为 JSON 值桥接。
- `--keep "name: reason"` 把更多导出项保留在源语言中，例如依赖 `Intl` 数据的代码。
- `--kind` 覆盖规划所选的桥接层（TypeScript 可选 napi-rs 或 wasm）。

## 哪些内容留在原实现中

对于 TS/JS 或 Python 原实现，`bridge` 会列出它没有纳入的每一个导出项，所以新模块中不会有任何东西悄悄缺失：

- `kept`：它无法移植的函数和类，例如 `exports.cached = memo(fn)`，并附上行号和原因。它们继续由原实现提供。
- `left_out`：常量。
- 未知：任何读取器都无法列举的地方，例如 `exports[key] = ..`，或对某个包的 `export * from`。

常见的 CommonJS 形式也能读取：`module.exports = name`，赋值给 `module.exports` 或 `exports.name` 的函数，`module.exports = { .. }` 中的函数，以及设置在导出函数上的属性（`which.sync = whichSync`）。`package` 会列出安装后的包里不会有的导出项。

## 各语言的桥接层

| 语言 | 桥接层 |
| --- | --- |
| TypeScript/JavaScript | napi-rs 或 wasm-bindgen，配合生成的二进制传输协议；支持类和异步 |
| Python | PyO3（abi3），直接类型转换，类型化异常 |
| C | 与原函数同名的 `extern "C"` 函数及头文件 |
| Go | 类型化 cgo 调用与生成的二进制传输协议，放在保持原 API 的包中 |
| Ruby | 挂载在原模块下的 magnus 扩展 |
| Java | 类型化 JNI 与生成的二进制传输协议，放在保持原方法的包装类中 |
| [Kotlin](/docs/languages/kotlin) | Java 桥接层：Java 包装类中的类型化 JNI，调用编译后的 Kotlin 静态方法 |
| [PHP](/docs/languages/php) | 基于 `ext-ffi` 的 JSON 分发器 |
| [C#](/docs/languages/csharp) | 基于 P/Invoke 的 JSON 分发器 |
| [PowerShell](/docs/languages/powershell) | 基于 P/Invoke 的 JSON 分发器，位于一个重新声明每个函数的 `.ps1` 中 |
| [Swift](/docs/languages/swift) | 基于 C ABI 的 JSON 分发器，位于一个 `.swift` 包装层中，附带生成的 C module map |

每种语言验证过哪些内容，见[状态表](https://github.com/erkamyaman/rust-anything/blob/main/docs/STATUS.md)。

## bridge 如何做决定

- 无法跨越桥接层的导出项会留在源语言中，并注明原因，影子模块会重新导出原实现的版本。对于 TS，这包括：接收或返回函数的函数、生成器和迭代器、`instanceof` 检查、泛型（如果应用只用某个泛型来装数据，`--as-json T` 可以桥接它），以及类型中（沿着导入、重新导出和 `extends` 追踪）含有函数的值。`--keep "name: reason"` 可以保留更多内容，例如依赖 `Intl` 数据的代码。
- TS/JS 或 Python 原实现的任何导出项都不会悄悄消失。`bridge` 会把它读到的内容与 `obligations` 的导出列表比较：它无法移植的函数或类（`exports.cached = memo(fn)`、CommonJS 类、重新导出）会留在原实现中并注明原因；常量会在一条说明中列出（MCP 结果中的 `left_out`）；它无法列举的地方（`exports[key] = ..`、对某个包的 `export * from`）会报告为未知。如果清单（manifest）没有提到某个导出项，`gate` 会加一条说明，而不会判为失败；`package` 则会指出安装后的包里不会有什么。对于文件夹单元，`gate` 和 `package` 只读取清单中列出的文件。对于其他语言，`bridge` 会说明它的列表漏掉了哪些导出项。
- 能读取以下形式的 CommonJS 导出：`module.exports = name`、`= function (..) {..}`、`= (..) => ..` 和 `= { a, b: c, d() {..} }`，`module.exports.name = ..`、`exports.name = ..`、`exports["name"] = ..`、`exports = module.exports = ..`，以及在最终成为 `module.exports` 的函数或对象上设置的属性（`which.sync = whichSync`）。如果模块本身就是一个函数，它就是名为 `default` 的导出项，生成的 `index.cjs` 就是这个函数，其他导出项则是它的属性。使用 `this` 的 CommonJS 函数会留在 JS 中。
- TS 类型会映射为 Rust 类型，类型别名沿着导入解析，参数类型根据默认值推断；结构化的值通过生成的二进制传输协议跨越边界（只有这种协议描述不了的结构才回退到 JSON）。协议值中的 `Date` 以它的时间值传递，移植版看到的标记与走 JSON 路径时相同；BigInt、`Map`、`Set`、字节数组、`getTime` 或 `toISOString` 被替换过的 `Date`，以及形状像标记的普通对象，在两个方向上都以带标记的 JSON 文本传递。
- JSON 无法表达 `undefined`、NaN、Infinity、-0 或孤立代理项：结构化的值会携带标记（`{"$undefined": true}`、`{"$num": "NaN"}`、`{"$utf16": [...]}`），由生成的 `index.cjs` 负责转换，辅助函数位于 crate 的 `js.rs` 中。

`record` 按原样运行 TS 源码：Node 的 resolve 钩子会处理打包工具风格的导入（`./errors` 解析为 `./errors.ts`），仓库没有安装 npm 包时，可以用 `--resolve-from` 提供，需要转换的 TS（枚举、参数属性）会用 `--experimental-transform-types` 重试。
