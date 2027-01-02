type Plan = 'free' | 'pro' | 'team'

function price(plan: Plan): number {
  switch (plan) {
    case 'free':
      return 0
    case 'pro':
      return 9
  }
}

console.log('a team pays', price('team'))
