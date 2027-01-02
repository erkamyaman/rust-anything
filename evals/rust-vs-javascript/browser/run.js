import { readFileSync } from 'node:fs'

const [file, steps] = process.argv.slice(2)
const { instance } = await WebAssembly.instantiate(readFileSync(file))
console.log(instance.exports.energy_after(0))
console.log(instance.exports.energy_after(Number(steps)))
