import Navbar from '../../components/site/Navbar' with { island: 'load' }
import SetupGuide from '../../components/pro/SetupGuide' with { island: 'load' }
import Footer from '../../components/site/Footer'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'
import { PORTAL_URL } from '../../lib/pro'

const LOCALE = 'en'

export default function ProSetup() {
  const m = messages(LOCALE)
  return (
    <div className="min-h-screen bg-bg text-fg">
      <header className="sticky top-0 z-50 border-b border-line bg-bg/85 backdrop-blur-md">
        <Navbar currentPath="/pro" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />
      </header>
      <div className="px-5 pt-12 pb-20 sm:px-8 sm:pt-16">
        <main id="main-content" className="mx-auto max-w-3xl outline-none" tabIndex={-1}>
          <h1 className="font-display text-3xl font-semibold tracking-[-0.02em] sm:text-4xl">Set up Rust Anything Pro</h1>
          <p className="mt-4 text-muted">
            Your license key is your API key. Add the Pro server to your agent once, and it can look up crates, recipes
            and skills while it ports your code.
          </p>

          <section aria-labelledby="key-title" className="mt-10">
            <h2 id="key-title" className="font-display text-xl font-semibold">
              1. Find your key
            </h2>
            <p className="mt-2 text-sm text-muted">
              It starts with <code className="font-mono text-fg">RA_PRO-</code> and is on the page you saw right after
              checkout. Lost it?{' '}
              <a className="underline hover:text-fg" href={PORTAL_URL}>
                Sign in to the customer portal
              </a>{' '}
              with your checkout email to see it again.
            </p>
          </section>

          <section aria-labelledby="add-title" className="mt-10">
            <h2 id="add-title" className="mb-4 font-display text-xl font-semibold">
              2. Add the server to your agent
            </h2>
            <SetupGuide />
          </section>

          <section aria-labelledby="check-title" className="mt-10">
            <h2 id="check-title" className="font-display text-xl font-semibold">
              3. Check it works
            </h2>
            <p className="mt-2 text-sm text-muted">Ask your agent:</p>
            <p className="mt-2 rounded-[3px] border border-line bg-card px-3 py-2.5 font-mono text-sm">
              Use rust-anything-pro to look up the npm package express.
            </p>
            <p className="mt-3 text-sm text-muted">
              It should answer with axum and tower-http and a list of differences. From then on, port as usual with the
              Rust Anything CLI; your agent calls the server before it writes each unit.
            </p>
          </section>

          <section aria-labelledby="help-title" className="mt-10 border-t border-line pt-8">
            <h2 id="help-title" className="text-lg font-semibold">
              Stuck?
            </h2>
            <ul className="mt-2 space-y-2 text-sm text-muted">
              <li>
                <span className="text-fg">401 or "unauthorized":</span> the key is missing or mistyped. Check there is a
                space after <code className="font-mono">Bearer</code> and no quote marks inside the key.
              </li>
              <li>
                <span className="text-fg">Server not listed:</span> restart your agent after adding it.
              </li>
              <li>
                Anything else: email{' '}
                <a className="underline hover:text-fg" href="mailto:hello@rustanything.ai">
                  hello@rustanything.ai
                </a>
                .
              </li>
            </ul>
          </section>
        </main>
      </div>
      <Footer locale={LOCALE} />
    </div>
  )
}
