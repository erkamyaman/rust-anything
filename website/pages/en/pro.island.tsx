import Navbar from '../../components/site/Navbar' with { island: 'load' }
import WaitlistForm from '../../components/pro/WaitlistForm' with { island: 'visible' }
import Pricing from '../../components/pro/Pricing' with { island: 'visible' }
import SetupGuide from '../../components/pro/SetupGuide' with { island: 'visible' }
import { CHECKOUT_URL, PORTAL_URL } from '../../lib/pro'
import LookupDemo from '../../components/pro/LookupDemo'
import Faq from '../../components/pro/Faq'
import Footer from '../../components/site/Footer'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'

const LOCALE = 'en'

const primaryButton =
  'inline-flex items-center justify-center rounded-[3px] bg-rust px-5 py-2.5 text-[15px] font-semibold text-white hover:bg-rust/85 dark:text-[#160a04]'
const secondaryButton =
  'inline-flex items-center justify-center rounded-[3px] border border-line px-5 py-2.5 text-[15px] font-medium hover:bg-brand-soft'

export default function Pro() {
  const m = messages(LOCALE)
  return (
    <div className="min-h-screen bg-bg text-fg">
      <header className="sticky top-0 z-50 border-b border-line bg-bg/85 backdrop-blur-md">
        <Navbar currentPath="/pro" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />
      </header>
      <div className="px-5 pt-12 pb-20 sm:px-8 sm:pt-16">
        <main id="main-content" className="mx-auto max-w-5xl outline-none" tabIndex={-1}>
          <div className="grid items-center gap-10 lg:grid-cols-[1.05fr_1fr] lg:gap-14">
            <div>
              <h1 className="flex items-center gap-3 font-display text-[2rem] leading-none font-semibold tracking-[-0.02em] sm:text-5xl">
                <img src="/logo-mark.png" width={56} height={56} alt="" className="h-10 w-10 shrink-0 sm:h-14 sm:w-14" />
                <span className="whitespace-nowrap">
                  <span className="text-rust">Rust</span> Anything{' '}
                  <span className="ml-1 inline-block rounded-md border-2 border-rust px-2 py-1 align-middle text-[0.5em] leading-none text-rust">
                    Pro
                  </span>
                </span>
              </h1>
              <p className="mt-6 text-xl leading-snug font-medium sm:text-2xl">
                Your agent knows which crate to use, and where Rust will behave differently, before it writes the port.
              </p>
              <p className="mt-4 max-w-xl text-muted">
                A hosted index of npm and PyPI packages, porting recipes checked against real Node and Python output, and
                private skills, served over MCP to Claude Code, Codex and any MCP client. The Rust Anything CLI stays free
                and open source.
              </p>
              <div className="mt-7 flex flex-wrap gap-3">
                <a href={CHECKOUT_URL} className={primaryButton}>
                  Get Pro
                </a>
                <a href="#pricing-title" className={secondaryButton}>
                  See pricing
                </a>
              </div>
            </div>
            <LookupDemo />
          </div>

          <Pricing />

          <section id="setup" aria-labelledby="after-title" className="mt-16 scroll-mt-24">
            <h2 id="after-title" className="font-display text-2xl font-semibold tracking-[-0.01em]">
              After you buy
            </h2>
            <p className="mt-2 max-w-[68ch] text-sm text-muted">
              Your key starts with <code className="font-mono text-fg">RA_PRO-</code>. You see it right after checkout,
              and any time in the{' '}
              <a className="underline hover:text-fg" href={PORTAL_URL}>
                customer portal
              </a>
              . Paste it below and copy the setup for your agent. Then keep using the free Rust Anything CLI as usual.
            </p>
            <div className="mt-6">
              <SetupGuide />
            </div>
          </section>

          <div className="mt-16 grid gap-6 md:grid-cols-[1.4fr_1fr]">
            <section id="pro" aria-labelledby="pro-title" className="scroll-mt-24 flex flex-col rounded-xl border border-line bg-card p-6 sm:p-7">
              <h2 id="pro-title" className="font-display text-2xl font-semibold">
                Join the Pro waitlist
              </h2>
              <p className="mt-2 mb-5 text-sm text-muted">
                Waitlist members get Pro at $9 a month for as long as they stay subscribed. Join and we'll email you the
                code, nothing else.
              </p>
              <div className="mt-auto">
                <WaitlistForm
                  list="pro"
                  noteLabel="What are you porting?"
                  notePlaceholder="A Node CLI, a Python service…"
                  button="Join the Pro waitlist"
                  done="You're on the Pro waitlist. We'll email you the $9 code."
                />
              </div>
            </section>

            <section id="sell" aria-labelledby="sell-title" className="flex flex-col rounded-xl border border-dashed border-line p-6 sm:p-7">
              <h2 id="sell-title" className="text-lg font-semibold">
                Write skills? Sell them here.
              </h2>
              <p className="mt-2 mb-5 text-sm text-muted">
                Publish paid skills next to Rust Anything's. Subscribers get them through the same MCP server, and you're
                paid a share of each subscription based on how much your skills are used.
              </p>
              <div className="mt-auto">
                <WaitlistForm
                  list="seller"
                  noteLabel="What do your skills do?"
                  notePlaceholder="Code review for Go, Terraform audits…"
                  button="Join the seller waitlist"
                  done="You're on the seller waitlist. We'll email you once when it opens."
                  secondary
                />
              </div>
            </section>
          </div>

          <Faq />

          <p className="mt-8 text-sm text-muted">
            Joining a waitlist costs nothing; your email is only used for that one message. Bought Pro?{' '}
            <a className="underline hover:text-fg" href="#setup">
              Set it up here
            </a>
            . Questions:{' '}
            <a className="underline hover:text-fg" href="mailto:hello@rustanything.ai">
              hello@rustanything.ai
            </a>
            .
          </p>
        </main>
      </div>
      <Footer locale={LOCALE} />
    </div>
  )
}
