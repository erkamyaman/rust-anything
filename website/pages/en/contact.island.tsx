import Navbar from '../../components/site/Navbar' with { island: 'load' }
import Footer from '../../components/site/Footer'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'
import { REPO_URL } from '../../lib/site'

const LOCALE = 'en'

export default function Contact() {
  const m = messages(LOCALE)
  return (
    <div className="min-h-screen bg-bg text-fg">
      <header className="sticky top-0 z-50 border-b border-line bg-bg/85 backdrop-blur-md">
        <Navbar currentPath="/contact" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />
      </header>
      <div className="px-5 pt-12 pb-20 sm:px-8">
        <main id="main-content" className="void-md mx-auto max-w-2xl" tabIndex={-1}>
          <h1>Contact Rust Anything</h1>
          <p>For help choosing a migration approach, email Erkam Yaman at <a href="mailto:hello@rustanything.ai">hello@rustanything.ai</a>. Tell me which language your project uses, how you measure it and what result you need. A short example with invented data is usually enough.</p>
          <h2>Open-source CLI and Rustify</h2>
          <p>Report a reproducible bug in the <a href={REPO_URL + '/issues'}>CLI issue tracker</a> or the <a href="https://github.com/erkamyaman/rustify/issues">Rustify tracker</a>. Include your operating system, version, the smallest command that reproduces it and the expected result. Remove private paths, keys and customer data before posting.</p>
          <h2>Pro support and billing</h2>
          <p>For <a href="/pro">Pro</a> access, invoices or team plans, email hello@rustanything.ai privately from your purchase address. Include the order reference if available. Never send a Pro key, card details or a repository archive. The free CLI works independently of a subscription.</p>
          <p>For sensitive reports, follow the <a href={REPO_URL + '/security/policy'}>security policy</a>. See <a href="/privacy">privacy and cookies</a> for data handling.</p>
        </main>
      </div>
      <Footer locale={LOCALE} />
    </div>
  )
}
