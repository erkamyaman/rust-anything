use std::{sync::Mutex, thread, time::Duration};

fn deposit(balance: &Mutex<i32>, amount: i32) {
    let before = *balance.lock().unwrap();
    thread::sleep(Duration::from_millis(50));
    *balance.lock().unwrap() = before + amount;
}

fn main() {
    let balance = Mutex::new(100);
    thread::scope(|threads| {
        threads.spawn(|| deposit(&balance, 10));
        threads.spawn(|| deposit(&balance, 20));
    });
    println!("balance {}", balance.lock().unwrap());
}
