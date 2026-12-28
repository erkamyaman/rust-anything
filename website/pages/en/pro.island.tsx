import SpeedBudget from '../../components/pro/SpeedBudget' with { island: 'load' }
import Navbar from '../../components/site/Navbar' with { island: 'load' }
import WaitlistForm from '../../components/pro/WaitlistForm' with { island: 'visible' }
import Pricing from '../../components/pro/Pricing' with { island: 'load' }
import SecurityChecks from '../../components/pro/SecurityChecks' with { island: 'load' }
import LookupDemo from '../../components/pro/LookupDemo'
import SampleVerdict from '../../components/pro/SampleVerdict'
import CheckoutExample from '../../components/pro/CheckoutExample'
import SkillCatalog from '../../components/pro/SkillCatalog'
import Faq from '../../components/pro/Faq'
import ProPage from '../../components/pro/ProPage'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'

const LOCALE = 'en'
const link = 'text-fg underline underline-offset-4 hover:text-rust'

export default function Pro() {
  const m = messages(LOCALE)
  return (
    <ProPage
      navbar={<Navbar currentPath="/pro" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />}
      pricing={<Pricing />}
      budget={<SpeedBudget />}
      sample={<SampleVerdict />}
      security={<SecurityChecks />}
      lookup={<LookupDemo />}
      study={<CheckoutExample />}
      skills={<SkillCatalog />}
      faq={<Faq />}
      sell={
        <div data-nosnippet="">
          <details id="sell" className="group border-t border-line pt-5">
            <summary className="flex cursor-pointer justify-between py-2 font-medium text-fg">
              Interested in selling skills?{' '}
              <span aria-hidden="true" className="group-open:rotate-45">
                +
              </span>
            </summary>
            <p className="mb-4 text-sm">Join the free seller waitlist for an email when submissions open.</p>
            <noscript>
              To join, email{' '}
              <a className={link} href="mailto:hello@rustanything.ai?subject=Seller%20waitlist">
                hello@rustanything.ai
              </a>
              .
            </noscript>
            <WaitlistForm
              list="seller"
              noteLabel="What do your skills do?"
              notePlaceholder="Code review for Go, Terraform audits…"
              button="Join the seller waitlist"
              done="You’re on the seller waitlist. We’ll email you when submissions open."
              secondary
            />
          </details>
        </div>
      }
    />
  )
}
