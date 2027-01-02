---
title: "Rust vs Python: 10 programs measured, same answers"
description: "Ten programs, same output in both languages. Rust ran nine of them 2 to 103 times faster and one no faster. When to pick which, and how to use both."
---

# Rust vs Python

**Rust is much faster than Python when your own loops do the work, and no faster when Python already hands the work to C.** We measured ten programs that print exactly the same answers in both languages. Nine ran 2 to 103 times faster in Rust, one took the same time. Rust needed 2 to 9 times less memory. Python needed less than half the code.

## How much faster is Rust than Python?

| Program | Python | Rust | Faster |
| --- | ---: | ---: | ---: |
| Move the sun and 4 planets, 1 million steps | 2.54 s | 0.025 s | 103x |
| Find the closest of 5,000 words for 100 typos | 2.02 s | 0.060 s | 33x |
| Load 2 million sales as objects and sort them | 6.88 s | 0.53 s | 13x |
| Find the cheapest way through an 800 by 800 grid | 1.06 s | 0.084 s | 13x |
| Read 300,000 JSON orders, add totals, write the big ones | 1.29 s | 0.26 s | 5x |
| Add up 2 million CSV rows by country | 0.94 s | 0.26 s | 3.6x |
| Count 18 million words | 1.60 s | 0.46 s | 3.5x |
| Sort 3 million names | 1.13 s | 0.46 s | 2.5x |
| Read 3 million log lines with a regular expression | 1.72 s | 0.78 s | 2.2x |
| SHA-256 checksum of a 1 GB file | 0.50 s | 0.47 s | same |

Each time covers the whole program: start, read the file, do the work, print.

The first rows are loops written in Python. Python looks up every value and every `+` again on each round, Rust settles that once, when it compiles. Further down, Python hands the work to code written in C: `csv`, `json`, `sort`, `re`. In the last row both languages use the same special instructions of the processor, so nothing is left to win.

**So look where your program spends its time before you rewrite anything.** Time inside NumPy, pandas or PyTorch should behave like the last row, because it already runs outside Python.

## How much memory do they need?

| Program | Python | Rust |
| --- | ---: | ---: |
| 2 million sales as objects | 897 MB | 364 MB |
| 3 million names | 348 MB | 124 MB |
| 800 by 800 grid | 45 MB | 12 MB |
| JSON orders, one line at a time | 14 MB | 2 MB |
| Only print "hello" | 12 MB | 2 MB |

A program that reads line by line needs little in both. The gap costs money when everything has to stay in memory, or when you run hundreds of copies.

## What Python does better

