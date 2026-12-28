---
title: Real apps and libraries ported to Rust
description: What happened when rust-anything met real code, with the slow results next to the fast ones, and what changed in the tool because of it.
source: docs/real-world.md
---

# Real-world ports

What happened when rust-anything met real code, and what changed in the tool because of it. Every number below comes from a benchmark that first checks the results are identical, and the slow cases are listed next to the fast ones.

## Results by project

| Port | What it is | Result |
| --- | --- | --- |
| [Prettier](/docs/real-world/prettier) | the code formatter, run from the command line | 17,224/17,224 recorded runs match, 92.1% of them in Rust alone; about 18x faster on 59 real files |
| [json-server](/docs/real-world/json-server) | a whole Node server, ported end to end with `app record`, `front-door`, `wire` and `lift` | a pure Rust binary that passes 514/514 recorded HTTP cases; six units pass `gate` |
| [Fuse.js](/docs/real-world/fuse-js) | fuzzy search, the path a search spends its time on | 3,414/3,414 cases match; 32x faster on 50,000 strings (5.3x on one core) |
| [validator.js](/docs/real-world/validator-js) | about a hundred string checks, as a Rust crate | 128,175/128,200 recorded calls match; 17 of 21 common checks run faster, 4 slower |
| [humanize](/docs/real-world/humanize) | Python's numbers, sizes and times in words, in 36 languages, as a Rust crate | 43,911/43,911 recorded calls match, error messages included; 8 of 10 common functions run faster |
| [vercel/ms](/docs/real-world/vercel-ms) | a tiny duration parser, end to end | 975/975 cases match; 1.8x slower per call, 18x as a `parse` batch, about 1.2x slower as a `format` batch |
| [x18n](/docs/real-world/x18n) | the case-study repository | every gate passes on `packages/core`, slower than TS through a bridge; its search 18-22x as a batch |
| [Six languages](/docs/real-world/six-languages) | Go's `path`, Ruby's `shellwords`, Python's `colorsys`, JDK and glibc behavior behind small facades | every port passes its gate, 13,010 recorded cases in all |
| [Fixtures and static runs](/docs/real-world/fixtures) | fixtures written to stress the tool, and libraries analyzed but not run | |

## Share your own port

Ported something real? A write-up is welcome: see [Contributing](/docs/project/contributing#share-a-real-port).
