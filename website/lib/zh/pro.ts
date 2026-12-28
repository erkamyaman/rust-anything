import type { PAGE_TEXT } from '../../components/pro/ProPage'
import type { PricingText } from '../../components/pro/Pricing'
import type { BUDGET_TEXT } from '../../components/pro/SpeedBudget'
import type { SAMPLE_TEXT } from '../../components/pro/SampleVerdict'
import type { LOOKUP_TEXT } from '../../components/pro/LookupDemo'
import type { CHECKOUT_TEXT } from '../../components/pro/CheckoutExample'
import type { FAQ_TEXT } from '../../components/pro/Faq'
import type { SETUP_TEXT } from '../../components/pro/SetupGuide'
import type { SETUP_PAGE_TEXT } from '../../components/pro/SetupPage'
import type { PRO_FAQ } from '../proFaq'
import type { Sample } from '../proSample'

const button = { copied: '已复制', manual: '请选中后手动复制' }

export const page: typeof PAGE_TEXT = {
  title: '哪个函数值得移植到 Rust？',
  intro: '先在本地免费做性能分析。Rust Anything Pro 会根据已有的移植记录，估算加速比和 token 成本。',
  sample: '查看示例',
  measure: '免费测量',
  card: {
    title: 'Python 示例 · 62% 的时间花在一个函数上',
    free: '免费 CLI 给出的上限',
    pro: 'Pro 的估算',
    text: '2× 的目标落在估算范围之内。先对这个函数做基准测试。',
  },
  worth: {
    title: '得到了“值得进\u2060一\u2060步研究”的结论？',
    intro:
      '看看哪个函数有可能达到你的目标。这里有一个 Python 任务，可以[对比免费版和 Pro 的回答](#sample-answer)。如果免费 CLI 建议保留原实现，就到此为止。',
    points: [
      ['切合实际的加速范围：', '每个移植方案都有，低于实测上限，依据是你所用语言的移植记录。'],
      ['token 成本和通过率：', '依据规模相近的智能体移植记录，动手之前就知道预算。'],
      ['热点函数、整个 CLI 应用或 HTTP 服务端：', '评估整个应用时，还会算上运行时的启动时间和内存。'],
      ['名称留在本地：', '只发送 u1 这样的引用编号、数字和公开的包名。'],
    ],
    start: '先免费运行 `rust-anything worth-it . -- python3 bench.py`。把 `--` 后面的命令换成你自己的工作负载。',
    privacy:
      'Pro 的估算只用到匿名的引用编号、大小、运行时间占比和公开的包名。代码、文件名和函数名都留在本地，发送之前可以先检查请求内容。有些语言的移植记录还太少，无法给出估算。',
    how: '结论是怎么得出的',
    assess: '在 Rustify 中评估',
    alt: 'Rustify 显示一个示例 Python 项目的 Pro 评估结果',
    caption: 'Rustify 的 Assess（评估）页面，使用示例数据。[观看演示](/brand/rustify-assess.gif)',
  },
  also: 'Pro 还包含 [{skills} 个迁移技能](#skills)和 [{checks} 项本地安全检查](#security)。',
  http: {
    title: '换一个 HTTP 客\u2060户\u2060端，会改变什么？',
    text: [
      '向 Pro 询问 Axios 在 Rust 中的替代品。它推荐 Reqwest，同时指出一处差异：这处差异可能改变你的应用处理失败请求的方式。',
      '先对比按建议修改前后的响应，再在本地运行同一项检查。',
    ],
    skills: '浏览全部 {skills} 个技能',
    study: '查看结账案例',
  },
  after: {
    title: '付款之后',
    text: '从 Polar 获取许可证密钥，在本地配置 MCP 客户端，然后查询一个包，确认已经可以使用。',
    steps: '查看设置步骤',
    portal: '客户门户（英文）',
  },
  help: {
    title: '对 Pro 有疑问？',
    text: 'Rust Anything 由 [Erkam Yaman](/about) 开发。产品或账单方面的问题，请发邮件到 [hello@rustanything.ai](mailto:hello@rustanything.ai)，邮件中不要附上许可证密钥。',
  },
}

