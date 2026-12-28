---
title: Python's humanize in Rust
description: Python's humanize ported to Rust with its 36 languages. All 43,911 recorded calls give the same answer, error messages included.
---

# Python's humanize in Rust

[humanize](https://github.com/python-humanize/humanize) turns numbers into words in Python: "3.0 MB", "1.2 million", "5 minutes ago". [python-humanize-rs](https://github.com/erkamyaman/python-humanize-rs) does the same in Rust, in the same 36 languages. A Rust service then prints the same text as the Python one next to it.

## Use it

It isn't on crates.io, so take it from its repository:

```toml
[dependencies]
python-humanize-rs = { git = "https://github.com/erkamyaman/python-humanize-rs" }
```

```rust
use python_humanize_rs::{naturalsize, IntWordOptions, Locale, NaturalSizeOptions};

assert_eq!(naturalsize(3_000_000, &NaturalSizeOptions::default()).unwrap(), "3.0 MB");

let fr = Locale::new("fr_FR").unwrap();
assert_eq!(fr.intword(1_200_000_000, &IntWordOptions::default()).unwrap(), "1,2 milliards");
```

Every function keeps its name from humanize, and the crate has no dependencies.

## Same answers

Each call ran in humanize 4.17.0 on Python 3.13 first. The port has to return the same text or raise the same error.

| Calls | Same answer |
| --- | ---: |
| 1,219 from humanize's own 878 tests and 42,692 generated ones | 43,911 of 43,911 |
| 91,837 new random calls | all of them |

3,017 of the recorded answers are errors, and their messages match too.

## Speed

8 of 10 common functions are faster in Rust. `intcomma` is about even, and `intword` is a little slower.

| Function | humanize | python-humanize-rs | Speedup |
| --- | ---: | ---: | ---: |
| `precisedelta` | 6,270 ns | 1,311 ns | 4.8x |
| `naturaltime` | 2,072 ns | 469 ns | 4.4x |
| `naturaldelta` | 904 ns | 266 ns | 3.4x |
| `ordinal` | 458 ns | 185 ns | 2.5x |
| `metric` | 744 ns | 337 ns | 2.2x |
| `fractional` | 1,822 ns | 910 ns | 2.0x |
| `natural_list` | 216 ns | 137 ns | 1.6x |
| `naturalsize` | 686 ns | 591 ns | 1.2x |
| `intcomma` | 992 ns | 956 ns | 1.0x |
| `intword` | 535 ns | 601 ns | 0.89x |

Time per call, measured on 28 December 2026 on an Apple M4 with Python 3.13.3 and Rust 1.100.0. Python calls humanize, and Rust calls the port. The benchmark is in the [repository](https://github.com/erkamyaman/python-humanize-rs#speed).

## What a plain rewrite gets wrong

A recorded call caught each of these:

- 150 seconds are "2 minutes". That's 2.5 minutes, and Python's `round` goes to the even number. Rust's `round` makes it 3.
- 999,999 bytes are "1.0 MB", not "1000.0 kB".
- `ordinal(-3)` is `-3th`, because `-3 % 10` is 7 in Python and -3 in Rust.
- `repr(995546687308442.25)` ends in `.2` in Python. Rust's `{:e}` ends in `.3`.
- In German, `intcomma` turns the text `"1234567.125"` into `1.234.567.125,00`.

## Is it for you?

It's for programs written in Rust. There is no Python package, so a program that stays in Python keeps humanize.

Two things work differently. You choose the language with a `Locale` instead of `activate()`, which changes it for the whole process. And arguments have types, so a list where a number belongs doesn't compile.

## Check it yourself

```sh
git clone https://github.com/erkamyaman/python-humanize-rs
cd python-humanize-rs
cargo test -p python-humanize-verify --test recorded -- --nocapture
```

It prints `43911/43911 cases match, 0 known differences, 0 mismatches`. You don't need Python for this.

To port a library of your own, start with [Python to Rust](/docs/migrate/python-to-rust).
