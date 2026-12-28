import { PRO_FAQ } from '../../lib/proFaq'
import Rich from '../Rich'

const link = 'text-fg underline underline-offset-4 hover:text-rust'

export const FAQ_TEXT = {
  title: 'Before you buy',
  maintainers: 'Open-source maintainers',
  apply: 'Apply for 12 free months of Pro, renewable while you qualify. You need one of the following.',
  needs: [
    'A repository you maintain with at least 1,000 GitHub stars',
    '50,000 monthly downloads on npm, PyPI, crates.io or a similar registry',
    '10 outside contributors with merged pull requests in the last 12 months',
    'A listed maintainer role on a foundation or language project',
  ],
  action: 'Apply with your repository link',
}

export default function Faq({
  t = FAQ_TEXT,
  questions = PRO_FAQ,
  locale = 'en',
}: {
  t?: typeof FAQ_TEXT
  questions?: typeof PRO_FAQ
  locale?: string
}) {
  return (
    <section id="faq" aria-labelledby="faq-title" className="mt-12">
      <h2 id="faq-title" className="font-display text-2xl font-semibold">
        {t.title}
      </h2>
      <div className="mt-4 divide-y divide-line border-y border-line">
        {questions.map(({ q, a }) => (
          <details key={q} className="group">
            <summary className="flex cursor-pointer items-center justify-between gap-4 py-4 font-medium hover:text-rust">
              {q}
              <span aria-hidden="true" className="text-muted group-open:rotate-45">
                +
              </span>
            </summary>
            <p className="max-w-2xl pb-5 text-[15px] leading-relaxed text-muted [&_a]:text-fg [&_a]:underline [&_a]:underline-offset-4 [&_a:hover]:text-rust">
              <Rich text={a} locale={locale} />
            </p>
          </details>
        ))}
      </div>
      <div id="maintainers" className="mt-8">
        <h3 className="text-lg font-semibold">{t.maintainers}</h3>
        <p className="mt-2 text-sm leading-relaxed text-muted">
          {t.apply}
        </p>
        <ul className="my-3 list-disc space-y-1 ps-5 text-sm text-muted marker:text-rust">
          {t.needs.map((need) => (
            <li key={need}>{need}</li>
          ))}
        </ul>
        <a
          href="mailto:hello@rustanything.ai?subject=Rust%20Anything%20Pro%20for%20open%20source"
          className={`${link} text-sm`}
        >
          {t.action}
        </a>
      </div>
    </section>
  )
}
