import { fill, messages, withLocale } from '../../lib/i18n'
import { PRO, TEAM_SEAT } from '../../lib/pro'

export default function Plans({ locale = 'en' }: { locale?: string }) {
  const t = messages(locale).home.plans
  return (
    <section aria-labelledby="plan-summary" className="mx-auto max-w-5xl px-6 py-12">
      <div className="rounded-xl border border-line bg-card p-6">
        <h2 id="plan-summary" className="font-display text-2xl font-semibold">
          {t.title}
        </h2>
        <p className="mt-3 leading-relaxed">
          {fill(t.text, {
            monthly: `$${PRO.monthly}`,
            days90: `$${PRO.days90}`,
            yearly: `$${PRO.yearly}`,
            seat: `$${TEAM_SEAT.monthly}`,
          })}
        </p>
        <a className="mt-4 inline-block font-semibold text-rust underline underline-offset-4" href={withLocale('/pro', locale)}>
          {t.link}
        </a>
      </div>
    </section>
  )
}
