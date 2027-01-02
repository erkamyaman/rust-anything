enum Plan {
    Free,
    Pro,
    Team,
}

fn price(plan: Plan) -> i32 {
    match plan {
        Plan::Free => 0,
        Plan::Pro => 9,
    }
}

fn main() {
    println!("a team pays {}", price(Plan::Team));
}
