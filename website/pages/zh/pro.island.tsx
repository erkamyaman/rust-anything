import SpeedBudget from '../../components/pro/SpeedBudget' with { island: 'load' }
import Navbar from '../../components/site/Navbar' with { island: 'load' }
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
import * as zh from '../../lib/zh/pro'
import { security } from '../../lib/zh/proSecurity'
import { catalog } from '../../lib/zh/proSkills'

const LOCALE = 'zh'

export default function Pro() {
  const m = messages(LOCALE)
  return (
    <ProPage
      t={zh.page}
      locale={LOCALE}
      navbar={<Navbar currentPath="/zh/pro" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />}
      pricing={<Pricing t={zh.pricing} locale={LOCALE} start="days90" />}
      budget={<SpeedBudget t={zh.budget} locale={LOCALE} />}
      sample={<SampleVerdict t={zh.sampleText} sample={zh.sample} locale={LOCALE} />}
      security={<SecurityChecks t={security} locale={LOCALE} />}
      lookup={<LookupDemo t={zh.lookup} />}
      study={<CheckoutExample t={zh.checkout} locale={LOCALE} />}
      skills={<SkillCatalog t={catalog} locale={LOCALE} />}
      faq={<Faq t={zh.faqText} questions={zh.questions} locale={LOCALE} />}
    />
  )
}
