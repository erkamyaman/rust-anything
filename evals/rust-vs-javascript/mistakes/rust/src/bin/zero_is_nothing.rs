fn shipping(agreed: Option<i32>) -> i32 {
    agreed.unwrap_or(5)
}

fn main() {
    println!("free shipping costs {}", shipping(Some(0)));
}
