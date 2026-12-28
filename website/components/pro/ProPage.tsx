import type { ReactNode } from 'react'
import { securityChecks } from '../../lib/proSecurity'
import { proSkills } from '../../lib/proSkills'
import { PORTAL_URL } from '../../lib/pro'
import { fill, withLocale } from '../../lib/locales'
import Footer from '../site/Footer'
import Rich from '../Rich'

const link = 'text-fg underline underline-offset-4 hover:text-rust'
const links = '[&_a]:text-fg [&_a]:underline [&_a]:underline-offset-4 [&_a:hover]:text-rust'
const h2 = 'max-w-md font-display text-3xl leading-tight font-semibold tracking-tight text-balance sm:text-4xl'

export const PAGE_TEXT = {
  title: 'Which function is worth porting to Rust?',
  intro: 'Profile locally for free. Rust Anything Pro uses recorded ports to estimate speedups and token costs.',
  sample: 'View sample',
  measure: 'Measure for free',
  card: {
    title: 'Python sample · 62% in one function',
    free: 'Free CLI ceiling',
    pro: 'Pro estimate',
    text: 'A 2× goal falls inside the estimate. Benchmark this function first.',
  },
  worth: {
    title: 'Got a “worth a closer look” verdict?',
    intro:
      'Check which function could meet your target. [Compare the free and Pro answers](#sample-answer) for one Python job. If the free CLI says to keep the original, stop there.',
    points: [
      [
        'A realistic speedup range',
        'for each plan, below the measured ceiling, from recorded ports in your language.',
      ],
      [
        'Token cost and pass rate',
        'from agent ports of similar size, so you know the budget before you start.',
      ],
      [
        'Hot functions, a whole CLI app or an HTTP server.',
        'Whole apps add runtime startup and memory to the picture.',
      ],
      ['Names stay local.', 'Only refs like u1, numbers and public package names are sent.'],
    ],
    start:
      'Start free with `rust-anything worth-it . -- python3 bench.py`. Replace the command after `--` with your workload.',
    privacy:
      'The Pro estimate uses anonymous references, sizes, runtime shares and public package names. Code, file names and function names stay local. Review the request before sending it. Some languages have too few recorded ports for an estimate.',
    how: 'How the verdict works',
    assess: 'Assess in Rustify',
    alt: 'Rustify showing a Pro assessment for a sample Python project',
    caption: 'Rustify’s Assess page with sample data. [Watch the walkthrough](/brand/rustify-assess.gif)',
  },
  also: 'Pro also includes [{skills} migration skills](#skills) and [{checks} local security checks](#security).',
  http: {
    title: 'What changes when you switch HTTP clients?',
    text: [
      'Ask Pro for a Rust replacement for Axios. It recommends Reqwest and flags a difference that can change how your app handles a failed request.',
      'Compare the responses before and after the suggested fix, then run the same check locally.',
    ],
    skills: 'Explore all {skills} skills',
    study: 'See the checkout case study',
  },
  after: {
    title: 'After checkout',
    text: 'Get your license key from Polar. Configure your MCP client locally, then try a package lookup to confirm access.',
    steps: 'View setup steps',
    portal: 'Customer portal',
  },
  help: {
    title: 'Questions about Pro?',
    text: 'Rust Anything is built by [Erkam Yaman](/about). For product or billing questions, email [hello@rustanything.ai](mailto:hello@rustanything.ai). Leave out your license key.',
  },
}

