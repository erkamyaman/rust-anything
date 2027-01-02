fn bytes(width: i32, height: i32) -> i32 {
    width * height * 4
}

fn main() {
    println!("the picture needs {} bytes", bytes(30000, 30000));
}
