---
title: 把 HTTP 服务端移植到 Rust
description: 同样的命令也能检查 HTTP 服务端。--http、--fresh、--arg 和 --pace，以及一个把尚无单元应答的路由全部代理出去的 axum 前门。
---

# 服务端

同样的命令也能检查 HTTP 服务端。`--http` 表示该命令会启动一个服务端；它从 `PORT` 或命令中的 `{port}` 获取端口（如果服务端总是监听同一个端口，请使用 `--port`）：

```sh
rust-anything app record . --http -- node server.js
rust-anything app replay .
rust-anything app front-door .                                    # axum：所有路由都被代理
rust-anything app wire . api --route 'GET /users/{id}' --route '*'
rust-anything app lift .
```

- 请求来自应用文档中的 `curl` 命令（`curl -X POST -d ... http://localhost:8080/x`，`--data-binary @file` 按原始字节发送，`-F`/`--form` 作为 `multipart/form-data` 上传）、`--inputs`（`{"name", "method", "path", "headers", "body" | "body_base64" | "body_file"}`，其中 `body_file` 相对于输入文件或仓库）以及语义陷阱：路径段和查询参数的值会替换为与 CLI 参数相同的陷阱值，请求体会替换为文本和 JSON 陷阱，另外还有一个未知路由。每次运行都会全新启动服务端，并按名称顺序发送请求，所以请求之间的状态会保留；重复先前请求的输入（写入之后的读取）本身就是一条用例。
- 把状态保存在文件中的服务端，每次启动都会得到一份全新的副本：`--fresh db.json`（文件或文件夹，可重复指定）会被快照到 `http/files/`，每次启动原实现、前门或某个构建产物时，都会复制到一个新的工作目录中。**服务端写入的文件不会被比较**：把所有内容都留在内存中、从不保存的构建产物也能通过。`--db-dump` 是唯一会比较它们的方式，对普通文件也适用：`--db-dump "cat data/items.json"` 会在每个请求之后录制这个文件。`--arg db.json` 是每次启动时追加在命令之后的参数，这样 Rust 二进制的启动方式就与原实现相同。`--pace 50` 会在每次响应后等待 50 ms，留给服务端在应答之后才做的工作（例如文件监视器重新加载它刚写入的内容）。服务端有 60 秒时间开始接受连接；`--ready-timeout 180` 给启动较慢的服务端（JVM、.NET）更长的时间，`--ready-timeout 5` 则让从不监听端口的构建产物很快失败。有些框架会在路由可用之前就打开端口，这时请使用 `--ready "GET /health"`：端口打开之后，录制、回放和前门都会在同一段等待时间内反复发送这个请求，直到它返回 2xx。
- 用例保存为 `rust/app-cases/http/<case>.toml`（请求、状态码和需要关心的响应头）和 `<case>.body`（响应体，两次运行不同的地方为 `[..]`）。`Date`、`Server`、`Connection`、负责报文分帧的头、`Server-Timing` 和 `X-Powered-By` 从不比较。`ETag` 和 `Last-Modified` 只要原实现发送过就必须存在，值可以是任意的。原实现发送的其他响应头都会比较；构建产物发送了原实现没有发送的响应头，也算一处差异（`optional_headers` 列出只在原实现的部分运行中出现的响应头）。如果服务端每次都返回 `[..]` 这样的文本，或者只包含 `...` 的一行，新的录制会把这些字段列在用例 TOML 的 `response.literal` 下。回放会按字面比较它们归一化之后的值。较早录制的用例仍按通配符处理。如果你的服务端会返回这样的文本，请重新录制。`Content-Type` 按媒体类型比较：字母大小写、`;` 两侧的空格、参数顺序，以及 JSON 上的 `charset=utf-8` 都不计。如果错误应答（状态码 400 及以上）的状态码和响应头一致、只有响应体不同，会显示为 `body (..., error message; status 400 matches)`，回放还会说明有多少条用例只在错误响应体上失败；未知路由陷阱得到的是原实现所用框架的 404 页面，报告中会指明这一点。`app record --error-bodies status-only` 会保存这样一条规则：这类应答的响应体只需要像原实现那样存在（或为空）；`--error-bodies exact` 则恢复精确比较。手写的用例只列出它关心的响应头，其余的都会忽略。录制器无法读取的 `curl` 示例，会在录制时指出来（在 `--json` 中为 `skipped_examples`）。邮件使用解析器不认识的字符集时，按字节比较；常见的字符集会被解码，`Reply-To`、`Sender`、`In-Reply-To`、`References`、`List-Unsubscribe`、`List-Id`、`X-Priority` 和 `Importance` 也属于录制下来的邮件内容。
- 前门是一个 axum 服务端，它让原实现在单独的端口上启动，并把尚无单元应答的路由全部代理过去。`wire --route` 接受 axum 路由：`METHOD /path/{param}`、匹配任意方法的 `/path`，以及匹配其余一切的 `*`；胶水代码会拿到路由、路由参数和请求。`lift` 会移除代理；之后 HTTP 用例在 CI 中用 `app replay` 运行。

