use serde::Deserialize;

#[derive(Deserialize)]
struct Post {
    id: u64,
}

fn main() -> Result<(), serde_json::Error> {
    let post: Post = serde_json::from_str(r#"{ "id": 9007199254740993 }"#)?;
    println!("open post {}", post.id);
    Ok(())
}
