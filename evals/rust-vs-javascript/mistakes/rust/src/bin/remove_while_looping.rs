fn main() {
    let mut guests = vec!["Ada", "Bob (cancelled)", "Cem (cancelled)", "Dilek"];
    for (i, guest) in guests.iter().enumerate() {
        if guest.contains("cancelled") {
            guests.remove(i);
        }
    }
    println!("coming: {}", guests.join(", "));
}
