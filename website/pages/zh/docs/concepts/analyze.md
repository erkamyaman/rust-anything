---
title: 性能分析与规划
description: 用 profile 找出时间花在哪里，再用 analyze 规划单元、移植顺序、风险和 crate。
---

# 性能分析与规划

## Profile：找出值得迁移的部分

当目标是速度时，先测量，再做任何选择：

```sh
rust-anything profile <repo> -- node bench.mjs      # 或：python3 bench.py、ruby bench.rb、
                                                    #     java -cp out Main、go test -run X -bench . ./pkg
```

`profile` 在对应语言的性能分析器（node、cProfile、`go test` pprof、JFR、Ruby tracer）下运行真实工作负载，按包含子调用的时间列出热点函数、它们的调用方，以及哪些循环适合批处理。它可以运行 TS/JS、Python、Go、Java 和 Ruby 的工作负载；Go 只能通过 `go test` 做性能分析。对于其他语言，它会停下来，并指出应该改用哪个分析器：C 在 macOS 上用 Instruments 的 Time Profiler，在 Linux 上用 `perf record -g`；Kotlin 用 JFR（`jfr print --stack-depth 256`）；PHP 用 SPX 或 Xdebug 的分析器；C# 用 `dotnet-trace`；PowerShell 用 `Measure-Command`（先单独测一次 `pwsh` 的启动时间：如果工具为每条命令都启动一个 shell，慢的就是启动）；Swift 用 Instruments 的 Time Profiler（在 Linux 上用 `perf record -g`）。

- 每条数据调用一次的小函数，**不**值得单独移植：调用一次 Rust 的开销比它本身的工作还大，而 V8、JVM 和 Go 只需纳秒级时间就能运行它。请把它和它的调用方一起移植，或者[批处理](/docs/concepts/batches)。建议行会指出该选哪一种，并给出确切的命令。
- 已经编译过的代码（numba `@njit`、Cython、`@jax.jit`）以机器码运行：Rust 移植版几乎换不来提速。`profile` 会把它列在 “Already compiled”（已经编译过）之下。

## Analyze：规划移植

```sh
rust-anything analyze <repo> -o plan.md        # 给人看
rust-anything analyze <repo> --json            # 给智能体：schema rust-anything/analyze@1
rust-anything analyze <repo> --sarif           # 用于 code scanning 的迁移提示
rust-anything analyze <repo> --whole-app       # 另外包括入口点、应用形态、依赖和决策项
```

`analyze` 会列出单元、移植顺序、带 `file:line` 的风险、每个单元的桥接层、每个依赖与 crate 的匹配程度，以及 `start_here`：最适合先移植的单元。`--whole-app` 还会加上应用形态（CLI、服务端或程序库）和入口点、每个依赖（导入的或声明的）及其对应的 crate、迁移块（相互导入的单元一起迁移），以及带推荐答案的编号决策项。见[迁移整个应用](/docs/whole-apps/overview)。

唯一的副作用是写日志的函数仍然会移植，它所在单元的说明（`--json` 中的 `notes`，MCP 的 `analyze` 结果和 `bridge` 的说明中也有）会点名提醒。通过 `logging` 写日志的 Python 函数（`logging.info(...)` 和其他级别的调用，或者由 `logging.getLogger(...)` 得到的 logger，包括模块级的 `logger = logging.getLogger(__name__)`）会得到这样一条说明：“`parse_config` logs through `logging`: the port's log lines won't reach Python's logging handlers unless you forward them.”（`parse_config` 通过 `logging` 写日志：除非你转发，否则移植版的日志不会到达 Python 的 logging handler。）Python 的 `warnings.warn(...)` 会得到更强的说明，因为以 `-W error` 运行的项目（或者把警告过滤器设为 `"error"` 的项目）会把这个警告变成异常。TS/JS 的 `process.emitWarning(...)` 也会得到同类的说明：`process.on('warning')` 的监听器永远看不到移植版的调用，而在 `--throw-deprecation` 下，`DeprecationWarning` 会作为未捕获的异常抛出。如果这样的函数还做了录制看不到的其他事情（打印到标准错误、`console.warn`、读取环境变量、全局状态），它仍然和以前一样留在原实现中。

### 把迁移提示发布到 code scanning

