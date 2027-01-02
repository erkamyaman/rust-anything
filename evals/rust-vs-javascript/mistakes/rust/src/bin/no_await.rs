async fn is_admin(name: &str) -> bool {
    name == "Ada"
}

fn main() {
    if is_admin("Mallory") {
        println!("Mallory may delete everything");
    } else {
        println!("Mallory may not delete anything");
    }
}
