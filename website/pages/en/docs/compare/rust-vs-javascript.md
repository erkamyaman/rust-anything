---
title: "Rust vs JavaScript and TypeScript: 8 programs, 12 mistakes"
description: "Same programs, same answers: Rust was 2.4 to 7 times as fast as Node and needed less memory. Then 12 classic mistakes, and which ones TypeScript finds."
---

# Rust vs JavaScript and TypeScript

**Rust is faster and needs less memory, often far less. For what people see in a browser, stay with JavaScript or TypeScript.** We measured eight programs and a small web service that give exactly the same answers in both languages. Then we planted twelve classic mistakes. In ten of them JavaScript ran on with a wrong result. TypeScript finds four of the twelve before the start. In Rust, two got through.

## Is Rust faster than JavaScript?

| Program | JavaScript | Rust |
| --- | ---: | ---: |
| Move the sun and 4 planets, 10 million steps | 0.47 s | 0.20 s |
| Find the closest of 4,890 words for 100 typos | 0.13 s | 0.033 s |
| Find the cheapest way through an 800 by 800 grid | 0.21 s | 0.077 s |
| Load 2 million sales as objects and sort them | 1.44 s | 0.45 s |
| Add up 2 million CSV rows by country | 0.54 s | 0.18 s |
| Count 18 million words | 1.97 s | 0.44 s |
| Sort 3 million names | 2.92 s | 0.40 s |
| Read 3 million log lines | 1.08 s | 0.38 s |

Each time covers the whole program: start, read the file, do the work, print. JavaScript ran in Node.js.

