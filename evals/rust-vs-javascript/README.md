# Rust vs JavaScript and TypeScript

Nine small programs and a small web service in both languages, and twelve classic mistakes. The results are on [rustanything.ai](https://rustanything.ai/docs/compare/rust-vs-javascript).

```sh
python3 run.py
python3 server.py --threads 1
python3 mistakes.py
```

You need Python 3.11 or newer, Node 24 or newer, and Rust with the WebAssembly target (`rustup target add wasm32-unknown-unknown`). macOS and Linux only.

`run.py` uses the test data of [the Python page](../rust-vs-python) and writes it first if it is missing (1.6 GB). Both versions read the files as text, line by line. It compares the complete output and stops if one byte differs. Then it runs every program 15 times, JavaScript and Rust in turn, and prints the medians. At the end it runs the planets four ways: JavaScript, TypeScript, Rust as WebAssembly inside Node, and Rust.

`server.py` starts the same web service in Node (`node:http`) and in Rust (`axum`) with 10,000 products. It sends both the same 5,107 requests, with unknown products and broken searches among them, and stops if one answer differs. Then it measures two kinds of request, one product and a search: 200,000 requests over 32 connections, five times for each language. It prints the CPU time of the service, without loading the products, and its peak memory. The load generator runs on the same machine, so read the requests a second as a side number.

`mistakes.py` runs each mistake in Node, asks the TypeScript compiler about it in strict mode, and then builds and runs the same mistake in Rust. `--only too_big` shows one.

| Option | Script | What it does |
| --- | --- | --- |
| `--node PATH` | all | Another Node |
| `--tsc COMMAND...` | `mistakes.py` | Another TypeScript, for example `--tsc node_modules/.bin/tsc`. Without it, `npx` fetches the newest |
| `--runs 5` | `run.py`, `server.py` | Fewer or more runs |
| `--only typos,route` | `run.py`, `mistakes.py` | Only these |
| `--data FOLDER` | `run.py` | Keep the test data somewhere else |
| `--requests 50000`, `--connections 8` | `server.py` | Another load |
| `--threads 1` | `server.py` | Limits the threads of the Rust service (`TOKIO_WORKER_THREADS`). Without it, one for every core |
| `--save results.json` | `run.py`, `server.py` | Save the medians |

Both versions take the same steps, in plain code. If you know a fairer way to write one of them, open an issue.