## 依赖先前响应的请求

在创建、读取、更新这样的流程中，服务端每次运行都可能生成不同的资源 ID。给输入加上 `flow`，就可以捕获这个 ID，并用在后面请求的路径中：

```jsonl
{"name":"01-create","method":"POST","path":"/orders","headers":{"Content-Type":"application/json"},"body":"{\"quantity\":3,\"unit_price\":12}","flow":{"expect_status":201,"capture":{"order_id":"/id"}}}
{"name":"02-read","path":"/orders/{{order_id}}","flow":{"expect_status":200,"response_refs":{"/id":"order_id"}}}
{"name":"03-cancel","method":"POST","path":"/orders/{{order_id}}/cancel","flow":{"expect_status":200}}
{"name":"04-confirm","path":"/orders/{{order_id}}","flow":{"expect_status":200,"response_refs":{"/id":"order_id"}}}
```

把这个 JSONL 文件用于 `app record . --http --inputs flow.jsonl --no-traps -- <server command>`，然后运行 `app replay . --build "<rewrite command>"`。现有的比较会检查订单的最终状态和其他所有响应字段；响应中的 ID 必须与同一次运行中创建的资源一致。

如果状态保存在文件中，请使用 `--fresh db.json --arg db.json`。数据库参数要放在 `--arg` 中，而不是服务端命令中，因为命令里的文件参数会相对于仓库解析。如果 JSON 的键顺序和格式不属于 API 契约，请使用现有的 `--normalize key-order` 选项，写成 `--normalize json` 也可以。含有重复键的对象是有歧义的，即使其中一个键名使用了 Unicode 转义也一样；归一化规则会把这样的记录保留为文本。会捕获或检查响应字段的 HTTP 流程，会在解析指针之前拒绝有歧义的 JSON。

- 用例仍按名称顺序执行。每次运行都有自己的绑定。`capture` 把一个唯一的绑定名映射到一个 JSON pointer；名称是 ASCII 标识符，例如 `order_id`，值必须是非空字符串或整数。
- `{{name}}` 必须占据一个完整的路径段，并引用先前捕获的值。它的值会作为一个路径段进行 URL 编码。不支持在查询参数、请求头和请求体中做替换。
- 流程的每一步都需要 `expect_status`。请求失败、状态码不符、缺少值或 `response_refs` 不一致，都会中止录制或回放。即使设置了 `RUST_ANYTHING_ALLOW_DROPPED`，它也不能成为通过的基线。其他响应差异会在整个序列结束后比较，不会阻止后面的写入。
- 捕获的字段和显式的 `response_refs`，会先在本次运行内检查它们的值，再按绑定名和 JSON 类型比较。基线稳定时，字符串 ID 变成整数就是一处差异。现有的归一化规则仍然适用：如果原实现自己在两次录制运行之间改变了 ID 的类型，响应体会被报告为有噪声。在依赖这份录制之前，请先查看这些噪声。其他字段、响应头和副作用仍按现有方式比较。
- `app replay --case 04-confirm` 会执行并检查到 `04-confirm` 为止的所有用例，包括取消订单那一步，而不是只回放捕获 ID 的步骤。
- 带 `flow` 的输入不会变异成语义陷阱。其他输入和未知路由陷阱保持现有行为。没有 `flow` 时，路径和单条用例回放的行为与以前相同。

保存的用例包含一个 `[flow]` 表和 `recorded_path`，后者是第一次录制运行时实际发送的路径。路由证据和前门建议使用这个实际路径；回放则会重新解析模板。早于这种录制格式的工具不认识这些绑定：请使用支持这种流程的版本回放这些用例。

## 从一个服务端捕获 HTTP 流量

还没有 Rust 构建产物时就可以开始。让 `app capture` 指向一个正在运行、由你控制的本地 HTTP 服务端。代理监听 IPv4 回环地址，并把每个请求向原实现发送一次。POST 会真的写入数据，所以请使用可随时丢弃的环境。

```sh
rust-anything app capture --upstream 127.0.0.1:3000 --listen 8080 --out trace-01
```

把请求发送到 `http://127.0.0.1:8080`。按 Ctrl-C 停止，或者传入 `--requests N`，在 N 个格式正确的请求之后结束。运行过程中可以随时查看 `trace-01/trace.jsonl`。它保存序号、方法类别、状态码、请求体和响应体的大小、耗时毫秒数和结果，不包含 URL、头的值和正文。上游失败时，客户端会收到 502，上游状态码记录为 null。使用 `--json` 可以在结束时得到一份机器可读的摘要。代理会把自己的地址打印到标准错误。