Rust was faster in all eight, by 2.4 to 7 times. The gap is smallest for the planets. They only calculate with numbers, and Node [turns such code into machine code](https://nodejs.org/learn/getting-started/the-v8-javascript-engine) while it runs. It is largest when millions of names are sorted. Part of that is special to Node: names cut out of one long text compare slowly.

**TypeScript is as fast as JavaScript.** Node removes the types and runs what is left. That takes about 25 ms at the start, and then both run the same code. The planets took 0.48 s in JavaScript and 0.51 s in TypeScript.

## What about a web service?

We wrote the same small shop twice, with Node's own web server and with `axum` in Rust. It knows 10,000 products and answers two kinds of requests: one product, or a search. Both gave the same answers to 5,107 requests, broken ones included. Node runs your code on one processor core, so Rust got one core too.

| On one core | JavaScript | Rust |
| --- | ---: | ---: |
| Processor time for 100,000 products | 0.66 s | 0.40 s |
| Processor time for 100,000 searches | 28 s | 13 s |
| Highest memory | 115 MB | 7.9 MB |
| Lines of code | 48 | 115 |
| Packages from outside | 0 | 51 |

Rust needed 0.6 times the processor time for the products and less than half for the searches. To use more cores with Node, you start several copies or worker threads. Each one keeps its own objects in memory. Rust shares one memory between all cores.

**But watch the number of threads.** Without a limit the Rust service starts one for every core, ten on our Mac. Then the 100,000 products took 1.63 s of processor time, more than twice as much as Node. Most of the extra time went to the operating system, not to our code. `TOKIO_WORKER_THREADS=1` in front of the command gives the numbers in the table. With 2, the products already cost more than in Node.

Our shop has no database. A service that mostly waits for one gains less.

## How much memory do they need?

| Program | JavaScript | Rust |
| --- | ---: | ---: |
| Print one line | 54 MB | 1.7 MB |
| Log lines, one at a time | 96 MB | 1.7 MB |
| 2 million sales as objects | 518 MB | 276 MB |
| 3 million names | 609 MB | 124 MB |

Node brings a whole engine along, so even one printed line needs 54 MB. That matters when you run many small programs next to each other.

## What happens when you make a mistake?

We wrote twelve small programs, each with one mistake that JavaScript programmers know well. We ran them in Node, asked TypeScript in strict mode, and wrote the same mistake in Rust.

| The mistake, and what JavaScript does | TypeScript | Rust |
| --- | --- | --- |
| Forget to wait for an answer. **Everybody is an admin** | Finds it | Doesn't compile |
| Misspell a name. **The price is NaN** | Finds it | Doesn't compile |
| Forget a case. **A team pays "undefined"** | Finds it | Doesn't compile |
| Forget that a search may find nothing. It stops with an error | Finds it | Doesn't compile |
| Add 5 to a form field that says 100. **You pay 1005** | Silent | Doesn't compile |
| Remove from a list while going through it. **A guest who cancelled stays** | Silent | Doesn't compile |
| Trust a file where paid is `"false"`. **The order is shipped** | Silent | Stops with a message |
| Sort numbers. **100, 40, 5** | Silent | Right: 5, 40, 100 |
| Treat 0 as "nothing". **Free shipping costs 5** | Silent | Right: 0 |
| Read a long ID from JSON. **Another post opens** | Silent | Right |
| Two deposits at the same time. **One is lost** | Silent | **One is lost** |
| Multiply past the largest 32-bit number. Right: 3.6 billion | Nothing to find | Stops in a debug build. **Minus 695 million** in a release build |

JavaScript: 10 wrong results, 1 stop, 1 right answer. TypeScript finds 4 of them. The linter [typescript-eslint](https://typescript-eslint.io/rules/) has rules against 5 more, if you switch them on. Its rule for the form field needs the strict settings.

Rust: 6 don't compile, 3 are right, 1 stops, 2 get through.

JavaScript wins the last row, because its numbers don't end at 32 bits. They have another limit: above 9,007,199,254,740,991 they skip some numbers. That is how the long ID opened another post.

## TypeScript's types are gone when the program runs

TypeScript checks your code while you write it. Then the types are removed, and nobody checks what comes in later: a file, a form, an answer from another server. That is how the text `"false"` became a yes in our table.

In TypeScript you add a library such as [Zod](https://zod.dev) for that. In Rust you add one too, [`serde`](https://serde.rs). It checks the JSON against the type you already wrote.

## Can Rust run in the browser?

Yes, as WebAssembly, and that pays for long computations. In Node, our planets took 0.33 s as WebAssembly, 0.48 s in JavaScript and 0.20 s as a normal Rust program.

It doesn't pay when many texts go back and forth, because each one has to be copied. One team measured that and went back: the parser of openui-lang [moved from Rust to TypeScript](https://www.openui.com/blog/rust-wasm-parser) and got 2.2 to 4.6 times faster.

## What JavaScript does better

- **It runs in every browser**, without a detour.
- **There is nothing to build.** Save the file and run it. Our eight small Rust programs take 0.49 s to compile at the same time, or 2.02 s one after the other, and the first build of the shop takes about 7 seconds.
- **Almost everybody knows it.** In the [2026 Stack Overflow survey](https://survey.stackoverflow.co/2026/technology/data) 62% had worked with JavaScript in the past year, 44% with TypeScript and 18% with Rust.
- **It is easier to learn.** In Rust you first have to learn who owns each value. That can be learned: at Google, more than two thirds of the developers [felt confident within two months](https://opensource.googleblog.com/2023/06/rust-fact-vs-fiction-5-insights-from-googles-rust-journey-2022.html).

## What Rust does better

- **Speed and memory**, as measured above.
- **It finds half of these mistakes before the program runs**, as the table shows.
- **It uses all processor cores.** Threads can work on the same data, and the compiler makes sure that they don't change it at the same moment.
- **The program is small.** Our eight have 0.5 MB each, and the shop has 1.9 MB. Nothing else is needed. A JavaScript program needs Node, and Node has 147 MB.

## Who moved, and was it worth it?

[48 programs on our list](/docs/migrate/rewritten-in-rust#from-javascript-and-typescript) started in JavaScript or TypeScript. Three of them:

- **pnpm 12** installs a test project in 4.45 seconds [instead of 7.26](https://pnpm.io/benchmarks). With nothing to do it takes 16 ms instead of 474.
- **Prime Video** moved the interface of its TV app. On a very slow TV the longest wait after a key press fell [from 247 to 33 ms](https://www.infoq.com/presentations/prime-video-rust/).
- **Wix** moved a log parser. A large file takes 1.1 seconds [instead of 5.9](https://gal.hagever.com/posts/my-node-js-is-a-bit-rusty), and 1.75 MB of memory instead of 381.

Others decided against it. [ESLint stays in JavaScript](https://github.com/eslint/eslint/discussions/21626). Its volunteers lack the time, and keeping all its plugins working would be very hard. TypeScript's own compiler did leave JavaScript, but [for Go](https://github.com/microsoft/typescript-go/discussions/411).

## Can you use both?

Yes, and for most projects that is the best way: JavaScript for the interface, Rust for the part that computes. Just don't move too little. We moved one function of the typo program with Rust Anything, and then the loop around it. All recorded answers stayed the same.

| The typo program | Time |
| --- | ---: |
| All in JavaScript | 0.13 s |
| The function that compares two words, in Rust | 0.13 s |
| The loop around it, in Rust | 0.051 s |
| All in Rust | 0.032 s |

The program calls the function 489,000 times, and every call from Node into Rust costs extra. The loop needs only one call. `rust-anything bench` tells you before you ship. [How to move TypeScript to Rust](/docs/migrate/typescript-to-rust).

## How we measured

- Both versions take the same steps, in plain code: text as text, and the sort function each language brings along. The eight programs use no packages.
- On our [C page](/docs/compare/rust-vs-c) four of the Rust programs are faster. They are written closer to C there, three of them with raw bytes instead of text.
- A script compares the complete output first. It stops if one byte differs.
- Then each program runs 15 times and the web service 5 times, both languages in turn. The tables show the median.
- Node 26.13.0, TypeScript 7.1.2 in strict mode and Rust 1.100.0, with their normal release settings.
- MacBook with an Apple M4 and 16 GB, on 1 and 2 January 2027.
- Node's `line` event, or cutting the lines by hand, makes four of the JavaScript programs 5 to 18% faster. We kept the loop most people would write.
- Not measured: Bun, Deno, Linux, Windows, a database.

The programs, the shop and the mistakes are in [evals/rust-vs-javascript](https://github.com/erkamyaman/rust-anything/tree/main/evals/rust-vs-javascript). Run them yourself. You need Python 3.11, Node 24 and Rust with the WebAssembly target (`rustup target add wasm32-unknown-unknown`). The first script writes 1.6 GB of test data:

```sh
git clone --depth 1 https://github.com/erkamyaman/rust-anything
cd rust-anything/evals/rust-vs-javascript
python3 run.py
python3 server.py --threads 1
python3 mistakes.py
```

## Questions

### Is Rust faster than JavaScript?

Yes. Our eight programs were 2.4 to 7 times as fast in Rust, and on one core a small web service needed about half the processor time.

### Is Rust faster than TypeScript?

By the same amount. TypeScript turns into JavaScript before it runs, so the two have the same speed.

### Should I learn Rust or TypeScript?

TypeScript, if you build websites and apps. Rust, if you write tools, parsers or services where speed and memory cost money. Many projects use both.

### Will Rust replace JavaScript?

No. The browser speaks JavaScript, and Rust reaches the page only through it. What moves to Rust are the tools around it, such as package managers and bundlers.

### Can I call Rust from Node.js?

Yes, with [napi-rs](/docs/compare/napi-rs). Each call costs extra, so let Rust do a lot of work per call.

### Is Rust good for web development?

For the server, yes, when processor time or memory is a large part of your bill. For the pages themselves, TypeScript is the shorter way.

## Where Pro helps

Everything on this page is free. [Rust Anything Pro](/pro) helps when a whole program moves. It knows what replaces 45 npm packages and 32 parts of JavaScript and Node, such as `Date`, and where the answers differ, and its skills cover [web services](/pro#port-web-server), [command line tools](/pro#port-cli) and [databases](/pro#port-database-layer).

Next: [TypeScript to Rust](/docs/migrate/typescript-to-rust) · [Rust vs Python](/docs/compare/rust-vs-python) · [Programs that left JavaScript](/docs/migrate/rewritten-in-rust#from-javascript-and-typescript)
