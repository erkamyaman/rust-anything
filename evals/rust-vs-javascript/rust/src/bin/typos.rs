use std::{env, error::Error, fs};

fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut corner = i;
        row[0] = i + 1;
        for (j, y) in b.bytes().enumerate() {
            let replace = corner + usize::from(x != y);
            corner = row[j + 1];
            row[j + 1] = replace.min(row[j] + 1).min(corner + 1);
        }
    }
    row[b.len()]
}

fn closest<'a>(typo: &str, words: &[&'a str]) -> &'a str {
    words
        .iter()
        .min_by_key(|word| distance(typo, word))
        .expect("no words")
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    let words = fs::read_to_string(&args[1])?;
    let words: Vec<&str> = words.split_whitespace().collect();
    for typo in fs::read_to_string(&args[2])?.split_whitespace() {
        println!("{typo} {}", closest(typo, &words));
    }
    Ok(())
}
