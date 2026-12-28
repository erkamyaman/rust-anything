import type { CATALOG_TEXT } from '../../components/pro/SkillCatalog'

export const catalog: typeof CATALOG_TEXT = {
  title: '{n} 个迁移技能',
  intro: '选择一项任务，让你的编程智能体通过 Pro MCP 服务器按名称获取技能。',
  categories: '技能分类',
  install: '如何安装技能',
  runtime:
    '下面的前八项回放和客户端检查需要使用[从源码构建的 CLI（英文说明）](https://github.com/erkamyaman/rust-anything/blob/main/docs/shadow-replay.md)。',
  example: '测试示例',
  exampleFor: '：{title}',
  synthetic: '合成示例',
  groups: {
    review: '规划与评审',
    evidence: '发布证据',
    lifecycle: '应用生命周期',
    data: '服务与数据',
    interfaces: '包与接口',
    runtime: '消息与流',
    recovery: '任务与恢复',
    files: '文件与状态',
    editors: '编辑器与输入',
    media: '媒体导出',
  },
  skills: {
    'worth-it': {
      title: '值得用 Rust 吗？',
      description: '测量一次真实运行，再根据已有的移植记录，得到结论、切合实际的加速范围和每个移植方案的 token 成本。只有引用编号、数字和公开的包名会离开你的机器。',
    },
    'migration-review': {
      title: '规划并评审一次迁移',
      description: '选定第一个要迁移的模块，检查业务规则周边缺少哪些输入，并准备一份可以打印的报告。',
    },
    'port-pitfalls': {
      title: '检查库的行为',
      description: '在选定 Rust crate 之前，找出舍入、排序、字符串长度和 JSON 输出上的差异。',
    },
    'verify-ownership': {
      title: '检查谁能看到写入',
      description: '用 clone 或借用修复 E0382、E0499 或 E0502 之后，检查哪些句柄共享更新，哪些各自保留独立的副本。',
      example:
        '两个 Rust 版本都能编译。复制这个值之后，虽然首尾两份快照一致，中间却有三次读取的结果变了。改为共享句柄之后，与 Python 示例的六个阶段全部一致。',
    },
    'fix-diff-mismatches': {
      title: '排查失败的用例',
      description: '按原因归类差异，找到相关的移植配方，然后重新运行暴露问题的用例。',
    },
    'verify-backend-execution': {
      title: '检查实际运行的是哪个后端',
      description: '把后端调用与调用方收到的内容对比，在通过的测试中找出静默回退、被跳过的工作和缺失的副作用。',
      example: '一个快捷键测试报告成功。跟踪记录却显示，它在注册按键之前就返回了，监听器什么也没有收到。',
    },
    'verify-benchmark-evidence': {
      title: '审计基准测试结果',
      description: '从原始样本重新计算中位数，指出缺少的基线，并按绝对和相对预算检查耗时与内存。',
      example: '五次运行每次都用了 99 ms，摘要却声称中位数是 19 ms，检查工具拒绝了这份摘要。改正中位数之后，它又指出超出了 30 ms 的预算。',
    },
    'verify-port-coverage': {
      title: '审计迁移覆盖率',
      description: '根据功能列表和测试数量重新计算完成百分比，看看哪些排除项、推迟的任务和跳过的测试没有算进去。',
    },
    'verify-upstream-drift': {
      title: '审查上游改动',
      description: '对比两个 Git 版本，跟踪 Rust 移植版如何处理每处改动。指出尚未处理的路径，以及缺失或被改动的证据文件。',
    },
    'verify-session-restore': {
      title: '重启后恢复工作区',
      description: '在退出、关闭窗口或用指定文件夹启动之后，对比保存的窗口与实际重新打开的工作区。',
      example: '两个项目都正确保存了，但移植版在退出后重新打开的是一个空白窗口。四种重启场景共八项检查，有一项没有通过。',
      source: 'VS Code 窗口恢复',
    },
    'verify-profile-isolation': {
      title: '让便携配置互不干扰',
      description: '当便携副本与显式指定的配置路径冲突时，检查设置和扩展状态由哪个安装读写。',
      example: '八份磁盘快照看起来都没有问题。访问日志却显示，第二份副本短暂读取过第一份副本的扩展设置。',
      source: 'VS Code 便携模式',
    },
    'verify-idle-work': {
      title: '发现空闲时的目录扫描',
      description: '对比小项目和大项目在空闲时的目录读取次数，并确认空闲的缓存仍然能响应更改。',
      example:
        '在五个空闲周期中，如果每个周期都完整重扫，四个目录会产生 20 次读取，64 个目录会产生 320 次。使用缓存的版本空闲时读取次数为零，并在刷新时发现了后来的更改。',
      source: 'Rust 文件监视器的轮询间隔',
    },
    'verify-child-processes': {
      title: '检查子进程的清理',
      description: '在成功、失败或取消之后，检查进程跟踪记录中有没有闪现的控制台窗口、退出过晚的进程和仍在运行的辅助进程。',
      example: '三个任务都返回了预期的回复。其中一个让控制台窗口闪了一下，另一个在取消 200 ms 之后仍有辅助进程在运行。只有一个通过检查。',
      source: 'Node.js 子进程行为',
    },
    'port-web-server': {
      title: '迁移 HTTP 服务',
      description: '一次移植一个路由，检查状态码、响应头、查询参数和错误响应。',
    },
    'port-partial-updates': {
      title: '验证部分更新',
      description: 'PATCH 请求之后读取保存的记录，检查字段被省略、清空或设为 false 时会发生什么。',
      example: '两边的八个模拟响应都返回了 204，却有两条记录不同。区分“字段缺失”和“显式的 null”之后，八条全部恢复一致。',
      source: 'Serde 如何区分字段是否存在',
    },
    'port-database-layer': {
      title: '迁移数据库访问',
      description: '检查 Rust 如何处理 null、数值类型、行的顺序和事务结果。',
    },
    'port-erp-reports': {
      title: '核对发票导出',
      description: '逐行比较并检查 CSV 格式，找出在总计中互相抵消的计费错误。',
    },
    'port-cli': {
      title: '保持 CLI 的约定不变',
      description: '保持帮助文本、退出码和输出流一致，因为有脚本依赖它们。',
    },
    'verify-native-install': {
      title: '检查安装后的 npm 包',
      description: '检查平台依赖和二进制文件。还可以选择做一次加载测试，确认安装的包选用了哪个后端。',
      example: '在同一台 Mac 上，无论有没有安装平台包，两次测试调用的答案都一样。没有安装平台包的那一次，悄悄改用了 JavaScript。',
      source: 'npm 平台依赖问题报告',
    },
    'port-python-bindings': {
      title: '保持 Python 的行为',
      description: '检查 Rust 扩展接受哪些调用，以及对共享列表的更改对 Python 调用方是否仍然可见。',
      example: '追加一项时，两个版本都返回 None，但只有 Python 版本保留了更改。改为从 Rust 返回共享列表之后，恢复了预期的行为。',
      source: 'PyO3 关于复制的讨论',
    },
    'verify-shadow-replay': {
      title: '只回放一次线上依赖的回复',
      description: '先检查每个发出的请求，再把录制的回复交给移植版，并找出第一个出现分歧的检查点。',
      example: '两个相同的提示词，在两次请求中产生了四个不同的回复。改动第一个提示词之后，回放在收到回复之前就停下了。',
    },
    'verify-sse-framing': {
      title: '在每个字节处切分，检查 server-sent events',
      description: '在 UTF-8 字符、换行符和事件分隔符内部切分流，检查交给调用方的事件。',
      example: '演示把一个螃蟹 emoji 切分到两次读取中。如果单独解码每个数据块，即使 HTTP 响应成功，事件也会损坏。',
    },
    'verify-retry-budget': {
      title: '检查速率限制和重试预算',
      description: '使用虚拟时钟，把 429 和 503 的重试与截止时间和尝试次数上限对比。',
      example: '两秒的 Retry-After 把第二次尝试推迟到 2,000 ms。五秒的延迟则超出了三秒的预算。',
    },
    'verify-cancellation': {
      title: '发现取消之后还在继续的工作',
      description: '分别在发出之前、退避期间和请求途中打断，统计调用方离开之后的任务和写入。',
      example: '一个迟到的成功响应在 700 ms 时到达。调用方取消之后，不应该留下任何任务或提交。',
    },
    'verify-schema-evolution': {
      title: '保留新版客户端添加的字段',
      description: '让未知字段、null 和新的枚举值往返经过一个强类型的中继，并拒绝格式错误的必填 ID。',
      example: '只复制已知字段的中继会丢掉一个嵌套对象，返回的 ID 却仍然正确。',
    },
    'verify-credential-scope': {
      title: '把凭据限制在预定的来源之内',
      description: '在同源重定向、更换主机、更换端口和另一个客户端这几种情况下，检查合成的授权标记。',
      example: '按照这项策略，重定向到同一主机的另一个端口时，必须去掉第一个客户端的标记。',
    },
    'verify-stream-memory': {
      title: '测量内存如何随流增长',
      description: '把流从 256 KiB 增加到 32 MiB，跟踪峰值分配、已消费的字节数和尚未释放的缓冲区。',
      example: '示例故意保留每个 4 KiB 的数据块。它可以交付全部字节，却仍然超出 256 KiB 的预算。',
    },
    'verify-http-platforms': {
      title: '对比三个操作系统上的 HTTP 行为',
      description: '在 Linux、macOS 和 Windows 上运行相同的响应字节，检查分块解码、被截断的正文和响应头查找。',
      example: '如果正文声明有四个字节，却只收到两个，测试框架会拒绝它。它还要求三个系统分别提供录制结果。',
    },
    'port-protobuf-relay': {
      title: '保留较新的 Protobuf 字段',
      description: '让较新的消息经过较旧的中继，检查中继转发或编辑消息之后还剩下什么。',
      example:
        '第一版 Rust 中继在 8 个用例中只有 2 个保留了选定的字段，修复之后 8 个全部通过。其中只有 4 个输出与 Python 的字节完全相同。带签名的消息可能需要另做字节检查。',
      source: 'Protobuf 未知字段',
    },
    'verify-message-streams': {
      title: '检查流式回答何时可以安全保存',
      description: '对比屏幕上显示的内容、流的结束方式，以及哪些消息写入了存储。',
      example:
        '一个在 message_stop 时保存的客户端，在 7 个离线用例中通过了 6 个，漏掉了一个迟到的过载错误。用 Anthropic Rust SDK 的 mock 一直读到流结束，7 个全部通过。',
      source: 'Anthropic Rust SDK',
    },
    'verify-client-recovery': {
      title: '发现重复的分页请求和过期的错误 ID',
      description: '暂停一次分页请求再恢复，统计每一次获取请求。检查重试之后最终的错误 ID，并确认诊断信息中没有合成的密钥。',
      example: '离线演示按顺序返回了全部五项，却请求了两次第二页，5 个用例中通过了 4 个。复用尚未完成的请求之后，5 个全部通过。',
    },
    'verify-agent-effects': {
      title: '发现重复的工具调用',
      description: '用离线的接收方测试不完整的参数、取消和重试，同时统计请求数和保存的订单数。',
      example:
        '接收方保存了一笔茶叶订单，但回复丢失了。换一个新的幂等键重试，订单就保存了两次。这个客户端在 12 个用例中通过了 9 个。复用同一个幂等键，并由接收方强制检查之后，12 个全部通过。',
    },
    'verify-stream-boundaries': {
      title: '检查流式文本',
      description: '在不同位置切分字节流，找出损坏的 UTF-8 字符和断开的换行符。',
      example: '在一个 emoji 内部的三种切分方式都损坏了文本。把不完整的字节留到下一次读取，三种都得到了修复。修复后的读取器通过了全部 17 种切分或投递方式。',
      source: 'GitHub Actions 流式输出问题报告',
    },
    'port-async-writes': {
      title: '恢复被中断的写入',
      description: '在每个字节边界处中断一次 Tokio 写入，检查同一个流上有没有丢失或重复的字节。',
      example: '我们在四个位置分别中断了一次五字节的写入。从头重试每次都会产生重复的字节，只发送剩余的字节则四次全部通过。',
      source: 'Tokio 取消行为',
    },
    'verify-json-ids': {
      title: '避免 JSON 中的大整数 ID 冲突',
      description: '跟踪标识符从 Rust 响应到 JavaScript 解析的全过程，检查有没有位数丢失、类型变化和冲突。',
      example:
        'Rust 发送了从 9,007,199,254,740,991 开始的三个连续整数，JavaScript 只读到两个不同的值。双方约定使用十进制字符串之后，三个 ID 都保住了。',
      source: 'JavaScript 安全整数',
    },
    'verify-job-retries': {
      title: '发现任务的重复副作用',
      description: '在测试环境中重放被中断的任务。即使任务成功完成，也要检查重试对接收方做了什么。',
      example: '八个任务都成功完成，模拟的通知服务却记录了十次投递。每个任务复用一个固定的幂等键，服务就能丢弃两次重复投递。',
      source: 'BullMQ 重试指南',
    },
    'verify-kafka-recovery': {
      title: '检查 Kafka 重启是否安全',
      description: '对比每个分区中已提交的偏移量和已完成的工作，找出消费者在崩溃之后可能跳过的消息。',
      example: '消息 11 先于消息 10 完成。如果在那时提交偏移量 12，重启后就会跳过消息 10。等两次写入都持久化之后再提交，就补上了这个缺口。',
      source: 'Rust Kafka 消费者提交',
    },
    'port-daily-schedules': {
      title: '让每日任务按当地时间运行',
      description: '对比一整年的计划运行时间，包括当地时间出现两次或消失的日期。',
      example: '在我们的 2026 年模拟中，纽约上午 9 点的任务有两天偏差了一小时。改用日历日而不是 24 小时间隔之后，365 天全部一致。',
      source: 'Chrono 日历运算',
    },
    'verify-file-identity': {
      title: '避免把不同的文件混为一谈',
      description: '回放录制的文件打开操作和监视器更新，检查缓存是否遵守所在卷对路径大小写的规则。',
      example: 'Lib.rs 和 lib.rs 的内容不同。无论先打开哪一个，缓存都会把它的内容同时用于两个文件名。',
    },
    'verify-save-outcomes': {
      title: '保护保存期间的编辑',
      description: '用户在异步写入期间继续输入时，检查保存的回复、未保存标记，以及重新打开后的字节。',
      example: '较早的一次保存把较新的编辑标记成了已保存。即使再保存一次，重新打开文件时看到的仍是旧文本。修复之后，22 个检查点全部通过。',
    },
    'verify-state-upgrades': {
      title: '恢复被中断的升级',
      description: 'ID 在两个存储中发生变化时，检查草稿和设置能否保留，包括部分写入、冲突和重启的情况。',
      example: '一次被中断的升级在新副本写完之前就删除了旧草稿。恢复测试在中断、重试和重复运行之后检查了两条记录。',
    },
    'verify-editor-behavior': {
      title: '对比录制的编辑器操作',
      description: '离线回放两个编辑器的跟踪记录，指出不同的编辑、超时，以及提供方本应返回数据却为空的结果。',
      example: '两个编辑器都报告编辑和保存成功。对于同样的选区，一个用 X 替换了 emoji，另一个保留了 emoji，并在后面加上了 X。',
    },
    'verify-extension-contracts': {
      title: '对比内置扩展',
      description: '在测试实际行为之前，先检查打包的清单：有没有缺失的扩展，命令、平台快捷键和设置默认值有没有变化。',
      example: '两个构建声明了同一个命令，但启用它和在命令面板中显示它的条件都变了。',
      source: 'VS Code 命令声明',
    },
    'verify-command-routing': {
      title: '跟踪一次按键如何经过插件',
      description: '跟踪焦点、命令覆盖和交给默认处理程序的过程，找出丢失或重复的编辑，以及移除之后仍在工作的处理程序。',
      example: '每个文本框最后的内容都符合预期。九个步骤中有一步暴露了问题：一个已经移除的处理程序仍在接收输入。',
    },
    'verify-stale-results': {
      title: '发现过期的搜索结果',
      description: '异步请求没有按顺序完成时，检查每次更新，找出影响较新请求的迟到结果、错误和清理操作。',
      example: '八个场景最终都停在正确的结果上。其中一个监听器在正确结果返回之前，短暂收到过一个较旧的结果。',
    },
    'verify-input-units': {
      title: '检查滚动和缩放',
      description: '在不同的显示缩放比例下对比滚轮和像素输入，按照选定的策略检查最终的滚动位置和缩放级别。',
      example: '全部 96 个输入都解码正确。按照选定的策略，仍有 16 个滚动位置和 16 个缩放级别不同。',
    },
    'verify-audio-cuts': {
      title: '定位剪辑点处的音频差异',
      description: '找出定位、裁剪或重采样之后第一个发生变化的 PCM 帧和声道。',
    },
    'verify-frame-reuse': {
      title: '检查缓存的视频帧',
      description: '对比像素、透明度和显示时间，找出过期的叠加层或缺失的停帧。',
    },
    'verify-keyframe-seeks': {
      title: '检查关键帧定位',
      description: '把 MP4 或 MOV 的定位索引与数据包时间戳对比，找出缺失的关键帧或错位的剪辑。',
    },
    'verify-parallel-exports': {
      title: '对比串行导出和并行导出',
      description: '在各个工作线程拼接输出的位置，找出缺失的帧、重复的帧和过期的叠加层。',
    },
    'verify-thumbnail-refresh': {
      title: '检查缩略图刷新',
      description: '发现图片被隐藏、打码或删除之后又重新出现的缓存预览。',
    },
    'verify-track-selection': {
      title: '检查选中的轨道',
      description: '用户没有勾选某条轨道时，核对启动了哪些解码器、导出了哪些文件。',
    },
  },
}
