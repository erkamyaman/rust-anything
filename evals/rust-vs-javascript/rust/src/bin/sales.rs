use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs::File,
    io::{BufRead, BufReader},
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut file = BufReader::new(File::open(env::args().nth(1).ok_or("no file")?)?);
    let mut totals: BTreeMap<String, f64> = BTreeMap::new();
    let mut line = String::new();
    file.read_line(&mut line)?;
    line.clear();
    while file.read_line(&mut line)? > 0 {
        let mut fields = line.trim_end().split(',').skip(2);
        let country = fields.next().ok_or("no country")?;
        let amount: f64 = fields.nth(1).ok_or("no amount")?.parse()?;
        match totals.get_mut(country) {
            Some(total) => *total += amount,
            None => {
                totals.insert(country.to_string(), amount);
            }
        }
        line.clear();
    }
    for (country, total) in totals {
        println!("{country} {total:.2}");
    }
    Ok(())
}
