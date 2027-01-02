use std::{
    env,
    error::Error,
    fs,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

use http_body_util::{BodyExt, Empty};
use hyper::{Request, StatusCode, body::Bytes, client::conn::http1, header::HOST};
use hyper_util::rt::TokioIo;
use tokio::{net::TcpStream, task::JoinSet};

type Failure = Box<dyn Error + Send + Sync>;

async fn visit(
    address: String,
    paths: Arc<Vec<String>>,
    next: Arc<AtomicUsize>,
    requests: usize,
) -> Result<usize, Failure> {
    let (mut server, connection) =
        http1::handshake(TokioIo::new(TcpStream::connect(&address).await?)).await?;
    tokio::spawn(connection);
    let mut bytes = 0;
    loop {
        let at = next.fetch_add(1, Ordering::Relaxed);
        if at >= requests {
            return Ok(bytes);
        }
        let path = &paths[at % paths.len()];
        let request = Request::get(path)
            .header(HOST, &address)
            .body(Empty::<Bytes>::new())?;
        server.ready().await?;
        let response = server.send_request(request).await?;
        if response.status() != StatusCode::OK {
            return Err(format!("{path}: {}", response.status()).into());
        }
        bytes += response.into_body().collect().await?.to_bytes().len();
    }
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let args: Vec<String> = env::args().collect();
    let paths = Arc::new(
        fs::read_to_string(&args[2])?
            .lines()
            .map(String::from)
            .collect::<Vec<_>>(),
    );
    let (connections, requests): (usize, usize) = (args[3].parse()?, args[4].parse()?);
    let next = Arc::new(AtomicUsize::new(0));
    let start = Instant::now();
    let mut visitors = JoinSet::new();
    for _ in 0..connections {
        visitors.spawn(visit(
            args[1].clone(),
            paths.clone(),
            next.clone(),
            requests,
        ));
    }
    let mut bytes = 0;
    while let Some(visitor) = visitors.join_next().await {
        bytes += visitor??;
    }
    println!("{} {bytes}", start.elapsed().as_secs_f64());
    Ok(())
}
