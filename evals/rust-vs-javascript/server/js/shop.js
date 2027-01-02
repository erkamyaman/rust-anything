import { readFileSync } from 'node:fs'
import { createServer } from 'node:http'

const [file, address] = process.argv.slice(2)
const products = JSON.parse(readFileSync(file, 'utf8'))
const names = products.map((product) => product.name.toLowerCase())
const byId = new Map(products.map((product) => [product.id, product]))

const number = (text) => (/^\d{1,9}$/.test(text) ? Number(text) : undefined)

function decoded(text) {
  try {
    return decodeURIComponent(text)
  } catch {
    return ''
  }
}

function answer(response, status, value) {
  response.statusCode = status
  response.setHeader('content-type', 'application/json')
  response.end(JSON.stringify(value))
}

function product(response, id) {
  const found = byId.get(number(id))
  if (found) answer(response, 200, found)
  else answer(response, 404, { error: 'no such product' })
}

function compare(a, b) {
  if (a.price !== b.price) return a.price - b.price
  if (a.name !== b.name) return a.name < b.name ? -1 : 1
  return a.id - b.id
}

function search(response, query) {
  const word = (query.get('q') ?? '').toLowerCase()
  if (word === '') {
    answer(response, 400, { error: 'bad query' })
    return
  }
  const limit = number(query.get('limit')) ?? 20
  const found = products.filter((_, i) => names[i].includes(word)).sort(compare)
  answer(response, 200, { total: found.length, products: found.slice(0, Math.min(limit, 100)) })
}

const server = createServer((request, response) => {
  const [path] = request.url.split('?', 1)
  const id = /^\/products\/([^/]+)$/.exec(path)
  if (id) product(response, decoded(id[1]))
  else if (path === '/search') search(response, new URLSearchParams(request.url.slice(path.length)))
  else answer(response, 404, { error: 'no such page' })
})

const [host, port] = address.split(':')
server.listen(Number(port), host, () => console.log(`${host}:${server.address().port}`))