`analyze --sarif` 把抽样得到的风险位置导出为 SARIF 2.1.0。每条结果都是规划移植时用的提示（note），不是缺陷。报告包含相对于仓库的位置和风险数量，但不包含源码片段或录制的值。在 Git 工作树之外，或者没有安装 Git 时，位置会相对于被分析的文件夹，并且不给出警告。如果有 Git，但它无法确定这个文件夹在仓库中的位置，`analyze` 会给出警告，并使用相对于被分析文件夹的位置。`--sarif` 不能与 `--json` 或 `--whole-app` 一起使用。

如果有不止一个工具上传 SARIF 结果，请保留 category：

```yaml
permissions:
  actions: read
  contents: read
  security-events: write
steps:
- uses: actions/checkout@v4
- run: npm install -g rust-anything
- name: Export Rust migration advisories
  run: rust-anything analyze . --sarif --out rust-anything.sarif
- name: Upload Rust migration advisories
  uses: github/codeql-action/upload-sarif@v4
  with:
    sarif_file: rust-anything.sarif
    category: rust-anything-analyze
```

- 包（`package.json`）和源文件；跳过 `node_modules`、构建产物、测试夹具、playground 和工具配置。Vue/Svelte/Astro 的 `<script>` 块会被解析，以提取其中的导入。
- **范围**：规划涵盖的是对外发布的代码。在 TS/JS 仓库中，只要有一个包没有标记 `"private": true`，私有包就会排除在外，对外发布的包中没有被入口文件导入的文件也会排除（入口取自 `package.json` 的 `exports`、`main`、`module`、`types`、`bin`、指向该包的 tsconfig `paths`，或者 `index`；如果某个包用计算出来的名称做导入，就整个纳入规划）。工具配置（`jest.preset.js`、`webpack.common.js`）也会排除，在所有语言中，包顶层的 `demo`、`docs`、`example` 和 `sample` 文件夹同样如此。规划会说明排除了什么、为什么排除（`--json` 中的 `scope`）。`--package <name>` 规划指定的包，`--include <glob>` 规划与 gitignore 风格的模式匹配的文件，两者都会取代默认范围（`--include '**'` 规划所有文件）；`--exclude <glob>` 则在任一范围的基础上再排除一些文件。如果按默认规则会排除所有文件，就规划全部文件。除非 `--package` 或 `--include` 另有指定，`--whole-app` 会规划所有文件。
- **单元**：一个包含源文件的文件夹，或包源码根目录下的一个文件。代码相互导入（不只是导入类型）的单元会合并成一个单元，以第一个 id 命名；`merged` 列出其余的 id，`bridge` 接受其中任何一个。
- **迁移波次**表示依赖的深度。`units[].wave` 把类型也算在内。一条只涉及类型的反向边，可能把两个单元放进同一个波次，即使其中一个会调用另一个。`next[].plan.runtime_wave` 只计算规划范围内已解析的运行时导入。叶子单元从零开始，调用方比它最深的依赖晚一个波次。例如，如果 `math` 从 `animation` 导入类型，而 `animation` 从 `math` 导入函数，请先验证 `math`。默认的录制器使用原生 Node。它会跳过 `import type` 和 `export type` 声明，但遇到 `import { type T }` 和 `export { type T }` 时会加载该模块，与 tsconfig 的设置无关。规划器会保留这些加载。测试运行器可能会擦除内联的类型绑定，所以单凭这些，不能算作有测试直接导入它。规划器会追踪完全匹配的工作区入口点，以及能解析到单个源文件的导出子路径。如果没有可用的运行时目标、没有匹配的标准 Node ESM 条件，或者声明的目标与录制器在工作区中查到的不一致，请审查相应的包。
- **公共 API**（`--json` 中的 `seam`，TS/JS）：规划中的每个包从入口文件导出的函数和类，会沿着 `export *`、`export { a } from` 以及导入后再次导出的名称追踪；每一项都会注明按现有声明能否跨越桥接层，不能的话是什么原因。单元的 `seam` 统计的是可桥接的不同定义。同一个定义以两个名称重新导出，仍然只算一次。同一行上的不同定义分别计数。如果一个单元内有多个默认导出相互冲突，请分别桥接它们所在的文件。
- **Node 版本**：`package.json` 中的 `engines.node`、`.nvmrc`、`.node-version`、`mise.toml` 和 `.tool-versions` 会与 `PATH` 中的 `node` 比较，不一致时给出警告。
- **桥接层**：如果单元、某个运行时依赖或包的源码需要 Node，就用 napi-rs；可移植的代码用 wasm-bindgen。UI 和编辑器代码留在 JS 中。
- **就绪度**（有多安全）从 100 开始往下减，最后限制在 0 到 100 之间：

  | 项目 | 权重 |
  | --- | --- |
  | 每项风险 | 严重程度的权重（高 6、中 3、低 1）× `ln(1 + count)`，所以一项高风险要扣 4.2 |
  | 规模 | `lines / 40` |
  | 扇入 | 每个导入它的单元 `1.5`，最多 15 |
  | 依赖 | 每个没有合适 Rust crate 的依赖 12，每个不在映射表中的依赖 4 |
  | 测试 | 有测试文件在运行时直接导入它时 **+10**，只有它所在的包有测试时 **+4**；*另一个*包中的测试如果在运行时按名称导入了这个包，也算在内 |

