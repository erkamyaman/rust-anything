import { open } from 'node:fs/promises'

const file = await open(process.argv[2])
const sales = []
let header = true
for await (const line of file.readLines()) {
  if (header) {
    header = false
    continue
  }
  const [id, day, country, product, amount] = line.split(',')
  sales.push({ id: Number(id), day, country, product, amount: Number(amount) })
}
sales.sort((a, b) => b.amount - a.amount || a.id - b.id)
for (const { id, day, country, product, amount } of sales.slice(0, 20)) {
  console.log(id, day, country, product, amount.toFixed(2))
}
