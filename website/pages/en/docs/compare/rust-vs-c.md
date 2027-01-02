---
title: "Rust vs C and C++: 8 programs and 12 mistakes, measured"
description: "Same programs, same answers: Rust is about as fast as C and C++. Then 12 classic mistakes: C ran on with a wrong result in seven, Rust in one."
---

# Rust vs C and C++

**Rust runs about as fast as C and C++. The difference is what happens when you make a mistake.** We measured eight programs that print exactly the same answers in all three languages: Rust took 0.4 to 1.3 times as long as C. Then we planted twelve classic mistakes. In seven of them C ran on with a wrong result and no warning. In Rust, one got through.

## Is Rust as fast as C and C++?

| Program | C | C++ | Rust |
| --- | ---: | ---: | ---: |
| Move the sun and 4 planets, 10 million steps | 0.30 s | 0.34 s | 0.20 s |
| Find the closest of 5,000 words for 100 typos | 0.034 s | 0.032 s | 0.032 s |
| Find the cheapest way through an 800 by 800 grid | 0.058 s | 0.092 s | 0.075 s |
| Load 2 million sales as objects and sort them | 0.40 s | 0.37 s | 0.43 s |
| Add up 2 million CSV rows by country | 0.13 s | 0.16 s | 0.14 s |
| Count 18 million words | 0.48 s | 0.48 s | 0.40 s |
| Sort 3 million names | 0.82 s | 0.75 s | 0.30 s |
| Read 3 million log lines | 0.32 s | 0.30 s | 0.22 s |

Each time covers the whole program: start, read the file, do the work, print.

Rust was the fastest in four programs, C in two, C++ in one, and one was a tie. In half of them Rust and C are close. The biggest gap comes from what a language brings along: Rust's sort is much faster than the one C has on a Mac.

