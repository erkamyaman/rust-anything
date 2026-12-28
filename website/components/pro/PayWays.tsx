import Rich from '../Rich'

const LOGOS = {
  visa: [24, 7.751, 36],
  mastercard: [24, 14.831, 30],
  amex: [24, 24, 24],
  discover: [24, 4.046, 42],
  'apple-pay': [24, 15.365, 53],
  'google-pay': [24, 9.531, 40],
  'wechat-pay': [24, 19.624, 22],
  alipay: [23.796, 24, 19],
} as const
type Logo = keyof typeof LOGOS

const CARDS: Logo[] = ['visa', 'mastercard', 'amex', 'discover', 'apple-pay', 'google-pay']
const WALLETS: Logo[] = ['wechat-pay', 'alipay']
const box = 'flex h-[34px] items-center justify-center rounded-[5px] text-fg'

export const PAY_TEXT = {
  every: 'Every Pro plan takes',
  also: '90 days also takes',
  names: {
    visa: 'Visa',
    mastercard: 'Mastercard',
    amex: 'American Express',
    discover: 'Discover',
    'apple-pay': 'Apple Pay',
    'google-pay': 'Google Pay',
    'wechat-pay': 'WeChat Pay',
    alipay: 'Alipay',
  } as Record<Logo, string>,
  note: 'Apple Pay and Google Pay show up when your device and browser support them. WeChat Pay and Alipay are for customers in mainland China, Hong Kong and Macao. They cannot renew by themselves, so choose 90 days.',
  how: undefined as { title: string; steps: string[] } | undefined,
}

function Mark({ id }: { id: Logo }) {
  const [w, h, width] = LOGOS[id]
  return (
    <svg width={width} height={Math.round((width * h * 10) / w) / 10} fill="currentColor" aria-hidden="true" className="shrink-0">
      <use href={`/brands/pay.svg#${id}`} />
    </svg>
  )
}

export default function PayWays({ t = PAY_TEXT, locale = 'en' }: { t?: typeof PAY_TEXT; locale?: string }) {
  return (
    <div className="border-t border-line p-5 text-sm sm:px-6">
      <div className="flex flex-wrap gap-x-10 gap-y-5">
        <div>
          <p id="pay-cards" className="mb-2.5 font-medium">{t.every}</p>
          <ul aria-labelledby="pay-cards" className="flex flex-wrap gap-2">
            {CARDS.map((id) => (
              <li key={id} className={`${box} w-[53px] ${id === 'apple-pay' ? '' : 'border border-fg'}`}>
                <Mark id={id} />
                <span className="sr-only">{t.names[id]}</span>
              </li>
            ))}
          </ul>
        </div>
        <div>
          <p id="pay-wallets" className="mb-2.5 font-medium">{t.also}</p>
          <ul aria-labelledby="pay-wallets" className="flex flex-wrap gap-2">
            {WALLETS.map((id) => (
              <li key={id} className={`${box} gap-2 border border-fg px-3 font-semibold`}>
                <Mark id={id} />
                {t.names[id]}
              </li>
            ))}
          </ul>
        </div>
      </div>
      <p className="mt-4 max-w-3xl leading-relaxed text-muted">{t.note}</p>
      {t.how && (
        <>
          <p id="pay-steps" className="mt-6 font-medium">{t.how.title}</p>
          <ol
            aria-labelledby="pay-steps"
            className="mt-2 max-w-3xl list-decimal space-y-1.5 ps-5 leading-relaxed [&_a]:underline [&_a]:underline-offset-4 [&_a:hover]:text-rust"
          >
            {t.how.steps.map((step) => (
              <li key={step}>
                <Rich text={step} locale={locale} />
              </li>
            ))}
          </ol>
        </>
      )}
    </div>
  )
}
