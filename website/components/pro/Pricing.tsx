import { securityChecks } from '../../lib/proSecurity'
import { proSkills } from '../../lib/proSkills'
import { CHECKOUT_URL, LAUNCH, PRO, TEAM_SEAT, WALLET_ZONES, type Period } from '../../lib/pro'
import { fill, withLocale } from '../../lib/locales'
import { CheckIcon } from '../site/icons'
import { Lights, Tree } from '../xmas/Xmas'
import PayWays, { PAY_TEXT } from './PayWays'

const secondary = 'mt-auto rounded-md border border-line px-3 py-3 text-center text-sm font-semibold hover:bg-brand-soft'
const plan = 'flex min-w-0 flex-col gap-4 bg-card p-5 pt-7! sm:p-6 md:row-span-5 md:grid md:grid-rows-subgrid md:p-4 xl:p-6'
const amount = 'font-display text-4xl font-semibold tracking-tight tabular-nums text-fg lg:text-5xl'
const per = 'ms-1 inline-block whitespace-nowrap md:max-lg:text-xs'
const link = 'font-medium text-fg underline underline-offset-4 hover:text-rust'

const PERIODS: Period[] = ['monthly', 'days90', 'yearly']
const PICK_90_DAYS = `if(${WALLET_ZONES}.test(Intl.DateTimeFormat().resolvedOptions().timeZone))document.getElementById('days90').checked=true`
const MONTHLY = 'group-has-[#days90:checked]:hidden group-has-[#yearly:checked]:hidden'
const SHOWN: Record<Period, string> = {
  monthly: `block ${MONTHLY}`,
  days90: 'hidden group-has-[#days90:checked]:block',
  yearly: 'hidden group-has-[#yearly:checked]:block',
}

export const PRICING_TEXT = {
  title: 'Rust Anything Pro pricing',
  note: 'USD. Monthly and yearly renew until you cancel. 90 days is one payment.',
  billing: 'Billing period',
  period: { monthly: 'Monthly', days90: '90 days', yearly: 'Yearly' },
  per: { monthly: '/ month', days90: '/ 90 days', yearly: '/ year' },
  regular: 'Regular price',
  christmas: 'Christmas price',
  withCode: 'With code',
  once: 'One payment by card, WeChat Pay or Alipay',
  free: {
    name: 'Free',
    license: 'MIT license',
    action: 'Start with the CLI',
    benefits: [
      'Record the original program’s behavior',
      'Compare outputs and run the gate locally',
      'Local MCP server and workflow skill',
      'No account required',
    ],
  },
  pro: {
    action: 'Continue to Polar',
    newTab: '(opens in a new tab)',
    benefits: [
      'One developer license for hosted MCP',
      'Is Rust worth it? Verdicts with speedup range and token cost',
      '{checks} security checks with suggested fixes',
      'All {skills} migration skills',
      'Unlimited crate lookups and porting recipes',
      'Claude Code, Codex, Cursor and VS Code',
    ],
    terms: {
      monthly:
        'Polar applies the code automatically for the first 100 people who use it. Keep {launch}/month while subscribed. That’s {launchYear} over 12 months before tax. Confirm at checkout. To pay with WeChat Pay or Alipay, choose 90 days.',
      days90:
        'Pay {days90} once and use Pro for 90 days. That’s {days90Month} a month before tax, and there is nothing to cancel. For WeChat Pay or Alipay, set your billing address on Polar to China, Hong Kong or Macao.',
      yearly:
        'Billed {yearly} annually. Twelve regular monthly payments total {monthlyYear}. If eligible, staying on the monthly Christmas price costs {launchYear} over 12 months. All totals before tax.',
    },
  },
  team: {
    name: 'Team',
    seats: '2–25 seats',
    per: '/ seat / month',
    note: 'We set up each seat’s key by hand for now, so Team starts with an email.',
    action: 'Email for a quote',
    benefits: ['Everything in Pro for each developer', 'One invoice for the team', 'Priority email support'],
  },
  enterprise: {
    name: 'Enterprise',
    seats: '26+ seats',
    note: 'For larger organizations that need a tailored plan.',
    action: 'Contact sales',
    benefits: ['Everything in Team', 'Pricing based on your developer count', 'Flexible seat changes across teams'],
  },
  maintainers: 'Maintain an open-source project? You may qualify for 12 months of Pro at no cost.',
  eligibility: 'Check eligibility',
  subscribed: 'Already have a key?',
  setup: 'Set up Pro',
  pay: PAY_TEXT,
}
export type PricingText = typeof PRICING_TEXT

