use std::{
    env,
    error::Error,
    fs::File,
    io::{BufRead, BufReader},
};

struct Sale {
    id: i64,
    day: String,
    country: String,
    product: String,
    amount: f64,
}

fn sale(line: &str) -> Result<Sale, Box<dyn Error>> {
    let mut fields = line.split(',');
    let mut next = || fields.next().ok_or("not a sale");
    Ok(Sale {
        id: next()?.parse()?,
        day: next()?.to_string(),
        country: next()?.to_string(),
        product: next()?.to_string(),
        amount: next()?.parse()?,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut file = BufReader::new(File::open(env::args().nth(1).ok_or("no file")?)?);
    let mut sales = Vec::new();
    let mut line = String::new();
    file.read_line(&mut line)?;
    line.clear();
    while file.read_line(&mut line)? > 0 {
        sales.push(sale(line.trim_end())?);
        line.clear();
    }
    sales.sort_unstable_by(|a, b| b.amount.total_cmp(&a.amount).then(a.id.cmp(&b.id)));
    for sale in sales.iter().take(20) {
        println!(
            "{} {} {} {} {:.2}",
            sale.id, sale.day, sale.country, sale.product, sale.amount
        );
    }
    Ok(())
}
