struct Order {
    price: i32,
    shipping: i32,
}

fn main() {
    let order = Order {
        price: 100,
        shipping: 5,
    };
    println!("you pay {}", order.price + order.shiping);
}
