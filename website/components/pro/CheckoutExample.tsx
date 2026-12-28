import { withLocale } from '../../lib/locales'
import Rich from '../Rich'

// Synthetic checkout from the v6.0.0 walkthrough. Amounts are shipping fees in USD.
const orders = [
  { subtotal: 49, original: 5, port: 5, fixed: 5 },
  { subtotal: 50, original: 0, port: 5, fixed: 0 },
  { subtotal: 51, original: 0, port: 0, fixed: 0 },
]
const link = 'font-medium text-fg underline underline-offset-4 hover:text-rust'

export const CHECKOUT_TEXT = {
  kind: 'Case study · Checkout service',
  title: 'Catching a shipping error at the order threshold',
  story: [
    'In this checkout simulation, **orders of $50 or more ship free**. The Rust rewrite used `>` instead of `>=`. Both recorded orders and 20 additional comparisons passed because none hit the threshold.',
    'We specified the threshold in the migration review skill. It flagged the missing case, an order of exactly $50. Replaying that order with the free CLI exposed an incorrect $5 delivery charge.',
    'After the fix, all three orders and 21 additional comparisons matched. Restoring the bug made the new test fail.',
  ],
  report: 'Sample report (PDF, 3 pages)',
  run: 'Run it with the free CLI',
  table: 'Delivery fee by order subtotal',
  scope: 'USD · TypeScript to Rust',
  head: ['Subtotal', 'Original', 'First port', 'After fix'],
  free: 'Free',
  error: 'Error',
  note: 'Rust Anything v6.0.0 · Synthetic inputs. This check covers the delivery fee calculation only.',
}

export default function CheckoutExample({ t = CHECKOUT_TEXT, locale = 'en' }: { t?: typeof CHECKOUT_TEXT; locale?: string }) {
  return (
    <section id="case-study" aria-labelledby="checkout-title" className="mt-14 scroll-mt-24 border-t border-line pt-10">
      <p className="font-mono text-sm text-rust">{t.kind}</p>
      <h2 id="checkout-title" className="mt-3 font-display text-3xl font-semibold tracking-tight text-balance">
        {t.title}
      </h2>
      <div className="mt-5 grid items-start gap-7 lg:grid-cols-[1fr_1.1fr] lg:gap-12">
        <div className="space-y-4 leading-relaxed text-muted [&_code]:text-fg [&_strong]:font-semibold [&_strong]:text-fg">
          {t.story.map((text) => (
            <p key={text}>
              <Rich text={text} />
            </p>
          ))}
          <div className="flex flex-wrap gap-x-6 gap-y-3 pt-1 text-sm">
            <a href="/reports/checkout-migration-v6.pdf" className={link}>{t.report}</a>
            <a href={withLocale('/docs/introduction/quick-start#reproduce-the-checkout-example', locale)} className={link}>{t.run}</a>
          </div>
        </div>
        <figure className="min-w-0 rounded-xl border border-line bg-card">
          <figcaption id="fees-title" className="flex flex-wrap justify-between gap-1 border-b border-line px-4 py-4 sm:px-6">
            <span className="font-semibold">{t.table}</span>
            <span className="font-mono text-xs leading-6 text-muted">{t.scope}</span>
          </figcaption>
          <table aria-labelledby="fees-title" className="w-full table-fixed text-[13px] tabular-nums sm:text-[15px]">
            <thead className="text-muted">
              <tr>
                {t.head.map((label) => (
                  <th scope="col" className="px-1 py-3 text-center font-medium" key={label}>{label}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {orders.map(({ subtotal, original, port, fixed }) => (
                <tr key={subtotal} className={port !== original ? 'bg-bad-soft' : ''}>
                  <th scope="row" className="py-3 text-center font-semibold">${subtotal}</th>
                  {[original, port, fixed].map((fee, i) => (
                    <td key={i} className={fee !== original ? 'text-center font-semibold text-bad' : 'text-center'}>
                      {fee ? '$' + fee : t.free}
                      {fee !== original && <span className="block text-xs"> {t.error}</span>}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
          <p className="mt-2 border-t border-line px-4 py-4 text-sm leading-relaxed text-muted sm:px-6">
            {t.note}
          </p>
        </figure>
      </div>
    </section>
  )
}
