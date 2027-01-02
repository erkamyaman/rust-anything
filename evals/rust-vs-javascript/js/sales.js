import { open } from 'node:fs/promises'

const file = await open(process.argv[2])
const totals = new Map()
let header = true
for await (const line of file.readLines()) {
  if (header) {
    header = false
    continue
  }
  const fields = line.split(',')
  totals.set(fields[2], (totals.get(fields[2]) ?? 0) + Number(fields[4]))
}
for (const country of [...totals.keys()].sort()) {
  console.log(country, totals.get(country).toFixed(2))
}