export const pricing: PricingText = {
  title: 'Rust Anything Pro 价格',
  note: '以美元计价。按月和按年会自动续费，直到你取消；90 天是一次性付款，不会续费。',
  billing: '付费周期',
  period: { monthly: '按月', days90: '90 天', yearly: '按年' },
  per: { monthly: '/ 月', days90: '/ 90 天', yearly: '/ 年' },
  regular: '原价',
  christmas: '圣诞价',
  withCode: '优惠码',
  once: '一次性付款，支持国际银行卡、微信支付和支付宝',
  free: {
    name: '免费版',
    license: 'MIT 许可证',
    action: '开始使用 CLI',
    benefits: ['录制原程序的行为', '在本地比较输出并运行门禁', '本地 MCP 服务器和工作流技能', '不需要注册账号'],
  },
  pro: {
    action: '前往 Polar 付款',
    newTab: '（在新标签页中打开）',
    benefits: [
      '托管 MCP 服务器的许可证，限一位开发者使用',
      '值得用 Rust 吗？给出结论、加速范围和 token 成本',
      '{checks} 项安全检查，附修复建议',
      '全部 {skills} 个迁移技能',
      '不限次数查询 crate 和移植配方',
      '支持 Claude Code、Codex、Cursor 和 VS Code',
    ],
    terms: {
      monthly:
        '优惠码限前 100 人使用，在 Polar 上自动生效。只要订阅不中断，就一直是每月 {launch}，12 个月共 {launchYear}（不含税）。请在付款页面确认。想用微信支付或支付宝，请选择 90 天。',
      days90:
        '一次性支付 {days90}，可使用 Pro 90 天，相当于每月 {days90Month}（不含税），不会自动续费，也不用取消。使用微信支付或支付宝时，请在 Polar 上把账单地址（Billing address）设为中国内地、香港或澳门。',
      yearly:
        '按年付款，每年 {yearly}。按月付款的话，原价 12 个月共 {monthlyYear}；如果符合条件并一直保持圣诞价，12 个月共 {launchYear}。以上金额均不含税。',
    },
  },
  team: {
    name: '团队版',
    seats: '2–25 个席位',
    per: '/ 席位 / 月',
    note: '目前每个席位的密钥都由我们手动开通，所以团队版请先发邮件联系。',
    action: '发邮件询价',
    benefits: ['每位开发者都有 Pro 的全部内容', '整个团队一张账单（Invoice）', '优先邮件支持'],
  },
  enterprise: {
    name: '企业版',
    seats: '26 个席位起',
    note: '适合需要定制方案的大型组织。',
    action: '联系销售',
    benefits: ['团队版的全部内容', '按开发者人数定价', '可在团队之间灵活调整席位'],
  },
  maintainers: '你在维护开源项目吗？符合条件的话，可以申请免费使用 Pro 12 个月。',
  eligibility: '查看条件',
  subscribed: '已经有密钥了？',
  setup: '设置 Pro',
  pay: {
    every: 'Pro 的所有方案都支持',
    also: '90 天方案还支持',
    names: {
      visa: 'Visa',
      mastercard: '万事达卡 Mastercard',
      amex: '美国运通 American Express',
      discover: 'Discover',
      'apple-pay': 'Apple Pay',
      'google-pay': 'Google Pay',
      'wechat-pay': '微信支付',
      alipay: '支付宝',
    },
    note: '设备和浏览器支持时，会显示 Apple Pay 和 Google Pay。微信支付和支付宝仅限中国内地、香港和澳门的用户使用，而且不能自动续费，所以请选择 90 天。',
    how: {
      title: '用支付宝或微信支付购买',
      steps: [
        '选择 90 天，点击“前往 Polar 付款”。付款页面是英文的。',
        '填写邮箱（Email），把账单地址（Billing address）的国家/地区选为 China（香港、澳门用户选择所在地区）。',
        '选择 Alipay（支付宝）或 WeChat Pay（微信支付），点击 Pay now，按提示完成付款。',
        '复制付款后显示的许可证密钥，然后按照[设置步骤](/pro/setup)连接你的智能体。',
      ],
    },
  },
}

