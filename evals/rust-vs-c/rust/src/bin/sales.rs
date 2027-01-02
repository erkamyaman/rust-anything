use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs::File,
    io::{BufRead, BufReader},
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut file = BufReader::new(File::open(env::args().nth(1).ok_or("no file")?)?);
    let mut totals: BTreeMap<Vec<u8>, f64> = BTreeMap::new();
    let mut line = Vec::new();
    file.read_until(b'\n', &mut line)?;
    line.clear();
    while file.read_until(b'\n', &mut line)? > 0 {
        let mut fields = line.trim_ascii_end().split(|byte| *byte == b',').skip(2);
        let country = fields.next().ok_or("no country")?;
        let amount: f64 = str::from_utf8(fields.nth(1).ok_or("no amount")?)?.parse()?;
        match totals.get_mut(country) {
            Some(total) => *total += amount,
            None => {
                totals.insert(country.to_vec(), amount);
            }
        }
        line.clear();
    }
    for (country, total) in totals {
        println!("{} {total:.2}", String::from_utf8(country)?);
    }
    Ok(())
}
