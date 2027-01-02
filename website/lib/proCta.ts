import { COMPANY_PACK, LAUNCH, PRO } from './pro'

export interface ProCta {
  text: string
  href: string
  label: string
}

const price = `$${PRO.days90} once for 90 days, or $${LAUNCH.monthly} a month.`

const estimate: ProCta = {
  text: `The measurement on this page is free. Pro turns it into a realistic speedup range and a token budget, based on recorded ports. ${price}`,
  href: '/pro#sample-answer',
  label: 'See a sample answer',
}
const plans: ProCta = {
  text: `Pro is $${PRO.days90} once for 90 days, with nothing to cancel, or $${LAUNCH.monthly} a month.`,
  href: '/pro#pricing',
  label: 'See the plans',
}
const crates: ProCta = {
  text: 'Everything on this page is free. Pro can look up the Rust crate for each package you import and tell you what behaves differently.',
  href: '/pro#lookup',
  label: 'See a package lookup',
}
const handover: ProCta = {
  text: `Is your team new to Rust? With the company pack, your coding agent writes a handover while it ports: how the program behaves, where Rust differs and why. $${COMPANY_PACK} once.`,
  href: '/companies',
  label: 'See the company pack',
}

const CTAS: Record<string, ProCta> = {
  '/docs/migrate/incremental-rewrite': handover,
  '/docs/migrate/rewrite-in-rust': handover,
  '/docs/whole-apps/lift': handover,
  '/docs/whole-apps/overview': handover,
  '/docs/agents/claude-code': estimate,
  '/docs/agents/codex': estimate,
  '/docs/compare/rust-vs-c': plans,
  '/docs/compare/rust-vs-javascript': plans,
  '/docs/compare/rust-vs-python': plans,
  '/docs/concepts/analyze': estimate,
  '/docs/concepts/go': estimate,
  '/docs/concepts/worth-it': plans,
  '/docs/migrate/ai-rewrite-cost': plans,
  '/docs/migrate/cost-and-speedup': plans,
  '/docs/migrate/port-checker': crates,
  '/docs/concepts/port': crates,
  '/docs/guides/porting': crates,
  '/docs/languages/python': crates,
  '/docs/languages/typescript': crates,
  '/docs/guides/rollout': {
    text: 'You can do this with the free CLI. Pro adds a migration review that looks for missing inputs around business rules and writes a report you can print.',
    href: '/pro#case-study',
    label: 'See the checkout example',
  },
  '/docs/whole-apps/servers': {
    text: 'Recording and replay are free. Pro adds agent skills for moving an HTTP service route by route, partial updates and database access.',
    href: '/pro#port-web-server',
    label: 'See the service skills',
  },
  '/docs/whole-apps/record-replay': {
    text: 'Recording and replay are free. Pro adds an agent skill for keeping help text, exit codes and output streams stable.',
    href: '/pro#port-cli',
    label: 'See the CLI skill',
  },
}

const post: ProCta = {
  ...estimate,
  text: `The tool in this post is free. Pro tells you if Rust is worth it for your own code: a realistic speedup range and the token cost. ${price}`,
}

export const proCtaFor = (path: string): ProCta | undefined => CTAS[path] ?? (path.startsWith('/blog/') ? post : undefined)