export const budget: typeof BUDGET_TEXT = {
  title: '只移植一个函数，能达到目标吗？',
  intro: '填入一次典型运行的性能分析结果，或者先试试示例。计算只在你的浏览器中进行。',
  share: '这个函数的耗时占比',
  goal: '整次运行的目标加速比',
  aim: ['这个函数需要加速', ''],
  tooSmall: '只移植一个函数还不够。',
  why: '假设一次运行耗时 100 ms，这个函数就必须从 {share} ms 降到大约 {budget} ms。先对它做基准测试，再移植更多代码。',
  whyNot:
    '假设一次运行耗时 100 ms，程序的其余部分已经占去 {rest} ms，达到或超过了总共 {total} ms 的预算。请先对更大范围的代码做性能分析。',
  assumes: '这里假设其余部分的耗时不变，并且调用 Rust 没有额外开销。',
  compare: '对比免费版和 Pro 的估算 →',
  measure: '用免费 CLI 测量 →',
  copy: '复制评审记录',
  copied: '已复制评审记录',
  manual: '供手动复制的评审记录',
  brief: {
    title: 'Rust 迁移评审 · 仅为假设场景',
    scenario: '一个函数占运行时间的 {share}%。整次运行的目标是 {goal}×。',
    assumes: '假设其余部分的耗时不变，并且没有额外的调用开销。',
    possible: '以 {target}× 为目标，对这个函数做基准测试。上线之前，重新测量完整的工作负载并比较输出。',
    impossible: '单靠这个函数达不到目标。移植之前，请先对更大范围的代码做性能分析。',
    stop: '如果行为发生变化，或者完整的工作负载达不到目标，就停下来。',
  },
}

export const sampleText: typeof SAMPLE_TEXT = {
  title: '同一次测量：免费版与 Pro',
  question: '问题',
  free: '免费 CLI',
  answered: '回答日期：{date}。',
  guide: '如何估算成本和加速比',
  plans: '比较 Pro 方案',
  target: '免费检查你的加速目标',
}

export const sample: Sample = {
  date: '2026 年 12 月 20 日',
  input: '一个耗时 8.4 秒的 Python 任务，其中一个函数占运行时间的 62%，另一个占 18%。目标是让整次运行的速度达到原来的 1.3 倍。',
  note: '测量数据是虚构的，Pro 一列是线上服务针对这些数据给出的回答。',
  rows: [
    ['结论', '值得进一步研究', '部分值得：移植第一个函数'],
    ['整次运行，移植第一个函数', '最多 2.63x', '1.35x 到 2.28x'],
    ['整次运行，两个都移植', '最多 5.00x', '1.51x 到 3.63x'],
    ['智能体 token，第一个函数', '0.3M 到 3.9M，所有语言', '0.37M 到 4.6M，同等大小的 Python 文件'],
    ['有记录的移植中，一致且更快的', '32 次中有 21 次，所有语言', 'Python：12 次中有 10 次'],
    ['什么时候停止', '由你决定', '用到 4.6M token，或者第二轮之后仍有超过 20% 的用例不一致'],
  ],
  limit:
    'Pro 没有给出第二个函数的 token 成本，因为它所在的文件比有记录的任何文件都小。换成 TypeScript 时，同样的数字得到的回答是“not enough evidence yet”（证据不足）。',
}

export const lookup: typeof LOOKUP_TEXT = {
  run: '本地 MCP 运行 · 2026 年 12 月 18 日',
  intro: 'Axios 会拒绝 2xx 以外的所有响应。查询结果指向下面这项检查：只有 `status().is_success()` 在每个响应上都与 Axios 一致。',
  inspect: '查看查询结果',
  about:
    '我们用测试账号在本地运行了 Pro 服务器。每处差异都会注明有没有录制的检查作为依据（`verified`）。在目录中，这个条目整体标记为{state}。',
  reviewed: '已审查',
  unreviewed: '未审查',
  saved: '保存下来的查询 JSON',
  question: '哪些响应算作错误？',
  compared: '我们另外做了一项检查，对比 Axios {axios} 和 Reqwest {reqwest}。',
  match: '一致',
  and: ' 和 ',
  result: '按建议修改之后，仍然会接受 {remaining}。改为检查 2xx 之后，全部 {n} 个响应都与 Axios 一致。',
  details: '查看每个结果并重新运行',
  table: 'HTTP 状态码的判定结果',
  legend:
    'Raw 使用 `send()`，Fix 加上了 `error_for_status()`。我们只比较了成功与出错的判定。302 响应没有 Location 头。重定向链、JSON 解析和错误详情没有测试。',
  rerun: '在装有 Rust 和 Node.js 的环境中检出仓库，就能免费运行这项检查。',
  source: '测试源码',
  results: '结果 JSON',
  axios: 'Axios 错误处理文档',
  reqwest: 'Reqwest 文档',
  verifier: '看免费的校验工具如何发现一个被改动的响应',
}

