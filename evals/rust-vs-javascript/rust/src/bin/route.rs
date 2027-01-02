use std::{cmp::Reverse, collections::BinaryHeap, env, error::Error, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let path = env::args().nth(1).ok_or("no file")?;
    let grid: Vec<Vec<u32>> = fs::read_to_string(path)?
        .lines()
        .map(|line| line.bytes().map(|digit| u32::from(digit - b'0')).collect())
        .collect();
    let (height, width) = (grid.len(), grid[0].len());
    let mut best: Vec<Vec<Option<u32>>> = vec![vec![None; width]; height];
    let mut queue = BinaryHeap::from([Reverse((0, 0, 0))]);
    while let Some(Reverse((cost, y, x))) = queue.pop() {
        if best[y][x].is_some() {
            continue;
        }
        best[y][x] = Some(cost);
        for (ny, nx) in [
            (y.wrapping_sub(1), x),
            (y + 1, x),
            (y, x.wrapping_sub(1)),
            (y, x + 1),
        ] {
            if ny < height && nx < width && best[ny][nx].is_none() {
                queue.push(Reverse((cost + grid[ny][nx], ny, nx)));
            }
        }
    }
    println!("{}", best[height - 1][width - 1].ok_or("no way")?);
    Ok(())
}
