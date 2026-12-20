import { securityChecks } from '../../lib/proSecurity'
import { proSkills } from '../../lib/proSkills'
import { defineHead } from 'void'
import { LAUNCH, TEAM_SEAT } from '../../lib/pro'

export const head = defineHead(() => ({
  title: 'Pro',
  meta: [
    {
      name: 'description',
      content: `Explore ${securityChecks.length} local security checks with suggested fixes and ${proSkills.length} Rust migration skills. Compare Free, Pro ($${LAUNCH.monthly}/month at launch), Team ($${TEAM_SEAT.monthly}/seat/month by quote) and Enterprise.`,
    },
  ],
}))