export const checkout: typeof CHECKOUT_TEXT = {
  kind: '案例 · 结账服务',
  title: '在免运费门槛上抓到一个错误',
  story: [
    '在这个模拟的结账流程中，**订单满 $50 免运费**。Rust 重写版把 `>=` 写成了 `>`。两笔录制的订单和另外 20 次比较全部通过，因为没有一笔正好落在门槛上。',
    '我们在迁移评审技能中写明了这个门槛。它指出缺少一个用例：正好 $50 的订单。用免费 CLI 回放这笔订单，就暴露出多收的 $5 运费。',
    '修复之后，三笔订单和另外 21 次比较全部一致。重新引入这个错误，新的测试就会失败。',
  ],
  report: '示例报告（英文 PDF，3 页）',
  run: '用免费 CLI 运行',
  table: '不同订单金额的运费',
  scope: '美元 · TypeScript 到 Rust',
  head: ['订单金额', '原实现', '第一版移植', '修复后'],
  free: '免运费',
  error: '错误',
  note: 'Rust Anything v6.0.0 · 合成输入。这项检查只涵盖运费计算。',
}

export const faqText: typeof FAQ_TEXT = {
  title: '购买前须知',
  maintainers: '开源维护者',
  apply: '可以申请免费使用 Pro 12 个月，只要仍然符合条件就可以续期。满足下面任意一项即可申请。',
  needs: [
    '你维护的仓库在 GitHub 上至少有 1,000 个 Star',
    '在 npm、PyPI、crates.io 或类似平台上每月有 50,000 次下载',
    '最近 12 个月内，有 10 位外部贡献者的 pull request 被合并',
    '在基金会项目或编程语言项目中担任公开列名的维护者',
  ],
  action: '附上仓库链接申请',
}

