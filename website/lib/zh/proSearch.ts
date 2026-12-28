import type { PRO_SEARCH } from '../proSearch'
import { security } from './proSecurity'
import { catalog } from './proSkills'

export const PRO_SEARCH_ZH: typeof PRO_SEARCH = {
  pro: {
    title: 'Rust Anything Pro',
    description: '加速范围、迁移技能、价格和付款方式',
    body: '价格 费用 购买 付款 支付 支付宝 微信支付 微信 银行卡 信用卡 按月 90 天 按年 订阅 续费 取消 退款 发票 团队版 企业版 加速比 token 成本 案例 迁移技能 Alipay WeChat Pay Visa Mastercard Apple Pay Google Pay pricing',
  },
  security: {
    title: 'Pro 安全检查与修复',
    description: '在本地检查权限、私有数据、请求处理和发布文件',
    body: '安全 权限 会话 重放 日志 security_list security_get ' + Object.entries(security.names).flat().join(' '),
  },
  setup: { title: '设置 Pro', description: '连接你的 MCP 客户端', body: '设置 密钥 许可证 客户端 setup key MCP Claude Code Codex Cursor VS Code' },
  verify: { title: '如何验证（英文）', description: '每个移植是如何检查的', body: '验证 校验 回退 测量 verify' },
  skill: 'Rust Anything Pro 技能',
  skills: Object.entries(catalog.skills).map(([id, { title, description }]) => ({ id, title, description })),
}
