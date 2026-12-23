---
title: "Rewrite in Rust: when it pays off and how to do it"
description: Should you rewrite your app in Rust? What real rewrites gained, when to leave the code alone, and how to move one piece at a time and check it.
---

# Rewrite in Rust: when it pays off and how to do it

**A rewrite in Rust pays off when one part of your program does heavy computing, or when memory and start-up time cost you money. It rarely helps a program that mostly waits for a database or a network.** Measure first, move one piece at a time, and check every piece against the old code.

## What real rewrites gained

| Project | What moved | What they reported |
| --- | --- | --- |
| [Cloudflare Pingora](https://blog.cloudflare.com/how-we-built-pingora-the-proxy-that-connects-cloudflare-to-the-internet/) | A proxy service, replacing one built on NGINX and Lua | About 70% less CPU and 67% less memory for the same traffic |
| [Figma](https://www.figma.com/blog/rust-in-production-at-figma/) | Only the slow part of a TypeScript server | Turning documents into bytes got over 10x faster. They dropped the plan to rewrite the whole server |
| [fish shell](https://fishshell.com/blog/rustport/) | 57,000 lines of C++ | Usually slightly faster. Planned as half a year, it took almost two |

None of these used Rust Anything. Read them together: the big gains came from moving the busy part, and a full rewrite took much longer than planned.

We measured our own ports too. The Rust port of [Prettier's command line](/docs/real-world/prettier) is about 18x faster on 59 real files. The port of the tiny [`ms` library](/docs/real-world/vercel-ms) is 1.8x **slower** per call, because crossing between Node and Rust costs more than the work itself.

## Should you do it?

| Your situation | Rewrite it? |
| --- | --- |
| One function or module takes most of the run | Yes, that part only |
| A command line tool starts slowly because of Node or Python | Often yes, as a whole program |
| A server uses too much memory | Perhaps. Measure the whole service |
| The time goes to database queries or other services | No. Fix the query or add a cache |
| Many tiny functions, each called millions of times | Only if the loop around them moves too |
| The code is messy and nobody understands it | Not yet. Record what it does first |
| Rust looks fun | Try it on something small |

Get an answer for your own project before you write any Rust:

```sh
npm install -g rust-anything
rust-anything worth-it . -- python3 bench.py
```

Replace `python3 bench.py` with a real, slow run of your program. The answer can be "keep the original". It is free, and nothing leaves your machine. [How to read it](/docs/concepts/worth-it)

## How to rewrite an app in Rust

### 1. Pick one piece

Choose something slow, with clear inputs and outputs. Let the profiler choose, not the oldest file.

### 2. Record what the old code does

```sh
rust-anything bridge . src/search.ts
rust-anything record rust/search-rs
```

`bridge` creates a Rust crate with the same functions as the original. `record` runs the original and saves its answers, including errors. These answers are your tests, so the odd cases nobody wrote down count too.

### 3. Write the Rust

Write it yourself or give it to a coding agent. Port the behavior, not the lines. Do not fix old bugs on the way: change the language first and the behavior later, so that you always know which change broke something.

### 4. Compare

```sh
rust-anything build rust/search-rs
rust-anything diff rust/search-rs
rust-anything gate rust/search-rs
rust-anything bench rust/search-rs
```

`diff` runs every recorded input through the Rust version and shows what differs. `gate` stops a port that does not match. `bench` tells you if it is really faster. If it is not, keep the original.

### 5. Switch over, then take the next piece

Keep the old code until the new one has run on real traffic. For a whole program, put a Rust entry point in front of the old one and move one command or route at a time. The [incremental rewrite guide](/docs/migrate/incremental-rewrite) shows how.

## What usually goes wrong

- **Everything at once.** There is nothing to show until the end, and the old program keeps changing.
- **No record of the old behavior.** The unit tests pass, and users find the rest.
- **Small differences.** Number formatting, sorting, dates, text length and error messages differ between languages.
- **Fast alone, slow together.** A Rust function called through a bridge pays for every call.
- **Trusting the agent's word.** Coding agents write good Rust and still say "done" too early. Compare with the original, not with the agent's own tests.

## Questions

### What does "rewrite it in Rust" mean?

It is a real plan and also a joke. Rust fans suggested it so often that it became a meme. The plan is sound for heavy computing, for tools that must start fast, and for C or C++ code with memory bugs.

### How long does a rewrite in Rust take?

It depends on the size and on how well you can check the result. fish needed almost two years for 57,000 lines, after planning for half a year. Port one piece and use its real cost to plan the next. [What our recorded ports cost](/docs/migrate/cost-and-speedup)

### Can AI rewrite my code in Rust?

Yes, but check the result. In our recorded runs, 21 of 32 agent ports matched the original and ran faster. Five matched but ran slower, and six never matched.

### Do I have to rewrite everything?

No. Figma kept its server in Node and moved only the slow part. You can stop after any step and keep what you have.

### Which apps have been rewritten in Rust?

Besides the ones above, we ported [Prettier](/docs/real-world/prettier), [json-server](/docs/real-world/json-server) and the search in [Fuse.js](/docs/real-world/fuse-js) to test our own tool. The [full list](/docs/real-world/overview) shows the slow results next to the fast ones.

Next: [From Python](/docs/migrate/python-to-rust) · [From TypeScript](/docs/migrate/typescript-to-rust) · [From Go](/docs/migrate/go-to-rust) · [Quick start](/docs/introduction/quick-start)