The planets need a note. With its normal settings, clang joins a multiplication and an addition into one step on this chip. C then takes 0.18 s, the fastest of all, but it prints [other digits](#where-rust-gives-a-different-answer). For the table we switched that off, so that all three print the same.

**Someone else found the same.** Casper Hildebrand [moved Olaf](https://blog.cashil.dev/posts/olaf-in-rust/), a C program that recognizes music, to Rust with Rust Anything, and every byte had to stay the same. With the same compiler settings the first Rust version took 1.14 times as long as C. After more work it took half as long, but "you could make every one of these changes in C too".

## How much memory do they need?

| Program | C | C++ | Rust |
| --- | ---: | ---: | ---: |
| 2 million sales as objects | 179 MB | 362 MB | 276 MB |
| 3 million names | 76 MB | 186 MB | 100 MB |
| 800 by 800 grid | 5 MB | 8 MB | 12 MB |
| Log lines, one at a time | 1.5 MB | 1.5 MB | 1.7 MB |

C needs the least here. For a text it keeps only the address, while C++ and Rust also keep the length.

## What happens when you make a mistake?

We wrote twelve small programs, each with one mistake that C programmers know well. Then we wrote the same mistake in Rust.

| The mistake | C | Rust |
| --- | --- | --- |
| Write one place past the end of a list | **Runs on.** A guest is now "admin" | Stops with a message |
| Read past the end of a message | **Runs on.** Prints the password stored next to it | Stops with a message |
| Keep using a list after it moved in memory | **Runs on.** A price of 10 is now 4 | Doesn't compile |
| Count in two threads at once | **Runs on.** Half of 4 million votes are lost | Doesn't compile |
| Forget that a search may find nothing | **Runs on.** The missing phone number has "8 digits" | Doesn't compile |
| Multiply past the largest number | **Runs on.** A file has minus 694 million bytes | Stops in a debug build. **Runs on** in a release build |
| Take the average of an empty list | **Runs on.** Says 0 on a Mac, crashes on Intel | Stops with a message |
| Copy a long name into a short place | Crashes | Stops with a message |
| Free the same memory twice | Crashes | Doesn't compile |
| Use a number that was never set | Warns. A price of 100 is now 90 | Doesn't compile |
| Forget a case | Warns. The price is -1 | Doesn't compile |
| Return a text that is already gone | Warns | Doesn't compile |

C with all common warnings on: 3 warnings, 2 crashes, 7 wrong results without a word. Rust: 7 don't compile, 4 stop, 1 gets through. You can close that last one with `overflow-checks = true` in `Cargo.toml`.

**C has helpers, and you should use them.** With the warnings, clang's sanitizers and its analyzer together, 10 of the 12 were found. But sanitizers only see what your tests run, and with them four of our programs took 1.5 to 8 times as long. They are for testing, not for your users.

**Modern C++ avoided one.** We wrote the twelve again with `vector`, `string`, `unique_ptr` and `optional`. The long name was no problem, because a `string` grows. With the library's checks switched on (`_LIBCPP_HARDENING_MODE_FAST`), two more of them stopped.

Big projects see the same. In Android, [76% of the security holes in 2019](https://security.googleblog.com/2024/09/eliminating-memory-safety-vulnerabilities-Android.html) were memory mistakes like these. Since then Google writes new parts in Rust and other safe languages, and in 2025 the share [fell below 20%](https://security.googleblog.com/2025/11/rust-in-android-move-fast-fix-things.html).

## What C and C++ do better

- **C compiles fastest.** Our eight programs took 0.4 seconds in C, 1.4 in Rust and 3.2 in C++.
- **Smaller programs.** About 34 KB each in C, 37 to 59 KB in C++, 460 to 520 KB in Rust, because Rust packs its library into every program.
- **C runs on almost every chip**, and almost every other language can call it.
- **Decades of code.** Games, browsers, databases and operating systems are written in C and C++. In the [2026 Stack Overflow survey](https://survey.stackoverflow.co/2026/technology/data) 24% had worked with C++ in the past year, 22% with C and 18% with Rust.
- **C++ needed the least code**: 263 lines for the eight programs, 316 in Rust and 419 in C, which has no lists or maps of its own.

## What Rust does better

- **It finds most of these mistakes before the program runs**, as shown above.
- **The same answer on every chip.** What C leaves open, Rust decides.
- **One tool for everything.** `cargo` gets the packages, builds, tests and formats, the same way in every project.
- **Safe threads.** Data that two threads could change at the same time doesn't compile.

## You don't have to rewrite everything

C can call a Rust function like any other C function. So we took the typo program and moved only the function that compares two words:

| What runs in Rust | Time |
| --- | ---: |
| Nothing | 0.034 s |
| One function | 0.035 s |
| The whole program | 0.032 s |

It didn't get faster, and that's normal. **Move C code to Rust for safety, not for speed**, and start with the part that reads files or messages from strangers. With [Rust Anything](/docs/introduction/what-is-rust-anything), free and open source, it goes like this:

```sh
# 1. make a Rust crate with the same C function names
rust-anything bridge . distance.c
# 2. save what the C function answers
rust-anything record rust/distance-rs
# 3. you or your coding agent write the Rust
# 4. compare: 234 of 234 cases match
rust-anything build rust/distance-rs
rust-anything diff rust/distance-rs
# 5. link the Rust library instead of distance.c
cc -o typos typos.c rust/distance-rs/target/release/libdistance_rs.a
```

This works for C. For C++ it can't move single functions yet, but it can [record a whole program](/docs/whole-apps/overview) and check a Rust version against it.

## Which one should you pick?

| You want to | Pick |
| --- | --- |
| Write a new command line tool, server or library | Rust |
| Read files or messages from strangers | Rust |
| Work on a big C or C++ program | Keep it, write new parts in Rust |
| Make a game with Unreal or use a big C++ library | C++ |
| Program a small chip that Rust doesn't support | C |
| Learn how memory works | C |

55 projects that moved from C or C++ to Rust published what they got. 18 of them ended up about as fast as before, or slower: [see the list](/docs/migrate/rewritten-in-rust#from-c-and-c%2B%2B).

## Where Rust gives a different answer

C leaves some answers to the chip and the compiler. Rust doesn't. So a port can print something else although nobody made a mistake:

| C | What it gives | Rust |
| --- | --- | --- |
| `7 / zero` | 0 on a Mac, a crash on Intel | stops |
| `(int)3e9` | 2147483647 on a Mac, -2147483648 on Intel | 2147483647 |
| `a*b-c` with 0.1, 3 and 0.3 | 2.8e-17 on a Mac, 5.6e-17 on Intel | 5.6e-17 |
| `atoi` of "abc" | 0 | an error |
| `atoi` of 3 billion | -1294967296 | an error |

Rust gives the same answer on both chips. The third row is the planet program again: one joined step on the Mac, two steps on Intel. Record the old answers on the machine where your program really runs, before you change anything.

## How we measured

- All three versions take the same steps, in plain code, with only what each language brings along. In three programs our Rust works with raw bytes instead of text, as C does. No packages, and no `unsafe` in our Rust.
- A script compares the complete output first. It stops if one byte differs.
- Then each program runs 15 times, the three languages in turn. The tables show the median.
- Apple clang 21 with `-O3 -Wall -Wextra`, and `-ffp-contract=off` for the same digits. Rust 1.100.0 with its normal release build.
- MacBook with an Apple M4 and 16 GB, on 1 January 2027. The Intel answers come from the same Mac, built for Intel.
- Not measured: GCC, Linux, Windows, and code tuned by hand.

The programs and the mistakes are in [evals/rust-vs-c](https://github.com/erkamyaman/rust-anything/tree/main/evals/rust-vs-c). Run them yourself. The first script writes 1.6 GB of test data:

```sh
git clone --depth 1 https://github.com/erkamyaman/rust-anything
cd rust-anything/evals/rust-vs-c
python3 run.py
python3 mistakes.py
```

## Questions

### Is Rust faster than C?

No, about the same. In our eight programs Rust took between 0.4 and 1.3 times as long as C. When one of them is much faster, it is often because of a better library or a better idea, not because of the language.

### Is Rust faster than C++?

Often a little. Rust was faster in six of our eight programs, C++ in one, and one was a tie.

### Is Rust safer than C++?

Yes. In normal Rust you can't read or write memory that isn't yours, and two threads can't change the same data unprotected. C++ has safe ways too, but you have to choose them every time. Rust has an `unsafe` mode for the few places that need it.

### Will Rust replace C and C++?

Not soon. There is too much good C and C++ code. New parts are often written in Rust now: the Linux kernel is still C, but since December 2025 Rust is [officially part of it](https://lwn.net/Articles/1049831/).

### Should I learn C or Rust first?

C, if you want to see how a computer really handles memory. It is a small language. Rust, if you want to build something that others will use, because the compiler teaches you what C lets you get wrong.

### Can Rust and C work together?

Yes. Rust can call C and C can call Rust, at almost no cost. That's why you can move a C program function by function. [How we do it for C](/docs/languages/c).

## Where Pro helps

Everything on this page is free. [Rust Anything Pro](/pro) helps when a whole program moves. Its 52 skills check what tests often miss, for example the exact output of a command line tool, files, streams and retries.

Next: [Port C to Rust](/docs/languages/c) · [Rust vs Python](/docs/compare/rust-vs-python) · [Programs rewritten in Rust](/docs/migrate/rewritten-in-rust#from-c-and-c%2B%2B) · [Cost and speedup](/docs/migrate/cost-and-speedup)
