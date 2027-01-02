interface Body {
  x: number
  y: number
  z: number
  vx: number
  vy: number
  vz: number
  mass: number
}

function step(bodies: Body[], dt: number): void {
  for (let i = 0; i < bodies.length; i++) {
    const a = bodies[i]
    for (let j = i + 1; j < bodies.length; j++) {
      const b = bodies[j]
      const dx = a.x - b.x
      const dy = a.y - b.y
      const dz = a.z - b.z
      const squared = dx * dx + dy * dy + dz * dz
      const pull = dt / (squared * Math.sqrt(squared))
      a.vx -= dx * b.mass * pull
      a.vy -= dy * b.mass * pull
      a.vz -= dz * b.mass * pull
      b.vx += dx * a.mass * pull
      b.vy += dy * a.mass * pull
      b.vz += dz * a.mass * pull
    }
  }
  for (const body of bodies) {
    body.x += dt * body.vx
    body.y += dt * body.vy
    body.z += dt * body.vz
  }
}

function energy(bodies: Body[]): number {
  let total = 0
  for (const { vx, vy, vz, mass } of bodies) {
    total += 0.5 * mass * (vx * vx + vy * vy + vz * vz)
  }
  for (const [i, a] of bodies.entries()) {
    for (const b of bodies.slice(i + 1)) {
      const dx = a.x - b.x
      const dy = a.y - b.y
      const dz = a.z - b.z
      total -= (a.mass * b.mass) / Math.sqrt(dx * dx + dy * dy + dz * dz)
    }
  }
  return total
}

const bodies: Body[] = [
  [0, 0, 0, 0, 0, 0, 39.47841760435743],
  [4.84143144, -1.16032004, -0.10362204, 0.60632639, 2.81198684, -0.02521836, 0.03769367],
  [8.34336671, 4.12479856, -0.4035234, -1.01077434, 1.82566237, 0.00841576, 0.01128633],
  [12.89436956, -15.1111514, -0.22330757, 1.082791, 0.86871301, -0.01083263, 0.00172372],
  [15.37969711, -25.9193146, 0.17925877, 0.97909073, 0.59469899, -0.03475595, 0.00203368],
].map(([x, y, z, vx, vy, vz, mass]) => ({ x, y, z, vx, vy, vz, mass }))

console.log(energy(bodies))
for (let n = Number(process.argv[2]); n > 0; n--) step(bodies, 0.01)
console.log(energy(bodies))
