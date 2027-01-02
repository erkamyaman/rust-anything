use serde::Deserialize;

#[derive(Deserialize)]
struct Order {
    paid: bool,
}

fn main() -> Result<(), serde_json::Error> {
    let order: Order = serde_json::from_str(r#"{ "id": 7, "paid": "false" }"#)?;
    println!(
        "{}",
        if order.paid {
            "ship it"
        } else {
            "wait for the money"
        }
    );
    Ok(())
}
