import Navbar from '../../components/site/Navbar' with { island: 'load' }
import SetupGuide from '../../components/pro/SetupGuide' with { island: 'load' }
import SetupPage from '../../components/pro/SetupPage'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'

const LOCALE = 'en'

export default function ProSetup() {
  const m = messages(LOCALE)
  return (
    <SetupPage
      navbar={<Navbar currentPath="/pro/setup" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />}
      guide={<SetupGuide />}
    />
  )
}
