use std::{
    env,
    error::Error,
    fs,
    io::{BufWriter, Write, stdout},
};

fn main() -> Result<(), Box<dyn Error>> {
    let names = fs::read(env::args().nth(1).ok_or("no file")?)?;
    let text = names.strip_suffix(b"\n").unwrap_or(&names);
    let mut lines: Vec<&[u8]> = text.split(|byte| *byte == b'\n').collect();
    lines.sort_unstable();
    let mut out = BufWriter::new(stdout().lock());
    for line in lines {
        out.write_all(line)?;
        out.write_all(b"\n")?;
    }
    out.flush()?;
    Ok(())
}
