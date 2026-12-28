import { securityChecks } from '../../lib/proSecurity'
import { proSkills } from '../../lib/proSkills'
import { defineHead } from 'void'
import { LAUNCH, PRO } from '../../lib/pro'

export const head = defineHead(() => ({
  title: 'Rust Anything Pro pricing and migration estimates',
  meta: [
    {
      name: 'description',
      content: `Speedup and token estimates, ${proSkills.length} migration skills and ${securityChecks.length} security checks. From $${LAUNCH.monthly}/month, or $${PRO.days90} once for 90 days with card, WeChat Pay or Alipay.`,
    },
  ],
}))
