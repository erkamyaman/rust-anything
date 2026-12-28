export const CHECKOUT_URL = {
  monthly: 'https://buy.polar.sh/polar_cl_mVSJpB2Cn6TcwQte35GHY7KsHXYdKBtKAyBFv4KnXyD',
  days90: 'https://buy.polar.sh/polar_cl_d4sO7zV77jSRCAVZRABlFLts35NtERp4hFVeT2bV3UD',
  yearly: 'https://buy.polar.sh/polar_cl_wAK0QH27KzIcMSJSnz9z0pCnMd28KQs9PMidj10tzHm',
}
export type Period = keyof typeof CHECKOUT_URL
export const WALLET_ZONES = /^(PRC|Hongkong|Asia\/(Shanghai|Urumqi|Chongqing|Chungking|Harbin|Kashgar|Hong_Kong|Macau|Macao))$/
export const MCP_URL = 'https://mcp.rustanything.ai/mcp'
export const PORTAL_URL = 'https://polar.sh/rust-anything/portal'

export const PRO = { monthly: 19, days90: 27, yearly: 190 }
export const LAUNCH = { code: 'XMAS9', monthly: 9 }
export const TEAM_SEAT = { monthly: 25 }

// Public facts only. License verification and paid tools stay on the Pro service.
export const PLANS = {
  currency: 'USD',
  url: 'https://rustanything.ai/pro',
  free: { name: 'Rust Anything CLI', license: 'MIT', price: 0, url: 'https://rustanything.ai/docs/introduction/install' },
  pro: {
    name: 'Rust Anything Pro',
    terms: 'Monthly and yearly renew until canceled. 90 days is one payment and does not renew. Open Polar to review the total and complete payment yourself.',
    monthly: { price: PRO.monthly, checkout: CHECKOUT_URL.monthly, promotion: {
      ...LAUNCH, terms: 'First 100 people who use the code. Monthly plan only. Retained while subscribed. Verify eligibility at Polar.',
    } },
    days90: { price: PRO.days90, days: 90, renews: false, checkout: CHECKOUT_URL.days90,
      payment: 'Cards. Also WeChat Pay and Alipay in mainland China, Hong Kong and Macao.' },
    yearly: { price: PRO.yearly, checkout: CHECKOUT_URL.yearly },
  },
  team: { monthlyPerSeat: TEAM_SEAT.monthly, minSeats: 2, maxSeats: 25, sales: 'quote' },
  enterprise: { minSeats: 26, sales: 'quote' },
}

export function softwareOffers() {
  const { currency, url, pro } = PLANS
  return [
    {
      '@type': 'Product', '@id': url + '#plan-pro', name: pro.name, url,
      image: 'https://rustanything.ai/og/index.png', brand: { '@type': 'Brand', name: 'Rust Anything' },
      description: 'Migration skills and local security checks for the free CLI. ' + pro.terms,
      offers: (['monthly', 'days90', 'yearly'] as const).map((period) => ({
        '@type': 'Offer', name: pro.name + ' ' + (period === 'days90' ? '90 days' : period),
        price: pro[period].price, priceCurrency: currency,
        url: pro[period].checkout, availability: 'https://schema.org/InStock',
        ...(period === 'days90'
          ? { eligibleDuration: { '@type': 'QuantitativeValue', value: pro.days90.days, unitCode: 'DAY' } }
          : { priceSpecification: { '@type': 'UnitPriceSpecification', price: pro[period].price,
              priceCurrency: currency, billingDuration: period === 'monthly' ? 'P1M' : 'P1Y' } }),
      })),
    },
    {
      '@type': 'Service', name: 'Rust Anything Team', url: url + '#plan-team',
      description: '2–25 seats. Request a quote by email.',
      offers: { '@type': 'Offer', name: 'Team per seat per month', url: url + '#plan-team',
        price: TEAM_SEAT.monthly, priceCurrency: currency },
    },
  ]
}
