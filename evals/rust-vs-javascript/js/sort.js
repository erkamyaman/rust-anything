import { readFileSync } from 'node:fs'

const lines = readFileSync(process.argv[2], 'utf8').trimEnd().split('\n')
lines.sort()
process.stdout.write(lines.join('\n') + '\n')