function Benefits({ items }: { items: string[] }) {
  return (
    <ul className="mb-1 space-y-2.5 border-t border-line pt-4 text-sm leading-relaxed">
      {items.map((item) => (
        <li key={item} className="flex items-start gap-2.5">
          <CheckIcon className="mt-1 size-4 shrink-0 text-good" />
          {item}
        </li>
      ))}
    </ul>
  )
}

export default function Pricing({
  t = PRICING_TEXT,
  locale = 'en',
  start = 'monthly',
}: {
  t?: PricingText
  locale?: string
  start?: Period
}) {
  const values = {
    checks: String(securityChecks.length),
    skills: String(proSkills.length),
    launch: `$${LAUNCH.monthly}`,
    launchYear: `$${12 * LAUNCH.monthly}`,
    monthlyYear: `$${12 * PRO.monthly}`,
    days90: `$${PRO.days90}`,
    days90Month: `$${PRO.days90 / 3}`,
    yearly: `$${PRO.yearly}`,
  }
  return (
    <section id="pricing" aria-labelledby="pricing-title" className="group scroll-mt-24">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 id="pricing-title" className="font-display text-xl font-semibold tracking-tight sm:text-2xl">
            {t.title}
          </h2>
          <p className="mt-1 text-sm leading-relaxed text-muted">{t.note}</p>
        </div>
        <fieldset className="flex rounded-lg border border-line bg-card p-1 text-sm">
          <legend className="sr-only">{t.billing}</legend>
          {PERIODS.map((period) => (
            <label
              key={period}
              className="cursor-pointer rounded-md px-4 py-2 font-medium has-checked:bg-fg has-checked:text-bg has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-rust"
            >
              <input
                type="radio"
                name="billing"
                id={period}
                value={period}
                defaultChecked={period === start}
                className="sr-only"
              />
              {t.period[period]}
            </label>
          ))}
          <script dangerouslySetInnerHTML={{ __html: PICK_90_DAYS }} />
        </fieldset>
      </div>
      <div className="mt-4 overflow-hidden rounded-xl border border-line bg-card">
        <div className="grid gap-px bg-line md:grid-cols-2 lg:grid-cols-4">
          <section aria-labelledby="plan-free" className={plan}>
            <h3 id="plan-free" className="text-xl font-semibold">{t.free.name}</h3>
            <p className="text-sm text-muted">
              <span className={amount}>$0</span> <span className="ms-1">{t.free.license}</span>
            </p>
            <a className={`${secondary} block`} href={withLocale('/docs/introduction/quick-start', locale)}>
              {t.free.action}
            </a>
            <Benefits items={t.free.benefits} />
          </section>
          <section
            aria-labelledby="plan-pro"
            className={`${plan} relative group-has-[#days90:checked]:shadow-[inset_0_3px_var(--rust)] group-has-[#yearly:checked]:shadow-[inset_0_3px_var(--rust)]`}
          >
            <Lights className={MONTHLY} />
            <div className="flex flex-wrap items-center gap-3">
              <h3 id="plan-pro" className="text-xl font-semibold text-rust">Pro</h3>
              <span className={`rounded-full bg-brand-soft px-2.5 py-1 text-xs font-semibold ${MONTHLY}`}>{t.christmas}</span>
            </div>
            <div className="relative text-sm text-muted">
              <Tree className={MONTHLY} />
              <p className={SHOWN.monthly}>
                <span className="sr-only">{t.regular} </span>
                <s className="me-2 text-xl">${PRO.monthly}</s>
                <span className="sr-only">{t.christmas} </span>
                <span className={amount}>${LAUNCH.monthly}</span>
                <span className={per}>{t.per.monthly}</span>
              </p>
              <p className={`mt-1 ${SHOWN.monthly}`}>
                {t.withCode} <strong className="text-fg">{LAUNCH.code}</strong>
              </p>
              <p className={SHOWN.days90}>
                <span className={amount}>${PRO.days90}</span>
                <span className={per}>{t.per.days90}</span>
              </p>
              <p className={`mt-1 ${SHOWN.days90}`}>{t.once}</p>
              <p className={SHOWN.yearly}>
                <span className={amount}>${PRO.yearly}</span>
                <span className={per}>{t.per.yearly}</span>
              </p>
            </div>
            {PERIODS.map((period) => (
              <a
                key={period}
                href={CHECKOUT_URL[period]}
                target="_blank"
                rel="noopener noreferrer"
                aria-describedby="checkout-terms"
                className={`mt-auto rounded-md border border-transparent bg-rust px-3 py-3 text-center text-sm font-semibold text-white hover:underline dark:text-[#160a04] ${SHOWN[period]}`}
              >
                {t.pro.action} <span aria-hidden="true">↗</span>
                <span className="sr-only"> {t.pro.newTab}</span>
              </a>
            ))}
            <Benefits items={t.pro.benefits.map((item) => fill(item, values))} />
            <div id="checkout-terms" className="text-sm leading-relaxed text-muted">
              {PERIODS.map((period) => (
                <p key={period} className={SHOWN[period]}>{fill(t.pro.terms[period], values)}</p>
              ))}
            </div>
          </section>
          <section aria-labelledby="plan-team" className={plan}>
            <div className="flex flex-wrap items-center gap-3">
              <h3 id="plan-team" className="text-xl font-semibold">{t.team.name}</h3>
              <span className="rounded-full bg-brand-soft px-2.5 py-1 text-xs font-semibold">{t.team.seats}</span>
            </div>
            <div className="text-sm text-muted">
              <p>
                <span className={amount}>${TEAM_SEAT.monthly}</span>
                <span className="ms-1 inline-block">{t.team.per}</span>
              </p>
              <p className="mt-1">{t.team.note}</p>
            </div>
            <a
              href="mailto:hello@rustanything.ai?subject=Rust%20Anything%20Team%20quote"
              className={`${secondary} block`}
            >
              {t.team.action}
            </a>
            <Benefits items={t.team.benefits} />
          </section>
          <section aria-labelledby="plan-enterprise" className={plan}>
            <div className="flex flex-wrap items-center gap-3">
              <h3 id="plan-enterprise" className="text-xl font-semibold">{t.enterprise.name}</h3>
              <span className="rounded-full bg-brand-soft px-2.5 py-1 text-xs font-semibold">{t.enterprise.seats}</span>
            </div>
            <p className="text-base font-medium leading-snug md:self-center">{t.enterprise.note}</p>
            <a
              href="mailto:hello@rustanything.ai?subject=Rust%20Anything%20Enterprise"
              className={`${secondary} block`}
            >
              {t.enterprise.action}
            </a>
            <Benefits items={t.enterprise.benefits} />
          </section>
        </div>
        <PayWays t={t.pay} locale={locale} />
      </div>
      <div className="mt-5 flex flex-wrap justify-between gap-x-6 gap-y-3 text-sm leading-relaxed text-muted">
        <p>
          {t.maintainers} <a href="#maintainers" className={link}>{t.eligibility}</a>
        </p>
        <p>
          {t.subscribed} <a href={withLocale('/pro/setup', locale)} className={link}>{t.setup}</a>
        </p>
      </div>
    </section>
  )
}
