import { useState } from 'react'
import { CHECKOUT_URL } from '../../lib/pro'

type Billing = 'monthly' | 'yearly'

const PRO = { monthly: 19, yearly: 190 }
const TEAM_SEAT = { monthly: 15, yearly: 150 }
const EARLY = 9


const LAUNCH_CODE = 'LAUNCH9'

function LaunchCode() {
  const [copied, setCopied] = useState(false)
  return (
    <div className="mt-4 rounded-md border border-dashed border-rust/60 px-4 py-3 text-center">
      <p className="text-sm">
        Launch price: <s className="text-muted">${PRO.monthly}</s>{' '}
        <span className="font-semibold">${EARLY} a month</span>, for as long as you stay subscribed.
      </p>
      <button
        type="button"
        onClick={() =>
          navigator.clipboard?.writeText(LAUNCH_CODE).then(
            () => {
              setCopied(true)
              setTimeout(() => setCopied(false), 1800)
            },
            () => {},
          )
        }
        aria-label={`Copy the code ${LAUNCH_CODE}`}
        className="mt-2 inline-flex items-center gap-3 rounded-[3px] border border-rust/60 bg-rust/10 px-4 py-2 font-mono text-base font-semibold tracking-wider text-fg hover:bg-rust/20"
      >
        {LAUNCH_CODE}
        <span className="font-sans text-xs font-normal tracking-normal opacity-60">{copied ? 'Copied' : 'Copy'}</span>
      </button>
      <p className="mt-2 text-xs text-muted">Paste it at checkout. Monthly plan, first 100 people.</p>
    </div>
  )
}

function Check() {
  return (
    <svg aria-hidden="true" viewBox="0 0 16 16" className="mt-[3px] h-3.5 w-3.5 shrink-0 text-rust">
      <path d="M3 8.5l3 3 7-7" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  )
}

function Features({ items }: { items: string[] }) {
  return (
    <ul className="mt-5 space-y-2 text-sm">
      {items.map((item) => (
        <li key={item} className="flex gap-2.5">
          <Check />
          <span>{item}</span>
        </li>
      ))}
    </ul>
  )
}

function Price({ amount, unit, big }: { amount: number; unit: string; big?: boolean }) {
  return (
    <p className="mt-5 flex items-baseline gap-1.5">
      <span className={`font-display font-semibold tracking-[-0.02em] ${big ? 'text-5xl' : 'text-4xl'}`}>${amount}</span>
      <span className="text-sm text-muted">{unit}</span>
    </p>
  )
}

const secondaryButton =
  'block rounded-[3px] border border-line px-4 py-2.5 text-center text-sm font-medium hover:bg-brand-soft'

export default function Pricing() {
  const [billing, setBilling] = useState<Billing>('monthly')
  const yearly = billing === 'yearly'

  return (
    <section aria-labelledby="pricing-title" className="mt-14 scroll-mt-24">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 id="pricing-title" className="scroll-mt-24 font-display text-2xl font-semibold tracking-[-0.01em] sm:text-3xl">
            Pricing
          </h2>
          <p className="mt-1.5 text-sm text-muted">The CLI stays free. Pro is for the agent that writes your port.</p>
        </div>
        <div role="radiogroup" aria-label="Billing period" className="inline-flex rounded-lg border border-line p-0.5 text-sm">
          {(['monthly', 'yearly'] as const).map((b) => (
            <button
              key={b}
              type="button"
              role="radio"
              aria-checked={billing === b}
              onClick={() => setBilling(b)}
              className={`rounded-md px-3 py-1.5 transition-colors ${
                billing === b ? 'bg-fg font-medium text-bg' : 'text-muted hover:text-fg'
              }`}
            >
              {b === 'monthly' ? 'Monthly' : 'Yearly, 2 months free'}
            </button>
          ))}
        </div>
      </div>

      <div className="mt-6 grid gap-4 md:grid-cols-[1.25fr_1fr] md:items-stretch">
        <div className="relative flex flex-col rounded-xl border border-rust bg-card p-6 shadow-[0_0_0_1px_var(--rust)]">
          <h3 className="text-lg font-semibold">Pro</h3>
          <p className="mt-1 text-sm text-muted">Everything, for one developer.</p>
          <Price amount={yearly ? PRO.yearly : PRO.monthly} unit={yearly ? 'a year' : 'a month'} big />
          <p className="mt-1 h-5 text-sm text-muted">{yearly ? `$${(PRO.yearly / 12).toFixed(2)} a month, billed yearly` : ''}</p>
          <Features
            items={[
              'Unlimited crate lookups and recipes',
              'Every private skill, and new ones as they ship',
              'Fixes for the output mismatches diff finds',
              'Claude Code, Codex and any MCP client',
              '7 days free, then 14-day money-back guarantee',
            ]}
          />
          <div className="mt-auto pt-7">
            <a
              href={CHECKOUT_URL}
              className="block rounded-[3px] bg-rust px-4 py-2.5 text-center text-sm font-semibold text-white hover:bg-rust/85 dark:text-[#160a04]"
            >
              Get Pro
            </a>
            <LaunchCode />
          </div>
        </div>

        <div className="flex flex-col rounded-xl border border-line bg-card p-6">
          <h3 className="text-lg font-semibold">Team</h3>
          <p className="mt-1 text-sm text-muted">For a company moving a codebase.</p>
          <Price
            amount={yearly ? TEAM_SEAT.yearly : TEAM_SEAT.monthly}
            unit={yearly ? 'per developer a year' : 'per developer a month'}
          />
          <p className="mt-1 h-5" />
          <Features
            items={[
              'Everything in Pro for each developer',
              'One invoice and a shared lookup pool',
              'Add and remove people any time',
              'Priority answers by email',
            ]}
          />
          <div className="mt-auto pt-7" />
          <a href="mailto:hello@rustanything.ai?subject=Rust%20Anything%20Pro%20for%20teams" className={secondaryButton}>
            Contact us about Team
          </a>
          <p className="mt-3 text-center text-xs text-muted">More than 25 developers? Contact us for a custom plan.</p>
        </div>
      </div>

      <div className="mt-10 flex flex-col gap-3 rounded-xl border border-line bg-bg-soft px-5 py-4 sm:flex-row sm:items-center sm:justify-between">
        <p className="text-sm">
          <span className="font-semibold">Free for open-source maintainers.</span>{' '}
          <span className="text-muted">
            12 months of Pro for maintainers of projects with 1,000+ stars, 50,000+ monthly downloads or 10+ outside
            contributors.
          </span>
        </p>
        <a
          href="mailto:hello@rustanything.ai?subject=Rust%20Anything%20Pro%20for%20open%20source"
          className="shrink-0 rounded-[3px] border border-line px-4 py-2 text-center text-sm font-medium hover:bg-brand-soft"
        >
          Apply with your repository
        </a>
      </div>
    </section>
  )
}