- **状态**：平台相关的 C 代码、UI 代码或编辑器扩展代码为 `keep`；依赖在 Rust 中没有对应物，或者单元使用了动态代码，则为 `blocked`。其余的单元，如果就绪度不低于 50、没有解析错误，并且最多有 25 处涉及高严重程度的风险，就是 `ready`。其他单元为 `caution`。导出项全都必须留在原实现中的单元也是 `caution`；如果 TS/JS 单元中有一个 `require`，它的路径在文件加载时就已确定，但 `analyze` 无法追踪，那么该单元同样是 `caution`（说明会指出是哪一行）。
- **密度**：每 100 行中循环和字符串偏移操作的数量，保留一位小数。它会出现在报告里，但下面的优先级只看循环：字符串偏移操作是要扣分的风险，不能反过来换取更高的排名。
- **优先级**一半看就绪度，一半看价值，四舍五入为整数，并限制在 0 到 100 之间，其中价值的各项满分合计为 100。它使用的是报告取整之前的就绪度，所以两个都显示 100 的单元，得分仍可能不同：

  | 项目 | 权重 |
  | --- | --- |
  | 计算量 | 每 100 行的循环数 `× 4`，最多 50 |
  | 测试 | 有测试文件在运行时直接导入它时为 30，只有它所在的包有测试时为 15 |
  | 规模 | 不到 80 行时为 `lines / 4`，80 行以上、不到 600 行时为 20，600 行及以上为 10 |

- **Start here**（从这里开始）最多列出十个带有可桥接导出项的单元。规划器先看至少 20 行的 `ready` 单元。如果符合条件的不到三个，也会考虑 `caution` 单元。如果一个都没有，就取消最小行数的限制。可桥接的前置单元即使行数不够或需要注意，也会列入，并且会穿过重新导出的文件追踪导入。
- **顺序**：`record` 候选排在 `review` 候选之前，然后按运行时波次从早到晚排列。在同一阶段内，有可桥接的公共 API 的排在最前，然后依次比较优先级（高者在前）、就绪度（高者在前）、完整波次（早者在前）、密度（高者在前），最后按单元 id 排序。有测试导入某个单元，说明那里可能找得到示例。请运行这些测试，看看它们执行到了哪些路径。

## 如何解读推荐结果

在 `analyze --json` 中，`next[]` 会解释每一项推荐，并在 `look_at` 中指向源码位置。对于单元的推荐，动手之前请先看 `plan.action`。

| 动作 | 该做什么 |
| --- | --- |
| `record` | 移植之前，先录制有代表性的调用和预期输出。在已解析的导入路径上，扫描没有发现规划阶段还需要检查的其他事项。 |
| `review` | 先检查列出的边界。解决缺失或超出范围的导入，核对包的约定，或者沿着循环依赖追踪一次调用。在相关的地方，固定时间和随机输入，把重复调用的结果与全新运行的结果比较，并检查 stdout 和调用之后的参数。 |
| `defer` | 修复解析错误，解决导出名称的冲突，或者隔离标记为 `keep` 或 `blocked` 的依赖。这些单元不会出现在 `start_here` 中。报告最多解释五个推迟的候选，其余的只给出数量。 |

