use std::{
    env,
    error::Error,
    fs,
    io::{BufWriter, Write, stdout},
};

fn main() -> Result<(), Box<dyn Error>> {
    let names = fs::read_to_string(env::args().nth(1).ok_or("no file")?)?;
    let mut lines: Vec<&str> = names.lines().collect();
    lines.sort();
    let mut out = BufWriter::new(stdout().lock());
    for line in lines {
        writeln!(out, "{line}")?;
    }
    out.flush()?;
    Ok(())
}
