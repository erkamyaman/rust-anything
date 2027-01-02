import { readFileSync } from 'node:fs'

const before = (a, b) => a.cost - b.cost || a.y - b.y || a.x - b.x

function push(heap, spot) {
  let i = heap.length
  while (i > 0) {
    const parent = (i - 1) >> 1
    if (before(heap[parent], spot) <= 0) break
    heap[i] = heap[parent]
    i = parent
  }
  heap[i] = spot
}

function pop(heap) {
  const first = heap[0]
  const last = heap.pop()
  if (heap.length === 0) return first
  let i = 0
  while (true) {
    let child = 2 * i + 1
    if (child >= heap.length) break
    if (child + 1 < heap.length && before(heap[child + 1], heap[child]) < 0) child++
    if (before(last, heap[child]) <= 0) break
    heap[i] = heap[child]
    i = child
  }
  heap[i] = last
  return first
}

const grid = readFileSync(process.argv[2], 'utf8').trim().split('\n').map((line) => [...line].map(Number))
const height = grid.length
const width = grid[0].length
const best = grid.map((row) => row.map(() => -1))
const todo = [{ cost: 0, y: 0, x: 0 }]
while (todo.length > 0) {
  const { cost, y, x } = pop(todo)
  if (best[y][x] >= 0) continue
  best[y][x] = cost
  for (const [ny, nx] of [[y - 1, x], [y + 1, x], [y, x - 1], [y, x + 1]]) {
    if (ny >= 0 && ny < height && nx >= 0 && nx < width && best[ny][nx] < 0) {
      push(todo, { cost: cost + grid[ny][nx], y: ny, x: nx })
    }
  }
}
console.log(best[height - 1][width - 1])
