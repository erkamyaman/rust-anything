import Navbar from '../../components/site/Navbar' with { island: 'load' }
import SetupGuide from '../../components/pro/SetupGuide' with { island: 'load' }
import SetupPage from '../../components/pro/SetupPage'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'
import { setup, setupPage } from '../../lib/zh/pro'

const LOCALE = 'zh'

export default function ProSetup() {
  const m = messages(LOCALE)
  return (
    <SetupPage
      t={setupPage}
      locale={LOCALE}
      navbar={<Navbar currentPath="/zh/pro/setup" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />}
      guide={<SetupGuide t={setup} locale={LOCALE} />}
    />
  )
}