export const questions: typeof PRO_FAQ = [
  {
    q: 'Pro 比免费 CLI 多了什么？',
    a: '免费 CLI 可以测量一次运行、录制原实现、比较移植版并运行门禁。Pro 增加了：根据移植记录给出的[切合实际的加速范围和 token 成本](/pro#worth-it)、为 npm 和 PyPI 包[查找对应的 Rust crate](/pro#lookup)、供编程智能体使用的[迁移技能](/pro#skills)，以及[本地安全检查](/pro#security)。',
  },
  {
    q: '验证移植版需要 Pro 吗？',
    a: '不需要。免费 CLI 会录制行为、比较输出并运行门禁，你也可以自己添加任何测试输入。Pro 增加的是一些专门的工作流，用来检查业务规则和准备报告。改动仍然需要你自己审查，并[检查最终的行为](/verify)。',
  },
  {
    q: '哪些语言能得到加速范围？',
    a: 'Python 和 JavaScript 或 TypeScript。要给出范围，你所用的语言至少需要五个不同函数的移植记录。Go、Ruby 和 Java 目前还不够，所以 Pro 会回答“证据不足”，而不是猜测。[免费测量](/docs/concepts/worth-it)对它们同样有效。',
  },
  {
    q: '有免费试用吗？',
    a: '没有。请先用免费的 `rust-anything worth-it`。如果它建议保留原实现，你就不需要 Pro。',
  },
  {
    q: 'Pro 能和 Rustify 一起用吗？',
    a: '可以。在 Rustify 的 Assess（评估）页面保存密钥，然后点击 Score with Pro（用 Pro 评分），就能看到一个项目是否值得用 Rust：结论、切合实际的加速范围，以及每个移植方案的 token 成本。函数名和文件名留在你的电脑上。[查看设置方法](/pro/setup#rustify)。',
  },
  {
    q: '报告通过了，就说明迁移完成了吗？',
    a: '通过只说明你运行过的那些比较没有问题。报告会把一致的结果与已接受的差异、跳过的用例和缺少的证据分开列出。切换流量之前，请审查剩余的风险，测量还有多少调用在使用原实现，并[测试你的回滚方案](/docs/guides/rollout)。',
  },
  {
    q: 'Pro 涵盖我用到的依赖吗？',
    a: '托管的索引涵盖 npm 和 PyPI 包。有些包在 Rust 中没有直接对应的替代品。如果某个依赖会影响你的决定，请在购买之前[询问是否涵盖](mailto:hello@rustanything.ai?subject=Pro%20package%20coverage)。',
  },
  {
    q: 'Pro 服务器会收到什么？',
    a: '你的客户端会发送用于验证的许可证密钥，以及包名、搜索词之类的工具参数。缺口检测和报告生成都在本地运行。请不要把录制数据、数据库快照和许可证密钥写进提示词或搜索词。你所用的智能体服务商有自己的数据政策。下载的技能会在 SKILL.md 中带有一个简短的许可证编号，绝不会包含你的姓名或邮箱。免费 CLI 不需要账号，也不发送任何内容。详见[隐私页面（英文）](/privacy)。',
  },
  {
    q: '可以用哪些方式付款？',
    a: 'Pro 的所有方案都支持 Visa、万事达卡、美国运通和 Discover。设备和浏览器支持时，Polar 还会显示 Apple Pay、Google Pay 和 Link。账单地址在中国内地、香港或澳门时，90 天方案还可以使用微信支付和支付宝。这两种方式只能用于单次付款，所以 Polar 不会在按月和按年的方案中显示它们。',
  },
  {
    q: '90 天到期之后会怎样？',
    a: '不会再扣款，密钥也会随之失效。想继续使用，可以再买一次 90 天，并改用付款后 Polar 显示的密钥；也可以选择自动续费的方案。',
  },
  {
    q: '付款、税费和取消由谁处理？',
    a: 'Polar 负责收款并提供账单（Invoice）。付款之前，请在 Polar 上确认方案、总额以及其中包含的税费。按月和按年的方案会自动续费，直到你通过收据中的账单链接或[客户门户](https://polar.sh/rust-anything/portal)取消；取消后，已付费的期间内仍可使用。退款问题请发邮件给我们，并附上订单编号。详见[条款（英文）](/terms)。',
  },
]

export const setupPage: typeof SETUP_PAGE_TEXT = {
  title: '设置 Rust Anything Pro',
  intro: '把你的智能体连接到托管的 MCP 服务器。许可证密钥用来验证发往 Rust Anything Pro 的请求。',
  stuck: '遇到问题？',
  help: [
    '**提示 Unauthorized（未授权）？**请确认你的订阅仍然有效，或者 90 天还没有到期，并且客户端能读取到密钥。从桌面快捷方式打开的应用，环境变量可能与终端不同。',
    '**找不到服务器？**请检查客户端配置，然后重启客户端。免费 CLI 的本地服务器与托管的 Pro 服务器是两回事。',
    '需要帮助时，请把客户端名称和错误信息发到 [hello@rustanything.ai](mailto:hello@rustanything.ai)，不要附上密钥。',
    '[返回 Pro 和价格](/pro)',
  ],
}

