import Navbar from '../../components/site/Navbar' with { island: 'load' }
import Hero from '../../components/landing/Hero' with { island: 'load' }
import ShippingReplay from '../../components/landing/ShippingReplay' with { island: 'load' }
import InstallBox from '../../components/landing/InstallBox' with { island: 'visible' }
import Home from '../../components/landing/Home'
import Plans from '../../components/landing/Plans'
import Footer from '../../components/site/Footer'
import { messages } from '../../lib/i18n'
import { localizedNav } from '../../lib/nav'
import { shipping } from '../../lib/zh/home'

const LOCALE = 'zh'

export default function Index() {
  const m = messages(LOCALE)
  return (
    <div className="bg-bg text-fg">
      <header className="sticky top-0 z-50 border-b border-line bg-bg/85 backdrop-blur-md">
        <Navbar currentPath="/zh" locale={LOCALE} ui={m.ui} nav={localizedNav(LOCALE)} />
      </header>
      <main id="main-content">
        <Home
          locale={LOCALE}
          hero={<><Hero t={m.hero} locale={LOCALE} /><ShippingReplay t={shipping} locale={LOCALE} /></>}
          install={<InstallBox ui={m.ui} agent={[m.home.agentPrompt, m.home.agentRestart]} />}
        />
        <Plans locale={LOCALE} />
      </main>
      <Footer locale={LOCALE} />
    </div>
  )
}
