---
title: 启用与停用
description: 用 enable 和 disable 让移植版接入或退出应用，所有应急开关集中在一处，以及所有移植版共用的构建缓存。
---

# 启用与停用

对于 C、PHP、C# 和 Swift，`enable` 会说明如何手动切换：C 在链接时切换，其他几种通过生成的包装层切换。

所有切换方式都在这里：

| 对象 | 启用 | 停用 |
| --- | --- | --- |
| 原地切换的 TS/JS、Python 或 PowerShell 单元 | `rust-anything enable <crate>`：在每个原文件中加入一个带标记的代码块，把已移植的函数重新绑定到 Rust 模块，这样所有调用方都会用上 Rust，导入语句不用改。只要还有录制用例不一致，它就会拒绝；这个移植版最近一次 `gate` 在 `behavior`、`batch`、`canary` 或 `held-out` 上失败时，它也会拒绝（`--force` 可以越过这两项；使用 `--only` 或 `--partial` 时，失败的门禁只作为提示）；`go` 只在 diff 和 gate 都通过之后才运行它 | `rust-anything disable <crate>`：只删除 `enable` 加入的那些行，文件会逐字节恢复原样。如果代码块被改过或缺少标记行，它会拒绝，并指出是哪一行 |
| 同一个单元，只针对一次运行 | （启用之后，默认就是开启状态） | `RUST_ANYTHING_UNIT_<NAME>=original`（`<NAME>` 是去掉 `-rs` 的 crate 名，转为大写，`-` 和其他任何既非字母也非数字的字符都写成 `_`：`dedupe-rs` 对应 `RUST_ANYTHING_UNIT_DEDUPE`，`fast-slug-rs` 对应 `RUST_ANYTHING_UNIT_FAST_SLUG`），或者用 `RUST_ANYTHING_MODE=old` 停用所有单元 |
| 有影子模块的单元（TS、Python、Go、Ruby、Java、Kotlin） | 在应用原本导入原实现的地方导入它（Java 和 Kotlin：改为调用生成的 `<Class>Shadow` 类）；`RUST_ANYTHING_MODE=new` 只运行 Rust（Java 和 Kotlin：`-Drust-anything.mode=new`） | `RUST_ANYTHING_MODE=old`（Java 和 Kotlin：`-Drust-anything.mode=old`）；默认值 `shadow` 返回原实现的结果，并与 Rust 的结果比较 |
| C 单元，只运行 Rust | 构建 crate 时不加 `--features shadow`（`cargo build --release`），因为影子构建只导出以 `rust_anything_` 开头的名称；然后链接 `target/release/lib<lib>.a`（或 `.so`），代替 C 目标文件（`<lib>` 是把 `-` 写成 `_` 的 crate 名：`dedupe-rs` 对应 `libdedupe_rs.a`） | 重新链接 C 目标文件 |
| C 影子 | 用 `shadow/flags.txt` 中的 `-D` 参数编译原实现，用 `--features shadow` 构建 crate，再链接影子和库：它没有开关，始终同时运行两者，并返回原实现的结果 | 不带 `-D` 参数重新构建原实现，并从构建中去掉生成的 `shadow/<stem>_shadow.c` |
| 接入前门的单元（`app wire`） | 已接入的单元由 Rust 应答 | `RUST_ANYTHING_UNIT_<NAME>=original` 把该单元的命令交给原实现 |
| 已安装的包（`package`） | 对应平台的二进制文件 | `RUST_ANYTHING_MODE=old` 运行它所依赖的原实现 |

`enable` 写入的代码块用相对于源文件的路径指向 crate，所以其中没有你机器上的任何路径。当模块无法加载，或者（对于 TS/JS 和 Python）缺少某个已启用的函数时，整个单元会回退到原实现（设置了 `RUST_ANYTHING_MODE=new` 时则会报错）。只要代码块还在，在原实现中修改这些函数就不会生效：请同时修改移植版，或者先 `disable` 这个单元。`map --check` 会指出原实现何时发生了变化。6.3 或更早版本写入的代码块不会检查缺失的函数；再运行一次 `enable` 就会替换它。`record`、`diff`、`bench` 和 `fuzz` 在原实现一侧会把该单元的开关设为 `original`，所以已启用的单元仍然是对照原实现来测量的。

在 CommonJS 文件中，代码块重新绑定的是导出项所指向的本地函数（`function slug() {..}` 配合 `module.exports = slug`）。自身没有名称的导出项，例如 `module.exports = function (..) {..}`，无法重新绑定：`enable` 会把它留在原实现中并说明原因；如果没有任何内容可以切换，它会拒绝。请先给函数命名，或者改为导入 `shadow` 模块。

每次切换都会记入日志。`enable`、`disable`、`app wire`、`app lift` 和 `go`（当它启用某个单元时）都会向 `rust/audit.jsonl` 追加一行，每次 `gate` 也是如此，无论通过还是失败：UTC 时间、命令、单元和 crate、切换的函数、gate 的检查数和用例数、rust-anything 版本，以及仓库的 commit。`enable --force` 会标记为 `"forced": true`（在 `rust-anything log` 中是 FORCED），并附上它越过的最近一次 diff。这个文件只会追加，不含用户名、邮箱或绝对路径，应当和移植版一起提交。`rust-anything log <repo>` 会打印它（`--json` 输出各条记录），`map` 会显示每个移植版最近一次切换。

## 共用一个构建缓存

移植版和桥接层都构建到同一个 cargo target 文件夹：设置了 `CARGO_TARGET_DIR` 就用它，否则用缓存文件夹中的 `rust-anything/target`（macOS 上是 `~/Library/Caches`，Linux 上是 `$XDG_CACHE_HOME` 或 `~/.cache`，Windows 上是 `%LOCALAPPDATA%`）。napi-rs、PyO3、serde 等依赖只编译一次，供所有 crate 共用，而不是每个 crate 各编译一次。`rust-anything clean` 会删除这个文件夹（`--dry-run` 打印它的大小；由 `CARGO_TARGET_DIR` 指定的文件夹需要 `--force`，因为其他项目可能也在那里构建）。`--json` 给出同样的结果：`removed`，只测量大小时的 `dry_run`，以及当文件夹由 `CARGO_TARGET_DIR` 指定而没有传入 `--force` 时的 `next`（`rust-anything clean --force`）。

Cargo 只用包名来命名 crate 的库，所以两个同名的 crate 在共用的文件夹里会互相覆盖对方的库（见 `docs/pitfalls.md`）。在那里，每个包名和每个库名（`foo-rs` 和 `foo_rs` 都会构建出 `libfoo_rs`）都只归一个 crate 文件夹所有（`owners.json`，在 `owners.lock` 的保护下写入）；另一个包名或库名相同的 crate 会照旧在自己的 `target/` 中构建，等第一个文件夹不在了，它就能重新用上这个名称。如果 crate 的某个路径依赖位于它自己的文件夹内，它也会在自己的 `target/` 中构建，因为 cargo 会让布局相同的 crate 共用该依赖的构建结果。每个 crate 的库都会复制到它自己的 `target/release`，所有加载器都从那里读取，而且只复制它的 `crate-type` 会构建的那几种。前门（`rust/app`）保留自己的 `target/`，因为每个应用的二进制文件都会是同一个名称。`rust-anything clean` 会在持有 owners 锁的情况下清空共用文件夹，并保留 `owners.json` 和 `owners.lock`，所以当时正在进行的构建不会丢掉自己的名称。
