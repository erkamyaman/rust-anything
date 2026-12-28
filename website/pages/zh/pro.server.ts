import { defineHead } from 'void'
import { securityChecks } from '../../lib/proSecurity'
import { proSkills } from '../../lib/proSkills'
import { LAUNCH, PRO } from '../../lib/pro'

export const head = defineHead(() => ({
  title: 'Rust Anything Pro 价格与迁移评估，支持支付宝和微信支付',
  meta: [
    {
      name: 'description',
      content: `加速范围和 token 成本估算、${proSkills.length} 个迁移技能、${securityChecks.length} 项安全检查。一次性支付 $${PRO.days90} 可用 90 天，支持支付宝、微信支付和国际银行卡；也可以按月付款，每月 $${LAUNCH.monthly} 起。`,
    },
  ],
}))