export const setup: typeof SETUP_TEXT = {
  key: {
    title: '1. 从 Polar 获取密钥',
    text: '使用付款后显示的密钥，或者打开[客户门户]({portal})查看。不要让它出现在聊天、截图或客服邮件中。下面的示例只引用密钥，不包含密钥本身。',
  },
  client: {
    title: '2. 在本地配置客户端',
    text: '选择你的客户端。示例中的变量引用请保持原样。',
    shell: '如何在 Bash 或 Zsh 中设置密钥',
    shellText:
      '在别人看不到的终端中运行下面的命令。在不显示输入内容的提示符后粘贴密钥，然后按回车。从同一个 shell 启动客户端。每次打开新的 shell 会话都要重复一次。',
    note: '在启动客户端的环境中，把 {env} 设为你的密钥，然后从该环境重启客户端。不要让密钥出现在 shell 历史记录或项目文件中。',
    copy: '复制 {client} 的设置',
    clients: [
      {
        where: '在终端中运行（Bash 或 Zsh）',
        note: '请保留单引号，这样命令保存的是变量引用。在 Claude Code 中用 /mcp 检查。',
      },
      { where: '在终端中运行', note: '运行 codex mcp list，确认服务器已启用。' },
      {
        where: '合并到 ~/.cursor/mcp.json',
        note: '保留 mcpServers 中的其他条目。在 Cursor 的 MCP 设置中检查服务器。',
      },
      {
        where: '在运行 Copilot 的主机上，合并到 ~/.copilot/mcp-config.json',
        note: '在 VS Code 中使用 GitHub Copilot 时，请在运行 Copilot 的主机上设置该变量。如果设置了 COPILOT_HOME，就改用其中的 mcp-config.json。保留 mcpServers 中的其他条目，然后开始新的 Copilot 会话。',
      },
    ],
  },
  check: {
    title: '3. 做一次真实的查询',
    text: '让你的智能体运行这段提示词。',
    copy: '复制提示词',
    after: '在工具调用历史中，应该能看到一次对 `{name}` 的 `crate_lookup` 调用，并且显示成功。只有模型自己的回答，不能说明已经连接成功。',
  },
  security: {
    title: '在本地运行一项安全检查',
    text: '先从[发票示例](/pro#security)开始。安全检查使用单独的一组工具，需要 Python 3.11 或更新版本。',
    copy: '复制安全检查提示词',
    after: [
      '用 `security_get` 下载列出的每个路径，从 offset 0 开始，按 `next_offset` 继续下载，直到它为 null。对照清单核对每个文件的字节数和 SHA-256，然后把这些文件一起保存到一个新的私有文件夹。',
      '先阅读 `GUIDE.md` 和脚本，再在该文件夹中运行合成示例。有问题的移植版应该被查出一次未授权的写入，修复后的移植版应该在全部八个用例上一致。不要把你自己的日志、凭据和抓取的数据放进聊天。',
    ],
  },
  skills: {
    title: '安装一个迁移技能',
    text: '从[技能目录](/pro#skills)中选择一项任务。可以先用这段提示词，查看迁移评审技能包含哪些文件。',
    copy: '复制技能提示词',
    after: [
      '已经在用 [Actionbook Rust Skills](https://github.com/actionbook/rust-skills)？让 Pro 服务器用 `{"rust_skill":"m01-ownership"}` 调用 `skills_list`，就能找到适合所有权修复的检查。可以试试 [verify-ownership](/pro#verify-ownership)，看两个句柄是否仍然共享写入。这个筛选只需要技能名称。',
      '让你的智能体用 `skill_get` 下载列出的文件，按每个 `next_offset` 继续下载，直到它为 null，并对照清单核对文件大小和 SHA-256。把这些文件一起保存到你的私有技能目录。运行任何脚本之前，请先阅读说明。',
      '迁移评审需要 Rust Anything v6 和 Python 3.11 或更新版本。请在本地运行，不要把原始录制数据放进聊天。可以先用合成数据试试[结账示例](/docs/introduction/quick-start#reproduce-the-checkout-example)。',
    ],
  },
  rustify: {
    title: '在 Rustify 中使用 Pro',
    text: [
      '在 [Rustify](/docs/guides/rustify) 中打开 **Assess**（评估，⌘5），把密钥粘贴到 **Pro key** 栏，点击 **Save key**（保存密钥）。先测量一个工作负载，再点击 **Score with Pro**（用 Pro 评分），就能看到结论、切合实际的加速范围和每个移植方案的 token 成本。',
      'Rustify 把密钥保存在你的设置文件夹中（Mac 上是 `~/Library/Application Support/rustify/pro-key`），只有你能读取。点击 **Forget key**（移除密钥）会把它删除。测量和移植都在本地进行，而且免费。只有点击 **Score with Pro** 时才会发送密钥，一起发送的是引用编号（u1、d1……）、数字和公开的包名。**Show what is sent**（显示发送内容）会先把请求内容显示出来。',
      '如果你在第 2 步中把 Pro 服务器加到了 Claude Code 或 Codex 的用户级配置，Rustify 为移植启动的编程工具也可以使用它。',
    ],
  },
  button,
}
