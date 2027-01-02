const store = new Map([['balance', 100]])

async function read(key: string) {
  return store.get(key) ?? 0
}

async function write(key: string, value: number) {
  store.set(key, value)
}

async function deposit(amount: number) {
  const before = await read('balance')
  await write('balance', before + amount)
}

await Promise.all([deposit(10), deposit(20)])

console.log('balance', await read('balance'))