**只用合成数据保存回放用例。** 例如，先在 3000 端口启动一个本地服务端，然后在一个终端中运行第一条命令，在另一个终端中运行两条 curl 命令。

```sh
rust-anything app capture --upstream 127.0.0.1:3000 --listen 8080 --out sample-01 --requests 2 --save-cases
```

```sh
curl http://127.0.0.1:8080/items
curl http://127.0.0.1:8080/missing
```

查看 `sample-01/rust/app-cases/http/`。每次保存的交互都有一个 TOML 文件，包含请求以及预期的响应状态码和响应头，另外还有一个 `.body` 文件。捕获目录必须是新的。其中会放入一个本地的 `.gitignore`，在 Unix 上目录权限会设为仅所有者可访问。它不会改动你现有的录制。回放会在捕获目录中启动你提供的构建产物，所以请给出命令的绝对路径，并确保它监听 `PORT`。

```sh
rust-anything app replay sample-01 --build "node /absolute/path/to/server.js"
```

- `--save-cases` 写入的是明文。路径、头和正文中常见的凭据标记，经过编码或不是 UTF-8 的正文，协议升级，不支持的方法，以及头中有歧义的通配符，都会让整条用例被略去。这些过滤规则可能漏掉个人数据和自定义的密钥。请使用合成的测试数据，并在分享之前检查每个文件。默认的元数据跟踪不受这些过滤规则影响。
- 在限定了请求数的情况下结束时，如果有跳过的用例或上游失败，会以非零退出码结束。对于跳过的用例，客户端仍会收到原来的 HTTP 响应。录制到的 404 或 500 是有效的交互。回放的分母只包含已保存的用例，请与捕获摘要对照。
- 捕获对每个请求只观察一次。它无法发现不确定的行为，也无法推断请求对先前响应的依赖。回放写操作可能会重复副作用。如果状态需要重置或绑定，请使用临时数据库，以及带有显式 flow 的 `app record --http`。
- 请使用不加密的 HTTP/1.x，上游地址要写成数字形式的回环地址。报文会先缓冲，每个方向连同分帧在内最多 16 MiB，并逐个处理。TLS、协议升级和流式传输不在这个流程的范围内。默认超时为每个读取阶段 30 秒。

## 离线查看捕获结果

停止捕获，然后在本地查看捕获目录。两个服务端都不需要运行。

```sh
rust-anything app inspect trace-01
rust-anything app inspect trace-01 --method GET --status 404 --min-ms 10 --limit 5 --json
rust-anything app inspect trace-01 --limit 0
```

组合使用过滤条件可以缩小范围。按状态码和结果统计的数量，以及最慢的上游耗时，涵盖所有选中的交互，即使只显示前五行也是如此。上游失败没有 HTTP 状态码，显示在 `upstream_error` 下。只看总数时，请使用 `--limit 0`。默认视图只读取 `trace.jsonl`。

对于用 `--save-cases` 捕获的合成数据，可以用 `rust-anything app inspect sample-01 --show-case 2 --json` 查看单条**明文**用例。其中的数字是交互的序号，跳过的请求也计算在内。只有保存下来的交互才有正文。结果包含回放用的 TOML 和响应体。分帧和易变的头可能与实际传输的内容不同。请不要让明文进入共享日志，并且只使用你信任的目录。

## 对线上流量做影子运行

