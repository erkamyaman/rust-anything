import type { ReactNode } from 'react'
import Footer from '../site/Footer'
import Rich from '../Rich'

export const SETUP_PAGE_TEXT = {
  title: 'Set up Rust Anything Pro',
  intro: 'Connect your agent to the hosted MCP server. Your license key authenticates requests to Rust Anything Pro.',
  stuck: 'Stuck?',
  help: [
    '**Unauthorized?** Check that your subscription or your 90 days are still active and the client can read your key. An app opened from a desktop shortcut may have a different environment from your terminal.',
    '**Missing server?** Check the client configuration and restart the client. The free CLI’s local server is separate from the hosted Pro server.',
    'For help, send your client name and the error message without your key to [hello@rustanything.ai](mailto:hello@rustanything.ai).',
    '[Back to Pro and billing](/pro)',
  ],
}

export default function SetupPage({
  t = SETUP_PAGE_TEXT,
  locale = 'en',
  navbar,
  guide,
}: {
  t?: typeof SETUP_PAGE_TEXT
  locale?: string
  navbar: ReactNode
  guide: ReactNode
}) {
  return (
    <div className="min-h-screen bg-bg text-fg">
      <header className="sticky top-0 z-50 border-b border-line bg-bg/85 backdrop-blur-md">{navbar}</header>
      <div className="px-5 pt-12 pb-20 sm:px-8 sm:pt-16">
        <main id="main-content" className="mx-auto max-w-3xl outline-none" tabIndex={-1}>
          <h1 className="font-display text-3xl font-semibold tracking-[-0.02em] sm:text-4xl">{t.title}</h1>
          <p className="mt-4 text-muted">{t.intro}</p>

          <div className="mt-10">{guide}</div>

          <section aria-labelledby="help-title" className="mt-10 border-t border-line pt-8">
            <h2 id="help-title" className="text-lg font-semibold">
              {t.stuck}
            </h2>
            <ul className="mt-2 space-y-2 text-sm text-muted [&_a]:underline [&_a:hover]:text-fg [&_strong]:text-fg">
              {t.help.map((text) => (
                <li key={text}>
                  <Rich text={text} locale={locale} />
                </li>
              ))}
            </ul>
          </section>
        </main>
      </div>
      <Footer locale={locale} />
    </div>
  )
}
