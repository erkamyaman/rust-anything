import { SAMPLE_VERDICT, type Sample } from '../../lib/proSample'
import { fill, withLocale } from '../../lib/locales'

export const SAMPLE_TEXT = {
  title: 'The same measurement, free and with Pro',
  question: 'Question',
  free: 'Free CLI',
  answered: 'Answer from {date}.',
  guide: 'How to estimate cost and speedup',
  plans: 'Compare Pro plans',
  target: 'Check your speed target for free',
}

export default function SampleVerdict({
  t = SAMPLE_TEXT,
  sample = SAMPLE_VERDICT,
  locale = 'en',
}: {
  t?: typeof SAMPLE_TEXT
  sample?: Sample
  locale?: string
}) {
  return (
    <figure id="sample-answer" className="min-w-0 scroll-mt-24 lg:col-span-2">
      <figcaption>
        <h3 id="sample-title" className="font-display text-xl font-semibold tracking-tight text-fg">
          {t.title}
        </h3>
        <p className="mt-2 max-w-3xl text-[15px] leading-relaxed text-muted">
          {sample.input} {sample.note}
        </p>
      </figcaption>
      <table aria-labelledby="sample-title" className="mt-4 w-full table-fixed border-y border-line text-left text-[13px] leading-snug sm:text-[15px] [overflow-wrap:anywhere]">
        <thead>
          <tr className="border-b border-line text-fg">
            <th scope="col" className="py-3 pe-3"><span className="sr-only">{t.question}</span></th>
            <th scope="col" className="px-2 py-3 font-semibold sm:px-3">{t.free}</th>
            <th scope="col" className="px-2 py-3 font-semibold text-rust sm:px-3">Pro</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-line">
          {sample.rows.map(([label, free, pro]) => (
            <tr key={label}>
              <th scope="row" className="py-3 pe-3 align-top font-normal text-muted">{label}</th>
              <td className="px-2 py-3 align-top text-muted sm:px-3">{free}</td>
              <td className="px-2 py-3 align-top font-medium text-fg sm:px-3">{pro}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="mt-3 max-w-3xl text-sm leading-relaxed text-muted">
        {sample.limit} {fill(t.answered, { date: sample.date })}{' '}
        <a href={withLocale('/docs/migrate/cost-and-speedup', locale)} className="text-fg underline underline-offset-4 hover:text-rust">
          {t.guide}
        </a>
      </p>
      <div className="mt-5 flex flex-wrap items-center gap-4 text-sm font-semibold">
        <a href="#pricing" className="rounded-md bg-fg px-4 py-3 text-bg hover:underline">{t.plans}</a>
        <a href="#speed-budget" className="underline underline-offset-4 hover:text-rust">{t.target}</a>
      </div>
    </figure>
  )
}