如果某个依赖可能给出不同的应答，请[把它的应答录制一次](https://github.com/erkamyaman/rust-anything/blob/main/docs/shadow-replay.md)，并使用 `app shadow-replay`。下面这个处理线上流量的 HTTP 代理，不会替换对下游的调用。

录制用例只涵盖文档、`--inputs` 和语义陷阱想到的情况。`app shadow` 还会用真实请求检查构建产物：代理把每个请求发给原实现，把它的应答逐字节转发给客户端，然后把选中的请求转发给构建产物，并按保存的归一化规则比较两者的应答（状态码、响应头和响应体，录制时略去的那些随每次响应变化的头除外）。响应头遵循与回放相同的规则：`Server-Timing` 和负责报文分帧的头不比较，`ETag` 和 `Last-Modified` 只需要存在，`Content-Type` 按媒体类型比较：

```sh
rust-anything app shadow . --build rust/app/target/release/app --listen 8080
rust-anything app shadow . --build ./server-rs --upstream 127.0.0.1:3000 --keep
```

要比较某个无状态端点的一部分流量，请从一个小的、确定性的样本开始。

```sh
rust-anything app shadow . --build ./server-rs --path-prefix /catalog --sample-every 20 --requests 1000 --json
```

- 每个有效请求都会发给原实现。在符合条件的请求中，构建产物会收到第 20 个、第 40 个，以及之后每逢 20 的倍数的请求。计数随代理重启而重新开始。周期性的流量可能让这个样本产生偏差。想扩大样本，请选择更小的间隔。
- 只要使用其中任何一个采样标志，构建产物就只会收到 GET、HEAD 和 OPTIONS 请求。路径过滤按原始路径匹配 `/catalog` 及其下级路径，不含查询字符串；`/catalogue` 不会被匹配。两个标志都不使用时，所有方法仍会到达构建产物，包括写操作。
- `requests` 是已解析的请求数，`eligible` 是其中符合条件的请求数，`selected` 是样本数，`compared` 是比较过的响应对数，`matched` 是其中相同的对数。例如，1,000 个请求中有 200 个符合条件时，这里最多进行 10 次比较。运行完成时，如果比较次数为零、存在任何不一致，或者有响应失败，就以退出码 1 结束。
- 原实现先应答客户端，然后构建产物才运行。请求是逐个处理的，所以较慢的构建产物可能会拖慢后面的客户端。原实现由保存的命令启动，也可以用 `--upstream HOST:PORT` 指向一个已经在运行的实例。请使用可随时丢弃的状态。即使是 GET 也可能改变数据，而且样本会漏掉那些可能影响后续应答的调用。
- 构建产物在自己的端口上运行，`--effects` 的 HTTP 和邮件接收端始终开启（`HTTP_PROXY`、`SMTP_HOST`、`SMTP_PORT` 以及保存的 `--effect-env`），启动时会把 `--fresh` 指定的路径从仓库复制到它自己的工作目录中。它的副作用会被丢弃，不作比较。`--db-reset` 和 `--db-dump` 不会运行，构建产物通过网络访问的数据库也不会被隔离：请让它指向一个副本。
- 影子运行在归一化之后按字面比较响应文本，包括 `[..]` 和 `...`，并会报告多出来的响应头。如果某个响应头录制到的值有变化，则只检查它是否存在，并且只针对相同的方法和请求目标（包括查询字符串）。该请求的可选响应头可以在任意一侧缺失。
- 每处不一致都是 `rust/app-cases/shadow/mismatches.jsonl` 中的一行，包含请求方法、路径的哈希，以及每个不同的字段（`body`、`status`、`header content-type`）的概况，写法与 `app replay --redact` 相同：首次出现差异的位置、类型、行和列、长度，绝不包含具体的值。终端会显示同样的内容，并在结束时列出各种不同的差异，以及每种差异涉及多少个请求。`--keep` 会把请求本身追加到 `rust/app-cases/shadow/inputs.jsonl`，`app record --inputs` 会把它变成用例，这样，在线上见过的不一致从此都会带着完整的 diff 回放。
- 它会一直运行，直到按下 Ctrl-C。`--requests 100` 会在解析 100 个请求之后停止。这个代理适用于 HTTP 服务端，从 CLI 运行。

对于应用内部的单元，`shadow <crate>` 会写出一个可直接替换的模块，它用原实现应答每个调用方，并拿移植版的结果来比较。对于 TS/JS 和 Python，它还支持镜像运行所需的各种限制：

```sh
rust-anything shadow rust/slug-rs --sample 0.05 --until 2026-12-31 --side-effects send_mail,charge
RUST_ANYTHING_SHADOW_JOURNAL=/var/tmp/slug-mismatches.jsonl node server.js
rust-anything fuzz rust/slug-rs --journal /var/tmp/slug-mismatches.jsonl --keep
```

- `--sample` 只比较这一比例的调用（大于 0，最大为 1）；其余调用只运行原实现。
- `--until` 在该 UTC 日期之后停止比较，这样，被遗忘的影子模块就不会再增加调用的开销。
- `--side-effects` 指定会写入、发送或扣款的导出项或类：对它们只运行原实现，从不调用移植版，所以不会有任何事情发生两次。
- 设置 `RUST_ANYTHING_SHADOW_JOURNAL` 之后，每次不一致的函数调用都会以 `record --inputs` 的格式追加到该文件。它包含真实输入：请把它放在允许存放这类数据的地方。类方法或构造函数中的不一致会打印出来，但不写入日志，所以只导出类的单元不会有日志。
- `fuzz --journal` 会回放这些调用：每个调用在原实现中运行两次，只有两次结果相同时才比较；`--keep` 会把移植版仍然答错的调用追加到 `cases.jsonl`，每条都在 `from` 中注明日志文件和行号。

## 一个真实案例

[json-server](/docs/real-world/json-server) 需要 `--fresh`、`--arg` 和 `--pace`：它每次写入都会重写数据库，而它的文件监视器可能会撤销紧随其后的写入。

已经在用 [Hurl](/docs/compare/hurl) 或 [GoReplay](/docs/compare/goreplay)？看看它们各自适合用在哪里。
