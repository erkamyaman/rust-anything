use std::{
    collections::HashMap,
    env,
    error::Error,
    fs::File,
    io::{BufRead, BufReader},
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut text = BufReader::new(File::open(env::args().nth(1).ok_or("no file")?)?);
    let mut counts: HashMap<String, u64> = HashMap::new();
    let mut line = String::new();
    while text.read_line(&mut line)? > 0 {
        for word in line.split_whitespace() {
            match counts.get_mut(word) {
                Some(count) => *count += 1,
                None => {
                    counts.insert(word.to_string(), 1);
                }
            }
        }
        line.clear();
    }
    let mut counts: Vec<(String, u64)> = counts.into_iter().collect();
    counts.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (word, count) in counts.iter().take(20) {
        println!("{word} {count}");
    }
    Ok(())
}
