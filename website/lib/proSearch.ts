import { securityChecks } from './proSecurity'
import { proSkills } from './proSkills'

export const PRO_SEARCH = {
  pro: {
    title: 'Rust Anything Pro',
    description: 'Migration skills, reports, pricing and billing',
    body: 'pricing cost billing teams coverage gaps shipping checkout case study migration reports skills 90 days WeChat Pay Alipay Visa Mastercard American Express Discover Apple Pay Google Pay',
  },
  security: {
    title: 'Pro Security checks and fixes',
    description: 'Local checks for permissions, private data, request handling and release files',
    body:
      'permissions revocation duplicate event sensitive logs security_list security_get ' +
      securityChecks.map((c) => c.name + ' ' + c.id).join(' '),
  },
  setup: { title: 'Set up Pro', description: 'Connect your MCP client', body: 'setup key license MCP client' },
  verify: { title: 'Verification', description: 'How each port is checked', body: 'verify ports fallback measurements' },
  skill: 'Rust Anything Pro skill',
  skills: proSkills.map(({ id, title, description }) => ({ id, title, description })),
}
