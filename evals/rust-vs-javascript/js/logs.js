import { open } from 'node:fs/promises'

const file = await open(process.argv[2])
const paths = new Map()
for await (const line of file.readLines()) {
  const fields = line.split(' ')
  const path = fields[6]
  let seen = paths.get(path)
  if (!seen) {
    seen = { sent: 0, errors: 0 }
    paths.set(path, seen)
  }
  seen.sent += Number(fields[9])
  if (fields[8] >= '500') seen.errors++
}
for (const path of [...paths.keys()].sort()) {
  const { sent, errors } = paths.get(path)
  console.log(path, sent, errors)
}
