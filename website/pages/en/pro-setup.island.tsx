import Navbar from '../../components/site/Navbar' with { island: 'load' }
import SetupGuide from '../../components/pro/SetupGuide' with { island: 'load' }
import Footer from '../../components/site/Footer'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'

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

          <div className="mt-10">
            <SetupGuide />
          </div>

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
