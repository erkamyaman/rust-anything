---
title: 用 Neon 分支作为测试数据库
description: 用一个每次运行前都会重置的 Neon 分支，检查 Postgres 应用的 Rust 重写版。既比较响应，也比较每个请求留下的数据行。
---

# 用 Neon 分支作为测试数据库

<p class="sponsored-by">由 <a href="https://neon.com" rel="sponsored"><img class="on-light" src="/brands/neon.svg" width="84" height="24" alt="Neon"><img class="on-dark" src="/brands/neon-dark.svg" width="84" height="24" alt="Neon"></a> 赞助</p>

**在 Neon 分支上录制旧服务端，每次运行前重置分支，并比较每个请求留下的数据行。** 重写版可能返回了正确的 JSON，却写错了数据行。比较数据库就能发现这种问题。

Neon 分支是 Postgres 数据库的一个副本，用一条命令就能重置到父分支的状态。重置后连接字符串保持不变，所以你的应用不需要任何改动。

## 准备工作

- Rust Anything（[安装](/docs/introduction/install)）。
- 一个免费的 [Neon](https://neon.com) 账号和它的命令行工具：先运行 `npm i -g neon@latest`，再运行 `neon login`。
- `psql`，任何 Postgres 安装自带的都可以。
- 一个从 `DATABASE_URL` 之类的变量读取数据库地址的应用。

## 1. 创建测试用的分支

把你的表和几行虚构的数据放到项目的主分支上，然后创建一个只供测试使用的子分支：

```sh
export NEON_PROJECT_ID=<your project id>
neon branches create --name rust-anything-test
export DATABASE_URL="$(neon connection-string rust-anything-test)"
```

请使用虚构的数据。这些数据行会作为录制结果的一部分保存到你的仓库中，所以绝不要拿生产数据的副本来做。

这个分支必须是另一个分支的子分支。根分支没有可供重置的父分支，仅含 schema 的分支也属于根分支。

## 2. 指定要比较的内容

`dump.sql` 按固定顺序打印应用会写入的每一张表：

```sql
\echo notes
SELECT * FROM notes ORDER BY id;
```

漏掉的表不会被比较，所以请全部列出。

`requests.jsonl` 存放要发送的请求，它们按名称顺序执行：

```json
{"name":"01-list","path":"/notes"}
{"name":"02-add","method":"POST","path":"/notes","headers":{"content-type":"application/json"},"body":"{\"title\":\"Water the plants\"}"}
{"name":"03-finish","method":"POST","path":"/notes/1/done"}
{"name":"04-list-again","path":"/notes"}
```

## 3. 录制原实现

```sh
rust-anything app record . --http --no-traps --inputs requests.jsonl \
  --db-reset 'neon branches reset rust-anything-test --parent' \
  --db-dump 'psql "$DATABASE_URL" -X --csv -f dump.sql' \
  -- node server.js
rust-anything app replay .     # 原实现必须 100% 通过
```

`--db-reset` 在每次启动服务端之前运行。`--db-dump` 在每个请求之后运行，它的输出与响应保存在一起。两条命令都会按你输入的原样随录制结果一起保存。请保留单引号：这样 `DATABASE_URL` 中的密码就不会进入你的仓库。

## 4. 检查重写版

```sh
rust-anything app replay . --build ./target/release/server
```

分支会被重置，Rust 服务端收到相同的请求，响应和数据行都会被比较。如果一个构建响应了 `"done": true` 却没有保存，结果是这样的：

```text
2/4 cases passed
- 03-finish: effects (text)
- 04-list-again: body $[0].done (value), effects (text)
```

`effects` 指的就是数据库。`03-finish` 的响应是对的，数据行却不对。

## 在 CI 中

把 `NEON_API_KEY` 和 `NEON_PROJECT_ID` 保存为 secret，这样 `neon` 命令就不会要求你登录。请为每个作业单独准备一个分支，因为两个作业重置同一个分支时会互相破坏。在 GitHub Actions 中，所有作业和每次重新运行都共用同一个运行 ID，所以还要加上尝试次数、作业名和它在矩阵中的位置：

```yaml
- name: Check the rewrite on a Neon branch
  env:
    NEON_API_KEY: ${{ secrets.NEON_API_KEY }}
    NEON_PROJECT_ID: ${{ secrets.NEON_PROJECT_ID }}
    TEST_BRANCH: ci-${{ github.run_id }}-${{ github.run_attempt }}-${{ github.job }}-${{ strategy.job-index }}
  run: |
    neon branches create --name "$TEST_BRANCH" --expires-at "$(date -u -d '+1 hour' +%Y-%m-%dT%H:%M:%SZ)" > /dev/null
    export DATABASE_URL="$(neon connection-string "$TEST_BRANCH")"
    rust-anything app replay . --build ./target/release/server
```

`> /dev/null` 可以避免新分支的密码出现在作业日志中。录制结果会保存重置命令，所以录制时请用变量来指定分支名：`neon branches reset "$TEST_BRANCH" --parent`。分支到期后会自动删除。

## 注意事项

- 重置会替换整个分支，包括表和数据行，并会短暂断开已打开的连接。只重置专门为测试创建的分支。
- 自身还有子分支的分支，不能用这种方式重置。
- 在免费的 Neon 项目上，这四个请求每次运行耗时约 8 秒。每次运行只重置一次，而不是每个请求重置一次。
- 每次运行都会变化的 id 或时间，只要在原实现的两次运行之间不同，就会被忽略。其余情况由 [`--normalize`](/docs/whole-apps/record-replay) 处理。

## 常见问题 {#questions}

### 这会测试我的生产数据库吗？

不会。它在专门为测试创建的分支上运行，数据行是你虚构的。请让 `DATABASE_URL` 只指向这个分支。

### 只比较响应还不够吗？

不够。如果检查只看响应，一个响应正确却从不保存数据的构建也能通过。[它捕获不到什么](/docs/concepts/limits)列出了还有哪些内容没有检查到。

下一步：[检查 HTTP 一致性](/docs/migrate/http-server-parity) · [服务端](/docs/whole-apps/servers) · [逐步上线](/docs/guides/rollout)