`plan.runtime_dependencies` 列出范围内的直接运行时依赖。`plan.checks` 为每类问题给出一个例子，指出受影响的最近的 `unit`，有源码位置时用 `at` 给出。距离相同时，按单元 id 决定。经由多条路径到达的依赖只计一次。路径上任何一处的检查，都可能使调用方需要审查或推迟，而它的就绪度和优先级不变。依赖图显示的只是导入关系。请追踪选定的那次调用，确认它是否真的会执行到那段代码。

`name-collision` 检查会用 `at` 和 `also_at` 给出两处定义。它的 `detail` 会说明是同一个名称导出了两次，还是两个函数名映射到了同一个 Rust 标识符。请重命名其中一个导出项。如果两处定义在不同的文件中，也可以只桥接其中一个文件。如果某个类在构造时会打印内容，包括由参数默认值或实例字段的初始化引起的打印，请另外比较这些输出。类的回放检查的是构造函数以及随后各次方法调用的结果。

对于可比的推荐，如果优先级相同或相差不超过两分，报告会特别标出。`next` 中的其他条目说明的是桥接层无法承载的公共导出项，以及关于范围的决定。同样的文件总会得到同样的顺序，与目录的枚举顺序无关。

## 风险的严重程度

下面的每项风险都会以 `title xN` 的形式出现在规划中，并附上引发它的那些行；这张表说明它通常有多严重，并各举一例。这里的严重程度，就是 `analyze` 计分时使用的严重程度。

