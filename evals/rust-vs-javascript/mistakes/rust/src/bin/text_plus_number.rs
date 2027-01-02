use std::collections::HashMap;

fn main() {
    let form = HashMap::from([("price", "100")]);
    let shipping = 5;
    println!("you pay {}", form["price"] + shipping);
}
