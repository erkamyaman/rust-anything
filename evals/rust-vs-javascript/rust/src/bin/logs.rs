use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs::File,
    io::{BufRead, BufReader},
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut log = BufReader::new(File::open(env::args().nth(1).ok_or("no file")?)?);
    let mut paths: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut line = String::new();
    while log.read_line(&mut line)? > 0 {
        let mut fields = line.trim_end().split(' ').skip(6);
        let path = fields.next().ok_or("no path")?;
        let status = fields.nth(1).ok_or("no status")?;
        let size: u64 = fields.next().ok_or("no size")?.parse()?;
        let failed = u64::from(status >= "500");
        match paths.get_mut(path) {
            Some((sent, errors)) => {
                *sent += size;
                *errors += failed;
            }
            None => {
                paths.insert(path.to_string(), (size, failed));
            }
        }
        line.clear();
    }
    for (path, (sent, errors)) in paths {
        println!("{path} {sent} {errors}");
    }
    Ok(())
}
