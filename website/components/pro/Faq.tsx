const FAQ = [
  {
    q: 'What counts as a lookup?',
    a: 'One call your agent makes to the server: a crate lookup, a recipe search or fetching a skill. The free quota resets on the 1st of each month. When it runs out, the tools answer with a note until the next month; nothing is charged.',
  },
  {
    q: 'What does the server see?',
    a: 'Package names and short search terms your agent sends, and your key. The tools do not take files, so your code stays on your machine.',
  },
  {
    q: 'How do I cancel?',
    a: 'Any time, from the billing link in your receipt. Pro keeps working until the end of the period you paid for. Within the first 14 days you can ask for a full refund instead.',
  },
  {
    q: 'Is VAT included?',
    a: 'Prices are before tax. VAT or sales tax for your country is added at checkout. Payments are handled by Polar, which sends the invoice.',
  },
  {
    q: 'I maintain an open-source project. Is Pro free?',
    a: 'Yes, 12 months of Pro at no cost, renewable while you qualify. Meet one of: a repository you maintain with 1,000+ GitHub stars; 50,000+ monthly downloads on npm, PyPI, crates.io or a similar registry; 10+ outside contributors with merged pull requests in the last 12 months; or a listed maintainer role on a foundation or language project. Send the repository to hello@rustanything.ai. Close but not quite? Apply anyway and tell us about it.',
  },
]

export default function Faq() {
  return (
    <div className="mt-14">
      <h2 className="font-display text-xl font-semibold">Questions</h2>
      <div className="mt-4 divide-y divide-line border-y border-line">
        {FAQ.map(({ q, a }) => (
          <details key={q} className="group py-4">
            <summary className="no-ring flex cursor-pointer list-none items-center justify-between gap-4 font-medium hover:text-rust focus-visible:text-rust">
              {q}
              <span aria-hidden="true" className="text-muted transition-transform group-open:rotate-45">
                +
              </span>
            </summary>
            <p className="mt-2 max-w-2xl text-sm text-muted">{a}</p>
          </details>
        ))}
      </div>
    </div>
  )
}
