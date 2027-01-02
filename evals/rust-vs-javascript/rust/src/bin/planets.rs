use std::{env, error::Error};

struct Body {
    x: f64,
    y: f64,
    z: f64,
    vx: f64,
    vy: f64,
    vz: f64,
    mass: f64,
}

fn body([x, y, z, vx, vy, vz, mass]: [f64; 7]) -> Body {
    Body {
        x,
        y,
        z,
        vx,
        vy,
        vz,
        mass,
    }
}

fn step(bodies: &mut [Body], dt: f64) {
    for i in 0..bodies.len() {
        let (left, right) = bodies.split_at_mut(i + 1);
        let a = &mut left[i];
        for b in right {
            let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
            let squared = dx * dx + dy * dy + dz * dz;
            let pull = dt / (squared * squared.sqrt());
            a.vx -= dx * b.mass * pull;
            a.vy -= dy * b.mass * pull;
            a.vz -= dz * b.mass * pull;
            b.vx += dx * a.mass * pull;
            b.vy += dy * a.mass * pull;
            b.vz += dz * a.mass * pull;
        }
    }
    for body in bodies {
        body.x += dt * body.vx;
        body.y += dt * body.vy;
        body.z += dt * body.vz;
    }
}

fn energy(bodies: &[Body]) -> f64 {
    let mut total = 0.0;
    for body in bodies {
        total += 0.5 * body.mass * (body.vx * body.vx + body.vy * body.vy + body.vz * body.vz);
    }
    for (i, a) in bodies.iter().enumerate() {
        for b in &bodies[i + 1..] {
            let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
            total -= a.mass * b.mass / (dx * dx + dy * dy + dz * dz).sqrt();
        }
    }
    total
}

fn main() -> Result<(), Box<dyn Error>> {
    let steps: u32 = env::args().nth(1).ok_or("no number of steps")?.parse()?;
    let mut bodies = [
        body([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 39.47841760435743]),
        body([
            4.84143144,
            -1.16032004,
            -0.10362204,
            0.60632639,
            2.81198684,
            -0.02521836,
            0.03769367,
        ]),
        body([
            8.34336671,
            4.12479856,
            -0.4035234,
            -1.01077434,
            1.82566237,
            0.00841576,
            0.01128633,
        ]),
        body([
            12.89436956,
            -15.11115140,
            -0.22330757,
            1.08279100,
            0.86871301,
            -0.01083263,
            0.00172372,
        ]),
        body([
            15.37969711,
            -25.91931460,
            0.17925877,
            0.97909073,
            0.59469899,
            -0.03475595,
            0.00203368,
        ]),
    ];
    println!("{}", energy(&bodies));
    for _ in 0..steps {
        step(&mut bodies, 0.01);
    }
    println!("{}", energy(&bodies));
    Ok(())
}