| 风险 | 严重程度 | 容易出问题的地方 |
| --- | --- | --- |
| String offsets and slicing（字符串偏移和切片） | 高 | TS/JS 的 `slice`、`indexOf`、`matchAll`；Python、Ruby、PHP（`substr`、`strpos`）、Java、Kotlin、C#、Go 中的字符串索引和切片；C 的 `strlen`、`strcpy`、`sprintf`：偏移按 UTF-16 码元、字符或字节计算，而不是按 Rust 的 UTF-8 |
| Regex features the `regex` crate lacks（`regex` crate 不支持的正则特性） | 高 | TS/JS、Python、Ruby、PHP、Java、Kotlin、C#、Go 的 `regexp`、PowerShell 的 `-match`/`-replace`：环视、反向引用、`y` 标志；在 TS/JS、Python 和 Java 中还有 `\d`、`\w`、`\s` 和 `\b`（在 JS 中是 ASCII，在 `regex` crate 中是 Unicode） |
| Regexes built at runtime（运行时构造的正则） | 高 | TS/JS、Python、Ruby、PHP、Java、C#、PowerShell：`new RegExp(pattern)`、`re.compile(s)`，以及不是字面量的模式 |
| Dynamic code (eval, code built at runtime, computed import)（动态代码：eval、运行时构造的代码、计算出来的导入） | 高 | TS/JS 的 `eval`、`new Function`、计算出来的 `import()`，以及路径取决于参数、可变变量或进程的 `require`（如果路径由字面量、`__dirname`、`path.join`、`path.resolve`、`+` 以及它们的 `const` 绑定组成，会当作导入来追踪）；Python 的 `exec`、`compile`、`__import__`；Ruby 的 `eval`、`instance_exec`；PHP 的 `eval`、`create_function`；PowerShell 的 `Invoke-Expression`、`Add-Type` |
| Dynamic typing（动态类型） | 中 | TS/JS 的 `any`、`'key' in value`、`==` 和 `!=`；Python 的 `getattr`、`isinstance`；Ruby 的 `method`；PHP 的 `==`；Java 的 `instanceof` 和类型转换；Kotlin 的 `is`/`as`；C# 的 `dynamic`、`is`/`as`；Go 的 `interface{}` 和 type switch；PowerShell 的 `$script:`/`$global:` |
| Insertion-ordered maps and object keys（按插入顺序排列的 map 和对象键） | 中 | TS/JS 的 `Map`、`Set`、`Object.keys`、不带比较函数的 `.sort()`（按 UTF-16 字符串比较）；PHP 数组；Ruby 哈希；PowerShell 的 `[ordered]` 字典 |
| Async and promises（异步和 Promise） | 中 | TS/JS 的 `Promise` 和 `async`/`await`；Python 的 `async`/`await`；C# 的 `async`/`await` |
| Generators（生成器） | 中 | TS/JS 的 `function*`；Python、Ruby 和 PHP 的 `yield`；C# 的 `yield` 和 LINQ 查询 |
| Class inheritance（类继承） | 中 | TS/JS、Python、Ruby、PHP、Java、Kotlin、C#、PowerShell 的类：`extends`、基类、mixin 和 trait |
| Reflection and prototypes（反射和原型） | 中 | TS/JS 的 `Proxy`、`Reflect`、`Symbol`；Python 的 `globals`/`vars`；Ruby 的 `send`、`is_a?`；PHP 的可变变量；Java 的 `java.lang.reflect`、`getClass()`；Kotlin 的 `::class`；C# 的 `System.Reflection`；Go 的 `reflect`；C 的函数式宏 |
| Callback-shaped APIs（回调式 API） | 中 | TS/JS、Ruby、PHP、Java、Kotlin、C#、Go、PowerShell 脚本块：函数类型的参数会让两侧频繁地来回调用 |
| Exceptions（异常） | 低 | 全部十一种语言：`throw`、`raise`、`try`，Go 的 `panic`/`recover`/`defer`，C 的 `setjmp`/`longjmp`/`abort`/`exit`/`signal`，PowerShell 的 `trap`/`Write-Error` |
| Number semantics（数字语义） | 低 | TS/JS 的 `number`、位运算符、`Math.round`、`Math.sin`/`pow`/`exp`/`log` 和其他超越函数（最后一位与 libm 不同）、`toFixed`、`toPrecision`、`toString(radix)`、`parseInt`/`parseFloat`（以及 `Number.parseInt`/`Number.parseFloat`）；Python 的位运算符；PHP 的 `/`；C# 的 `decimal` |
| JSON round-trips（JSON 往返转换） | 低 | TS/JS 的 `JSON`、Ruby、PHP、Go 的 `encoding/json`、PowerShell 的 `ConvertTo-Json`：键的顺序、`undefined`、`NaN` |
| Integer width and overflow（整数宽度和溢出） | 中 | Python、Ruby 和 PHP 的 `**` 和 `<<`；Java、Kotlin、C# 的移位、`*` 和哈希码；Go 和 C 的移位和类型转换：是回绕还是 panic |
| Division and modulo（除法和取模） | 中 | Python 的 `//` 和 `%` 以及 Ruby 整数的 `/` 和 `%` 向下取整（除数为负时，`div_euclid` 并不等价）；Java、Kotlin、C#、Go、C 整数的 `/` 和 `%`，以及 PHP 的 `%`、`intdiv` 和 `fmod`，都和 Rust 一样截断，所以剩下的只有除数为零和 `MIN / -1`；Python 的 `"..." % args` 是字符串格式化，不计入 |
| Hash iteration order（哈希遍历顺序） | 高 | Python 的 `set`；Java 和 Kotlin 的 `HashMap`/`HashSet`（包括通过 `import java.util.*` 引入的），以及 Kotlin 的 `hashMapOf`/`hashSetOf`；C# 的 `Dictionary`/`HashSet`；Go 对 `map` 的 range（包括对声明为 map 的变量）；PowerShell 的 `@{}` 哈希表 |
| Pointers and manual memory（指针和手动内存管理） | 高 | C 的指针、`malloc`、`memcpy`；Go 的 `unsafe` 和指针类型；C# 的 `unsafe` |
| Concurrency（并发） | 中 | Go 的 goroutine 和 `sync`，Java 和 Kotlin 的线程和 `synchronized`，C# 的 `lock` 和 `System.Threading`，Python、Ruby、PHP 和 C 的线程，PowerShell 的 `Start-ThreadJob` |
| Null references（空引用） | 中 | Java、C#、PHP 的 `null`；Kotlin 的可空类型；Go 和 Ruby 的 `nil`；C 的 `NULL`；PowerShell 的 `$null` |
| Runtime changes to code（运行时修改代码） | 高 | Ruby 的 `define_method` 等，Python 的 `Class.method = ...`，PHP 的 `class_alias`/`runkit_*`/`uopz_*` |
| Already compiled (numba, Cython, JAX)（已经编译过） | 中 | Python：加了装饰器、已不再是普通 Python 的代码 |
| numpy array parameters（numpy 数组参数） | 高 | Python：`np.ndarray` 参数和返回值 |
| Platform-specific C (asm, volatile, bitfields, packing)（平台相关的 C） | 高 | C：`asm`、`volatile`、`:3` 这样的位域、`#pragma pack` |
| Clock and random numbers（时钟和随机数） | 低 | TS/JS 的 `Date.now`/`Math.random`，Python 的 `time.time`/`random`/`os.urandom`（也包括 `from time import time`），Go 的 `time.Now`/`rand`，Java 的 `System.currentTimeMillis`，Java 和 Kotlin 的 `.shuffled()`/`.random()`/`Collections.shuffle`，Ruby 的 `Time.now`/`.shuffle`/`.sample`，PHP 的 `date`/`time`/`shuffle`/`array_rand`/`random_bytes`，C 的 `time`/`rand`/`clock_gettime`，C# 的 `DateTime.Now`，Swift 的 `Date()`/`.shuffled()`/`.randomElement()`，PowerShell 的 `Get-Date`/`Get-Random`/`New-Guid`：`record --pin-clock` 支持使用 napi 桥接层的 TS/JS 和 Python；其他情况请手动比较 |
| Implicit output and the pipeline（隐式输出和管道） | 中 | PowerShell：`Write-Output`、`echo` 和没有被接收的值都会进入管道 |
| Case-insensitive comparison（不区分大小写的比较） | 中 | PowerShell 的 `-eq`、`-like`、`-match`、`-contains` 和 `switch` 忽略大小写 |
| Implicit type conversion（隐式类型转换） | 中 | PowerShell：`[int]"abc"` 这样的转换，以及整数相除（`/`）得到 double |
| Intl and locale-aware strings（Intl 和与区域设置相关的字符串） | 高 | TS/JS 的 `Intl.*`、`localeCompare`、`toLocaleLowerCase`、`toLocaleString`（及其 `Date` 和 `Time` 形式）、`normalize("NFC")`：依赖引擎的 ICU 数据；ICU4X 覆盖了大部分，但中日韩文字的分词不同 |
| Date parsing（日期解析） | 高 | TS/JS 的 `Date.parse`、`new Date(string)`、`new Date(y, m, d)` 和读取本地时间的方法（`getHours`、`getDay`、`getTimezoneOffset`）：V8 的旧式格式和机器的时区；请用日期生成器来测试 |
| Global and app state（全局状态和应用状态） | 中 | Java 和 Kotlin：单例的静态访问方法（`LocaleManager.instance()`、`getInstance()`），以及不是 `final` 的 Java 静态字段：`bridge` 会把读取它们的函数留在原实现中 |
| URL and encoding APIs（URL 和编码 API） | 中 | TS/JS 的 `new URL`、`URLSearchParams`、`TextEncoder`/`TextDecoder`、`atob`/`btoa`：`url` crate 遵循同一标准 |
| Runtime traps (overflow, `!`, index out of range)（运行时 trap：溢出、`!`、索引越界） | 中 | Swift：`Int` 溢出、对 `nil` 使用 `!`、数组索引越界和除以零都会终止程序 |
| Strings counted in grapheme clusters（按字素簇计数的字符串） | 中 | Swift：`String.count`、索引、`prefix`、`reversed` 和 `==` 基于字素簇和规范等价 |
| Double to text（Double 转文本） | 低 | Swift：`Double` 的 `\(x)`、`String(x)` 和 `description`：最短位数，`1.0`、`1e-05`、`inf` |
| State outside the arguments (globals, environment)（参数之外的状态：全局变量、环境变量） | 中 | TS/JS 中在函数里赋值的模块级 `let`、`process.env`，以及 `os.freemem()` 这类读取机器状态的调用；Python 的 `global`、`os.environ`、`os.getenv`；Go、Java、Kotlin、Ruby、PHP、C、C#、PowerShell、Swift 对环境的读取（`os.Args`、`os.Getenv`、`System.getenv`、`ENV`、`getenv`、`$env:`、`ProcessInfo`）：`bridge` 会把这样的导出项留在原实现中 |

这就是 `analyze` 能够给出的全部 36 个标题，以及它计分时使用的严重程度；这份列表在 `src/risks.rs` 中，如果这张表与它不一致，`tests/risks_doc.rs` 就会失败。

## 依赖对应的 crate

`analyze` 会为代码导入的每个库给出对应的 Rust crate，匹配度为 `good`、`partial` 或 `none`。不在映射表中的库会报告为 `unknown`；映射表从不猜测 crate。如何添加映射，见[参与贡献](/docs/project/contributing#add-a-crate-mapping)。
