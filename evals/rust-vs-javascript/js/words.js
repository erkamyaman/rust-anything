import { open } from 'node:fs/promises'

const file = await open(process.argv[2])
const counts = new Map()
for await (const line of file.readLines()) {
  for (const word of line.trim().split(/\s+/)) {
    counts.set(word, (counts.get(word) ?? 0) + 1)
  }
}
const sorted = [...counts].sort(([a, m], [b, n]) => n - m || (a < b ? -1 : 1))
for (const [word, count] of sorted.slice(0, 20)) {
  console.log(word, count)
}
