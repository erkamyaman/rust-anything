struct Guest {
    name: &'static str,
    table: u32,
}

fn main() {
    let guests = [
        Guest {
            name: "Ada",
            table: 4,
        },
        Guest {
            name: "Grace",
            table: 7,
        },
    ];
    let linus = guests.iter().find(|guest| guest.name == "Linus");
    println!("Linus sits at table {}", linus.table);
}
