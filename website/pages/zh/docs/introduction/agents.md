---
title: 配置你的智能体
description: rust-anything setup 会把 MCP 服务器和工作流技能注册到 Claude Code、Codex、Cursor、Gemini CLI 和 OpenCode。
---

# 配置你的智能体

```sh
rust-anything setup
```

`setup` 会把 MCP 服务器添加到它找到的每一个智能体中，并把工作流技能安装到该智能体读取技能的位置。它会保留你的其他配置，可以安全地重复运行，`--remove` 则会撤销这些改动。

## 适配工具

| 智能体 | `rust-anything setup` 会添加 |
| --- | --- |
| Claude Code | `~/.claude.json` 中的 MCP 服务器，`~/.claude/skills/` 中的技能 |
| Codex | `~/.codex/config.toml` 中的 MCP 服务器，`~/.codex/skills/` 中的技能 |
| Cursor | `~/.cursor/mcp.json` 中的 MCP 服务器，`~/.cursor/skills/` 中的技能 |
| Gemini CLI | `~/.gemini/settings.json` 中的 MCP 服务器 |
| OpenCode | `~/.config/opencode/opencode.json` 中的 MCP 服务器，`~/.config/opencode/skills/` 中的技能 |
| 其他任意 MCP 客户端 | 手动把 `rust-anything mcp` 添加为 stdio 服务器（见下文） |

**社区集成**（不由 Rust Anything 维护）：[dsh-rust-anything](https://github.com/lonyness/dsh-rust-anything)，由 [@lonyness](https://github.com/lonyness) 开发，可以在 DeepSeek Harness 中运行 Rust Anything。它自带一份固定版本的引擎（目前是 3.3.0）。

修改已存在的文件之前，`setup` 会在它旁边保存一份备份（`<file>.rust-anything.bak`）。`setup --remove` 只会移除 rust-anything 写入的条目；它保存的备份会一直保留，直到你手动删除。

## MCP 服务器

`rust-anything mcp` 通过 stdio 把每个步骤作为 MCP 工具提供：`projects`、`worth_it`、`go`、`profile`、`analyze`、`bridge`、`refresh`、`record`、`explore`、`build`、`diff`、`coverage`、`mutate`、`confidence`、`next`、`bench`、`shadow`、`gate`、`enable`、`disable`、`report`、`rules`、`fuzz`、`drift`、`map`、`log`、`cases`、`package` 和 `selftest`；面向整个应用的有 `app_record`、`app_replay`、`app_front_door`、`app_wire`、`app_lift` 和 `app_drift`；用于义务登记表（obligation registry）的有 `obligations`、`obligations_check` 和 `obligations_fallbacks`；用于新应用的有 `new` 和 `spec_check`。超出传输预算（32,768 字节）的结果会以摘要形式返回，并附上 `delivery` 信息，其余内容由 `result` 按 JSON 指针、`match` 和分页读取。每个工具、它的参数以及它可能改动的内容：[MCP 工具](/docs/reference/mcp-tools)。服务器还提供两个基于技能构建的提示词：`port_unit` 和 `port_whole_app`。

如果只想手动把 MCP 服务器添加到单个项目：

**.mcp.json**
```json
{ "mcpServers": { "rust-anything": { "command": "rust-anything", "args": ["mcp"] } } }
```

服务器会拒绝 `force` 以及 `gate` 的 `accept_*` 参数，并告诉智能体来询问你。如果想让你的智能体使用它们，请用 `"args": ["mcp", "--allow-loosening"]` 启动服务器。再次运行 `rust-anything setup` 时，写入的条目不带这个选项。

## 技能

工作流技能（[`skills/rust-anything/SKILL.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/rust-anything/SKILL.md)）告诉智能体如何运行核心闭环：做性能分析，制定计划并停下来等待批准，移植一个单元，证明它正确，以影子运行的方式上线，并且只有在 `gate` 通过时才算完成。对于整个应用，它会遵循 [`whole-app.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/rust-anything/whole-app.md)；见[迁移整个应用](/docs/whole-apps/overview)。对于没有任何东西需要移植的新应用，它会遵循 [`new-app.md`](https://github.com/erkamyaman/rust-anything/blob/main/skills/rust-anything/new-app.md)：`rust-anything new` 创建应用并附上一份规格（spec），用户用 `spec approve` 批准其中的用例，`spec check` 则判断应用何时完成。

## 检查一处 Rust 修复

当编译器报告某个值已被移动（moved value）时，加上 `clone()` 可能会改变谁能看到下一次写入。请用错误代码或主题试试这份离线指南。

```sh
rust-anything explain rust
rust-anything explain rust E0382 --domain web
rust-anything explain rust concurrency
```

第二条命令会建议一个针对共享更新的测试，以及一项 HTTP 响应检查。如果你已经在使用 [Actionbook Rust Skills](https://github.com/actionbook/rust-skills)，你的智能体可以参考其中的 `m01-ownership` 和 `domain-web`。没有这个插件，指南也能使用。这种查询不会安装任何东西。

两个 MCP 提示词都接受同样的请求。例如，把 `{"path":".","rust_issue":"E0382","domain":"web"}` 作为参数发送给 `port_unit`。请把原实现与修复后的代码做比较；如果桥接层无法表达共享状态，还要加上一个调用方测试。

## Claude Code 插件

```text
/plugin marketplace add erkamyaman/rust-anything
/plugin install rust-anything@rust-anything
```

该插件包含 MCP 服务器和技能；CLI 必须位于 `PATH` 中。