- **Less code.** The ten programs take 139 lines in Python and 344 in Rust.
- **Nothing to build.** Change a line and run it.
- **Quicker to learn.** Rust makes you decide who owns each value. It can be learned though: at Google, more than two thirds of the developers who learned it [felt confident within two months](https://opensource.googleblog.com/2023/06/rust-fact-vs-fiction-5-insights-from-googles-rust-journey-2022.html).
- **More people and more packages.** In the [2026 Stack Overflow survey](https://survey.stackoverflow.co/2026/technology/data) 58% had worked with Python in the past year, 18% with Rust. Most tools for data and AI are made for Python first.

## What Rust does better

- **Speed and memory**, as measured above.
- **It starts at once and ships as one file.** Printing "hello" takes 3 ms instead of 15 ms, and nobody has to install Python to run your program.
- **It finds mistakes before the program runs.** Wrong types, a missing case or data shared unsafely between threads don't compile.
- **It uses every core.** The typo program again, on 10 cores:

| | One core | All cores |
| --- | ---: | ---: |
| Python, threads | 2.02 s | 2.08 s |
| Python, processes | 2.02 s | 0.54 s |
| Rust, threads | 0.060 s | 0.020 s |

Normal Python runs the code of one thread at a time, so threads didn't help here. Processes did.

People who use Rust also want to stay: 67% in the same survey, against 51% for Python.

## You don't have to choose

Python can call a Rust function like any other function. So we took the typo program and moved only the 7 lines that compare two words:

| What runs in Rust | Time | Faster |
| --- | ---: | ---: |
| Nothing | 2.02 s | |
| One function, 7 lines | 0.12 s | 17x |
| The whole program | 0.060 s | 33x |

Seven lines brought most of the speed, and the rest of the program stayed Python. With [Rust Anything](/docs/introduction/what-is-rust-anything), free and open source, it goes like this:

```sh
# 1. make a Rust crate that Python can import
rust-anything bridge . search.py
# 2. save what the Python answers
rust-anything record rust/search-rs
# 3. you or your coding agent write the Rust
# 4. compare: 486 of 486 cases match
rust-anything build rust/search-rs
rust-anything diff rust/search-rs
# 5. switch that one function over
rust-anything enable rust/search-rs --only distance
```

It doesn't always pay off. Of 32 functions that AI agents moved to Rust for us, [11 didn't](/blog/is-a-rust-rewrite-worth-it).

## Which one should you pick?

| You want to | Pick |
| --- | --- |
| Write a script or try an idea | Python |
| Work with data or AI models | Python |
| Build a website that mostly waits for a database | Python, or what your team knows |
| Speed up a slow Python program | Both: move the slow function |
| Ship a command line tool | Rust |
| Run a busy service with a big server bill | Rust, after you measured |
| Program small devices without an operating system | Rust |

Not sure if your program is slow in its own code? This runs it once and shows how much Rust could save at most:

```sh
cargo install rust-anything
rust-anything worth-it . -- python3 your_program.py
```

51 projects that moved from Python to Rust published what they got: [see the list](/docs/migrate/rewritten-in-rust#from-python).

## Where Rust gives a different answer

A faster program doesn't help if the numbers change. The obvious Rust for these lines answers something else:

| Python | Answer | In Rust |
| --- | --- | --- |
| `round(2.5)` | 2 | 3 |
| `-7 // 2` | -4 | -3 |
| `len("é")` | 1 | 2 |
| `str(1.0)` | 1.0 | 1 |
| `int(" 42 ")` | 42 | an error |

Paste your own function into the [port checker](/docs/migrate/port-checker) and it marks the lines like these.

## How we measured

- Both versions take the same steps, in plain code, without `unsafe` in our Rust. Python uses only what comes with it. Rust uses the packages csv, serde_json, regex, sha2 and rayon.
- A script compares the complete output first. It stops if one byte differs.
- Then each program runs 11 times, Python and Rust in turn. The tables show the median.
- MacBook with an Apple M4 and 16 GB, Python 3.15.0, Rust 1.100.0, on 1 January 2027.
- Not measured: NumPy, pandas, PyPy, web servers, and the special build of Python that runs threads at the same time.

All programs are in [evals/rust-vs-python](https://github.com/erkamyaman/rust-anything/tree/main/evals/rust-vs-python). Run them yourself. The script first writes 1.6 GB of test data:

```sh
git clone --depth 1 https://github.com/erkamyaman/rust-anything
python3 rust-anything/evals/rust-vs-python/run.py
```

## Questions

### Is Rust faster than Python?

Yes, for work that your own Python code does step by step. In our ten programs the gap went from 103 times down to nothing. It is small when Python already calls C code, and it doesn't matter while a program waits for a database or the network.

### Why is my Rust slower than my Python?

Most often it's a debug build. Start the program with `cargo run --release`. We sorted 249 public questions about slow Rust by cause, and this was one in four. [What the others were](/blog/why-is-my-rust-slow).

### Is Rust harder than Python?

Yes. You write more code, decide about types and ownership, and wait for the compiler. In return the compiler finds many mistakes before your users do.

### Will Rust replace Python?

No. More and more Python packages are Rust inside, for example Pydantic, Polars and orjson. You keep writing Python and get the speed.

### Should I learn Rust or Python first?

Python, if you are new to programming or want to work with data and AI. Rust, if you already program and want to build command line tools, servers or anything close to the hardware.

### Is Rust better than Python for AI?

Not for using or training models. The tools are made for Python, and the heavy work runs on the graphics card anyway. Rust helps around the model: cutting text into tokens, searching, answering many requests at once.

### Can I use Rust and Python together?

Yes. [PyO3](/docs/compare/pyo3) turns a Rust function into a Python module, so you can move one slow function and keep the rest. The [Python to Rust guide](/docs/migrate/python-to-rust) goes through it step by step.

## Where Pro helps

Everything on this page is free. [Rust Anything Pro](/pro#worth-it) tells you before you start how much faster functions like yours really got and what they cost. It also names the Rust crate for each of your Python packages and says what it does differently.

Next: [Python to Rust migration](/docs/migrate/python-to-rust) · [Rust vs C and C++](/docs/compare/rust-vs-c) · [Rust vs JavaScript](/docs/compare/rust-vs-javascript) · [Port checker](/docs/migrate/port-checker) · [Programs rewritten in Rust](/docs/migrate/rewritten-in-rust#from-python) · [Speedup calculator](/docs/migrate/speedup-calculator)
