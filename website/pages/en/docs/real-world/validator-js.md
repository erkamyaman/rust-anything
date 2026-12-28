---
title: validator.js in Rust
description: validator.js ported to Rust. 128,175 of 128,200 recorded calls give the same answer, and 17 of 21 common checks run faster.
---

# validator.js in Rust

[validator.js](https://github.com/validatorjs/validator.js) checks strings in JavaScript: emails, URLs, phone numbers, tax IDs and many more. [validatorjs-rs](https://github.com/erkamyaman/validatorjs-rs) has the same checks in Rust, so a Rust backend accepts the same input as the JavaScript form in front of it.

## Use it

It isn't on crates.io, so take it from its repository:

```toml
[dependencies]
validatorjs-rs = { git = "https://github.com/erkamyaman/validatorjs-rs" }
```

```rust
use validatorjs_rs::{is_email, is_mobile_phone, EmailOptions, MobilePhoneOptions};

assert!(is_email("foo@bar.com", &EmailOptions::default()));
assert_eq!(is_mobile_phone("+905551234567", "tr-TR", &MobilePhoneOptions::default()), Ok(true));
```

Every function has the name from validator.js in snake case: `isEmail` is `is_email`.

## Same answers

Each call ran in validator.js 13.15.35 first. The port has to return the same value or throw the same error.

| Calls | Same answer |
| --- | ---: |
| 9,792 from validator.js's own tests and 118,408 generated ones | 128,175 of 128,200 |
| 191,998 new random calls | all of them |

The other 25 calls contain half an emoji, a lone surrogate. A JavaScript string can hold that, a Rust `&str` can't.

## Speed

17 of 21 common checks are faster in Rust. The average is 1.93x (geometric mean), and 1.49x without `isJSON`. These are some of the fast ones and all four slow ones:

| Function | validator.js | validatorjs-rs | Speedup |
| --- | ---: | ---: | ---: |
| `isJSON` | 2,267 ns | 6.3 ns | 362x |
| `isEmail` | 851 ns | 156 ns | 5.5x |
| `isIP` | 132 ns | 44 ns | 3.0x |
| `isStrongPassword` | 1,670 ns | 982 ns | 1.7x |
| `isURL` | 747 ns | 466 ns | 1.6x |
| `isMobilePhone` | 79 ns | 73 ns | 1.1x |
| `isBase64` | 541 ns | 566 ns | 0.96x |
| `isCreditCard` | 169 ns | 237 ns | 0.71x |
| `isMACAddress` | 110 ns | 167 ns | 0.66x |
| `isISO8601` | 65 ns | 251 ns | 0.26x |

Time per call, measured on 6 December 2026 on an Apple M4 with Node 24.15.0 and Rust 1.100.0. JavaScript calls validator.js, and Rust calls the port. A Node app that calls the port would also pay for the way to Rust and back. The [whole table](https://github.com/erkamyaman/validatorjs-rs#speed) and the benchmark are in the repository.

## What a plain rewrite gets wrong

A recorded call caught each of these:

- `/s/i` doesn't match `ſ`, the long s, in JavaScript. In Rust's `regex` crate it does.
- `isLength` counts UTF-16 units and takes off surrogate pairs. `isByteLength` counts UTF-8 bytes.
- `isInt` compares `min` and `max` letter by letter when they are strings.
- `toDate("50")` is the year 1950.
- `isPassportNumber` accepts the country `us` in its first check and then throws a `TypeError`.

## Where it differs

- Dates without a time zone count as UTC. validator.js takes the time zone of the computer.
- Arguments have types. validator.js has an answer for a number where a string belongs, and here Rust doesn't let you write that.

## Check it yourself

```sh
git clone https://github.com/erkamyaman/validatorjs-rs
cd validatorjs-rs
cargo test -p validatorjs-verify --test recorded -- --nocapture
```

It prints `128175/128200 cases match, 25 known differences, 0 mismatches`. You don't need Node for this.

To port a library of your own, start with [TypeScript to Rust](/docs/migrate/typescript-to-rust).
