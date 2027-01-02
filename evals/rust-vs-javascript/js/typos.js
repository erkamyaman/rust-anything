import { readFileSync } from 'node:fs'

function distance(a, b) {
  const row = []
  for (let j = 0; j <= b.length; j++) row.push(j)
  for (let i = 0; i < a.length; i++) {
    let corner = i
    row[0] = i + 1
    for (let j = 0; j < b.length; j++) {
      const replace = corner + (a[i] === b[j] ? 0 : 1)
      corner = row[j + 1]
      row[j + 1] = Math.min(replace, row[j] + 1, corner + 1)
    }
  }
  return row[b.length]
}

function closest(typo, words) {
  let found = ''
  let least = Infinity
  for (const word of words) {
    const far = distance(typo, word)
    if (far < least) {
      found = word
      least = far
    }
  }
  return found
}

const read = (path) => readFileSync(path, 'utf8').trim().split(/\s+/)
const words = read(process.argv[2])
for (const typo of read(process.argv[3])) {
  console.log(typo, closest(typo, words))
}
