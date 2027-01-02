use std::{collections::HashMap, env, error::Error, fs, sync::Arc};

use axum::{
    Json, Router,
    extract::{Path, Query, State, rejection::PathRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;

#[derive(Deserialize, Serialize)]
struct Product {
    id: u32,
    name: String,
    category: String,
    price: u32,
    stock: u32,
    tags: Vec<String>,
}

#[derive(Serialize)]
struct Found<'a> {
    total: usize,
    products: &'a [&'a Product],
}

#[derive(Serialize)]
struct Problem {
    error: &'static str,
}

struct Shop {
    products: Vec<Product>,
    names: Vec<String>,
    by_id: HashMap<u32, usize>,
}

fn open(path: &str) -> Result<Shop, Box<dyn Error>> {
    let products: Vec<Product> = serde_json::from_slice(&fs::read(path)?)?;
    Ok(Shop {
        names: products
            .iter()
            .map(|product| product.name.to_lowercase())
            .collect(),
        by_id: products
            .iter()
            .enumerate()
            .map(|(at, product)| (product.id, at))
            .collect(),
        products,
    })
}

fn number(text: &str) -> Option<u32> {
    let plain = text.len() < 10 && text.bytes().all(|byte| byte.is_ascii_digit());
    if plain { text.parse().ok() } else { None }
}

fn answer(status: StatusCode, value: &impl Serialize) -> Response {
    (status, Json(value)).into_response()
}

async fn product(
    State(shop): State<Arc<Shop>>,
    id: Result<Path<String>, PathRejection>,
) -> Response {
    let id = id.ok().and_then(|Path(id)| number(&id));
    match id.and_then(|id| shop.by_id.get(&id)) {
        Some(&at) => answer(StatusCode::OK, &shop.products[at]),
        None => answer(
            StatusCode::NOT_FOUND,
            &Problem {
                error: "no such product",
            },
        ),
    }
}

async fn search(
    State(shop): State<Arc<Shop>>,
    Query(query): Query<Vec<(String, String)>>,
) -> Response {
    let get = |wanted| {
        query
            .iter()
            .find(|(name, _)| name == wanted)
            .map_or("", |(_, value)| value)
    };
    let word = get("q").to_lowercase();
    if word.is_empty() {
        return answer(StatusCode::BAD_REQUEST, &Problem { error: "bad query" });
    }
    let limit = number(get("limit")).unwrap_or(20) as usize;
    let mut found: Vec<&Product> = shop
        .names
        .iter()
        .zip(&shop.products)
        .filter(|(name, _)| name.contains(&word))
        .map(|(_, product)| product)
        .collect();
    found.sort_unstable_by(|a, b| (a.price, &a.name, a.id).cmp(&(b.price, &b.name, b.id)));
    let products = &found[..limit.min(100).min(found.len())];
    answer(
        StatusCode::OK,
        &Found {
            total: found.len(),
            products,
        },
    )
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    let shop = Arc::new(open(&args[1])?);
    let listener = TcpListener::bind(&args[2]).await?;
    println!("{}", listener.local_addr()?);
    let app = Router::new()
        .route("/products/{id}", get(product))
        .route("/search", get(search))
        .with_state(shop);
    axum::serve(listener, app).await?;
    Ok(())
}