export default function ProPage({
  t = PAGE_TEXT,
  locale = 'en',
  navbar,
  pricing,
  budget,
  sample,
  security,
  lookup,
  study,
  skills,
  faq,
  sell,
}: {
  t?: typeof PAGE_TEXT
  locale?: string
  navbar: ReactNode
  pricing: ReactNode
  budget: ReactNode
  sample: ReactNode
  security: ReactNode
  lookup: ReactNode
  study: ReactNode
  skills: ReactNode
  faq: ReactNode
  sell?: ReactNode
}) {
  const L = (path: string) => withLocale(path, locale)
  const counts = { skills: String(proSkills.length), checks: String(securityChecks.length) }
  return (
    <div className="min-h-screen bg-bg text-fg">
      <header className="sticky top-0 z-50 border-b border-line bg-bg/85 backdrop-blur-md">{navbar}</header>
      <div className="px-5 pt-7 pb-16 sm:px-8 sm:pt-12">
        <main id="main-content" className="mx-auto max-w-6xl outline-none" tabIndex={-1}>
          <div className="mb-7 grid items-center gap-5 lg:grid-cols-[1.4fr_1fr] lg:gap-10">
            <div>
              <h1 className="font-display text-[clamp(1.875rem,3.4vw,3rem)] leading-[1.08] font-semibold tracking-tight text-balance">
                {t.title}
              </h1>
              <p className="mt-3 max-w-xl leading-relaxed text-muted">{t.intro}</p>
              <div className="mt-4 flex flex-wrap items-center gap-x-5 gap-y-3 text-sm font-semibold">
                <a href="#sample-answer" className="rounded-md bg-fg px-4 py-3 text-bg hover:underline">{t.sample}</a>
                <a href={L('/docs/concepts/worth-it')} className={link}>{t.measure}</a>
              </div>
            </div>
            <div className="rounded-xl border border-line bg-card p-4 sm:p-5">
              <p className="text-sm font-semibold">{t.card.title}</p>
              <dl className="my-3 flex gap-6 border-y border-line py-3 text-sm text-muted">
                <div><dt>{t.card.free}</dt><dd className="font-display text-xl font-semibold text-fg sm:text-2xl">2.63×</dd></div>
                <div><dt>{t.card.pro}</dt><dd className="font-display text-xl font-semibold text-rust sm:text-2xl">1.35–2.28×</dd></div>
              </dl>
              <p className="text-sm leading-snug text-muted">{t.card.text}</p>
            </div>
          </div>
          {pricing}
          {budget}
          <section id="worth-it" aria-labelledby="worth-it-title" className="mt-12 grid scroll-mt-24 items-start gap-7 border-t border-line pt-10 lg:grid-cols-[1fr_1.15fr] lg:gap-14">
            <div>
              <h2 id="worth-it-title" className={h2}>
                {t.worth.title}
              </h2>
              <p className={`mt-4 max-w-xl text-base leading-relaxed text-muted ${links}`}>
                <Rich text={t.worth.intro} />
              </p>
              <ul className="mt-5 max-w-xl space-y-2.5 text-[15px] leading-relaxed">
                {t.worth.points.map(([bold, rest]) => (
                  <li key={bold}><span className="font-medium text-fg">{bold}</span> <span className="text-muted">{rest}</span></li>
                ))}
              </ul>
              <p className="mt-5 max-w-xl text-[15px] leading-relaxed text-muted [&_code:first-child]:rounded [&_code:first-child]:bg-card [&_code:first-child]:px-1.5 [&_code:first-child]:py-0.5 [&_code:first-child]:text-[13px] [&_code:first-child]:text-fg">
                <Rich text={t.worth.start} />
              </p>
              <p className="mt-3 leading-relaxed text-muted">{t.worth.privacy}</p>
              <div className="mt-5 flex flex-wrap gap-x-6 gap-y-2 text-[15px] font-medium">
                <a href={L('/docs/concepts/worth-it')} className={link}>{t.worth.how}</a>
                <a href={L('/docs/guides/rustify#assess-a-project')} className={link}>{t.worth.assess}</a>
              </div>
            </div>
            <figure>
              <img
                src="/brand/rustify-assess-light.png"
                width={1180}
                height={1240}
                loading="lazy"
                alt={t.worth.alt}
                className="w-full rounded-lg border border-line"
              />
              <figcaption className={`mt-2 text-sm text-muted ${links}`}><Rich text={t.worth.caption} /></figcaption>
            </figure>
            {sample}
          </section>
          <p className={`mt-6 text-muted ${links}`}>
            <Rich text={fill(t.also, counts)} />
          </p>
          {security}
          <div className="mt-12 grid items-start gap-7 border-t border-line pt-10 lg:grid-cols-[1fr_1.1fr] lg:gap-14">
            <div>
              <h2 className={h2}>{t.http.title}</h2>
              <p className="mt-4 max-w-xl text-base leading-relaxed text-muted">{t.http.text[0]}</p>
              <p className="mt-4 max-w-xl leading-relaxed text-muted">{t.http.text[1]}</p>
              <div className="mt-5 flex flex-wrap gap-x-6 gap-y-2 text-[15px] font-medium">
                <a href="#skills" className={link}>{fill(t.http.skills, counts)}</a>
                <a href="#case-study" className={link}>{t.http.study}</a>
              </div>
            </div>
            {lookup}
          </div>
          {study}
          {skills}
          <div className="mt-12 grid items-start gap-x-16 border-t border-line lg:grid-cols-[1.8fr_1fr]">
            {faq}
            <div className="mt-12 space-y-8 text-[15px] leading-relaxed text-muted">
              <section id="setup" aria-labelledby="after-title">
                <h2 id="after-title" className="font-display text-xl font-semibold text-fg">
                  {t.after.title}
                </h2>
                <p className="my-3">{t.after.text}</p>
                <div className="flex flex-wrap gap-x-5 gap-y-2">
                  <a href={L('/pro/setup')} className={link}>
                    {t.after.steps}
                  </a>
                  <a href={PORTAL_URL} className={link}>
                    {t.after.portal}
                  </a>
                </div>
              </section>
              <section aria-labelledby="help-title">
                <h2 id="help-title" className="font-display text-xl font-semibold text-fg">
                  {t.help.title}
                </h2>
                <p className={`mt-3 ${links}`}>
                  <Rich text={t.help.text} />
                </p>
              </section>
              {sell}
            </div>
          </div>
        </main>
      </div>
      <Footer locale={locale} />
    </div>
  )
}
