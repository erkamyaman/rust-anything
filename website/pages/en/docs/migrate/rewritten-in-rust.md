<script>
import RewriteSearch from "../../../../components/docs/RewriteSearch" with { island: "load" }
</script>

---
title: "Programs rewritten in Rust: 244 cases with sources"
description: 207 programs rewritten in Rust and 37 that left it or said no, sorted by the language before, with what the makers published and a link to every source.
---

# Programs rewritten in Rust

**207 programs that moved to Rust, and 37 that left it, dropped it or chose another language.** Each row says what the makers published and links to it. None of them used Rust Anything ([these twelve did](/docs/real-world/by-others)). Checked on 31 December 2026.

Go to the language you have now: [Python](#from-python) (51) · [JavaScript and TypeScript](#from-javascript-and-typescript) (48) · [C and C++](#from-c-and-c%2B%2B) (55) · [Go](#from-go) (16) · [Java, Kotlin and Scala](#from-java%2C-kotlin-and-scala) (20) · [Ruby and PHP](#from-ruby-and-php) (10) · [other languages](#from-other-languages) (7). Or read [why 37 went another way](#the-ones-that-went-another-way).

<RewriteSearch />


## From Python

| Program | Before | What came out of it |
| --- | --- | --- |
| [Messages API](https://www.anthropic.com/research/migrating-api-to-rust), Anthropic, 2026 | Python | About 70% less CPU per request, and answers start about 20% sooner. The first version of the core took about a week, matching live traffic took months |
| [Habitat, the storage behind ChatGPT](https://openai.com/index/scaling-storage-one-billion-users-part-one/), OpenAI, 2026 | Python | 6x more CPU efficient and 15x more memory efficient. Two engineers rewrote it with Codex within a quarter |
| [Feature flag definitions](https://posthog.com/blog/local-flag-evals-rust), PostHog, 2026 | Python (Django) | 2.5 CPU cores instead of 60 and 4.8 GB of memory instead of 270. Copying Django's behavior at the edges took most of the time |
| [Backend](https://wasmer.io/posts/ported-wasmer-backend-django-to-rust), Wasmer, 2026 | Python (Django) | 24 CPUs instead of 220 and 64 GB of memory instead of 800, but builds take much longer |
| [Copilot Cowork runtime](https://commandline.microsoft.com/how-we-built-copilot-cowork-python-to-rust-migration/), Microsoft, 2026 | Python | In a new session the first words come after 2.7 s instead of 7.9 s at the median. Much of that comes from a new design, not from Rust |
| [MCP gateway](https://github.com/IBM/mcp-context-forge/pull/3617), IBM, 2026 | Python | 1,930 tool calls per second instead of 512 in a test on a laptop. The Rust path is experimental and optional |
| [Reading from MongoDB](https://www.rippling.com/blog/corroding-the-monolith-building-a-rust-native-mongodb-client-for-python-with-ai), Rippling, 2026 | Python (PyMongo) | Read-heavy work waits up to 45% less. Only reading moved, writing did not |
| [Secret scanner](https://blog.gitguardian.com/how-we-migrated-the-heart-of-our-platform-to-rust/), GitGuardian, 2026 | Python | About 3x faster overall. The first version blocked other Python threads while it scanned |
| [GPU operators](https://developer.nvidia.com/blog/translating-cuda-tile-operations-from-python-to-rust-using-agentic-ai/), NVIDIA, 2026 | Python | No gain: the 24 ports reach 99.5% of the speed of the Python versions on average |
| [Matching business records](https://buildersbox.corp-sansan.com/entry/2026/08/19/130000), Sansan, 2026 | Python | About 8x faster on a simplified sample, about 30 to 44x in production together with a better algorithm |
| [Chinese word splitting (Jieba)](https://www.speak.com/blog/an-afternoon-port-taking-jieba-to-rust-with-codex), Speak, 2026 | Python | Ported in one afternoon with an AI agent. Bulk work runs 3.6 to 5.7x faster |
| [Race car telemetry](https://verygood.ventures/blog/zero-to-rust-in-three-weeks/), Very Good Ventures for Trackhouse Racing, 2026 | Python (a prototype) | 0.04 to 0.08 ms per step instead of 200 to 400. The first port stalled and crashed when uploads fell behind |
| [sentencex, splits text into sentences](https://thottingal.in/blog/2026/03/07/sentencex-rust/), Wikimedia, 2026 | Python | All of Shakespeare takes about 178 ms instead of about 11 seconds |
| [LiteLLM gateway](https://docs.litellm.ai/blog/litellm-rust-launch), LiteLLM, 2026 | Python | 6,782 requests per second instead of 453 with a fake model. The Rust side was a small test gateway, not the full product |
| [docling.rs, converts documents](https://github.com/docling-project/docling.rs/blob/master/docs/PERFORMANCE.md), docling-project, 2026 | Python | PDFs convert 4.3x faster, partly because of smaller models. Before the tuning it was only about 1.2x |
| [Courier status endpoint](https://www.nash.ai/blog/why-we-rebuilt-our-busiest-webhook-endpoint-in-rust), Nash, 2026 | Python (Flask) | 439 requests per second instead of 28.4 in a load test. The makers say that giving it a service of its own mattered more than the language |
| [File transfers in Flyte 2](https://www.union.ai/blog-post/how-we-kept-python-and-got-our-speed-from-rust), Union, 2026 | Python | A 5 GB file downloads in 5.3 s instead of 54. Parallel connections do most of the work |
| [ttfx, text effects for the terminal](https://github.com/omacom/ttfx), Omacom, 2026 | Python | Draws 423x faster on average over 35 effects. Effects written as Python plugins don't work |
| [ActivityWatch server](https://github.com/ActivityWatch/activitywatch/releases/tag/v0.14.0), ActivityWatch, 2026 | Python | A year view over nine years of data takes 32 s instead of 41 the first time. The new app is not the default yet |
| [etesync-dav, syncs calendars](https://github.com/etesync/etesync-dav/releases), EteSync, 2026 | Python | A calendar with 500 events lists in 6.9 ms instead of 373. Still marked experimental |
| [A step in an animation pipeline](https://www.animaj.com/post/animaj-supercharging-ml-workflows-with-rust-integration), Animaj, 2026 | Python | 35x faster in plain Rust, 600x after the output format changed too |
| [Feature flags](https://posthog.com/blog/even-faster-more-reliable-flags), PostHog, 2025 | Python (Django) | The same traffic costs about $2,800 a month instead of $8,800. 99 of 100 answers now arrive within 85 ms, before it was 904 ms |
| [dbt engine](https://docs.getdbt.com/blog/dbt-fusion-engine), dbt Labs, 2025 | Python | Reads projects up to 30x faster and compiles them 2x faster. No test setup given |
| [Presence reads](https://www.pubnub.com/blog/how-we-halved-our-latency-by-rewriting-presence-service-api-in-rust/), PubNub, 2025 | Python | Answers in 200 ms instead of 1 second on average |
| [Qiskit 2.0, for quantum computers](https://www.ibm.com/quantum/blog/qiskit-2-0-release-summary), IBM, 2025 | Python | Building circuits got 2x faster and transpiling them roughly 20%. 11% of the benchmarks got slower |
| [Python SDK](https://www.statsig.com/updates/update/py-core), Statsig, 2025 | Python | Evaluates settings 5 to 10x faster in first tests |
| [html-to-markdown](https://github.com/xberg-io/html-to-markdown/pull/80), Goldziher, 2025 | Python | 16 to 30x faster, the maintainer says. Streaming and custom converters were removed |
| [One data structure in Pants](https://github.com/pantsbuild/pants/pull/22501), Pants, 2025 | Python | Building it got 1.3 to 2.6x faster, depending on the size. The whole command gained about 2.5% |
| [Qiskit 1.3](https://www.ibm.com/quantum/blog/qiskit-1-3-release-summary), IBM, 2024 | Python | The full benchmark takes less than an hour instead of more than six. Five of over 1,000 tests got slower |
| [Data encoding in the Python driver](https://neo4j.com/blog/developer/python-driver-10x-faster-with-rust/), Neo4j, 2024 | Python | Sending data got 1.16 to 4.26x faster and reading it 1.09 to 9.27x. It is an optional add-on |
| [rattler-build, builds conda packages](https://prefix.dev/blog/rattler_build_on_conda_forge), prefix.dev, 2024 | Python | In several cases 5 to 6 minutes less for builds of 8 to 10 minutes. Compiling the packaged code itself is no faster |
| [sqruff, a take on SQLFluff](https://community.motherduck.com/x/show-and-tell/msg_0YTJ3eK7IMh0/introducing-sqruff-a-faster-portable-sqlfluff-alte), Quary, 2024 | Python | Checks 100 files in 0.086 s instead of 4.961, on several cores. A single file is about 6x faster |
| [First step of SQLGlot](https://www.tobikodata.com/blog/sqlglot-jumps-on-the-rust-bandwagon), Tobiko Data, 2024 | Python | SQL is parsed 30 to 40% faster |
| [Data platform workers](https://blog.duyet.net/2023/06/fossil-data-platform-written-rust/), Fossil, 2023 | Python | 490% faster with the same memory, and 10 to 50 pods instead of 30 to 1,000. Development got slower |
| [Metrics collector](https://tech.kakao.com/posts/571), Kakao, 2023 | Python (a prototype) | About 1.9x faster, and Python used 4.5x more memory. A release build takes about 280 s |
| [Market data reader](https://github.com/nautechsystems/nautilus_trader/issues/705), NautilusTrader, 2023 | Python | Almost 25x faster, measured on an early version that could read only one file |
| [Push rules in Synapse](https://github.com/matrix-org/synapse/pull/13838), Matrix.org, 2022 | Python | Sending a message to a room with 5,000 local users took about 500 ms instead of about 3 s in one local test |
| [Pydantic core](https://pydantic.dev/articles/pydantic-v2), Pydantic, 2022 | Python | Between 4x and 50x faster than version 1, about 17x for a common model |
| [KCL compiler](https://www.kcl-lang.io/blog/2022-kcl-rewrite-with-rust), KCL, 2022 | Python | 66% better from start to end with roughly half the memory. Rust was slower to write at first |
| [Kafka processors](https://ultrabug.fr/en/Tech%20Blog/2022/2022-02-21-learning-rust-the-hard-way/), Numberly, 2022 | Python | 20 pods instead of 54. Three apps became one |
| [Filter for ship positions](https://www.vortexa.com/blog/using-rust-to-corrode-insane-python), Vortexa, 2021 | Python | A production job takes 6 hours instead of 30. The new part uses 8 threads, the old one used one |
| [SudachiPy, splits Japanese text](https://github.com/WorksApplications/sudachi.rs/blob/develop/CHANGELOG.md), Works Applications, 2021 | Python | About 30x faster |
| [Sync engine](https://dropbox.tech/infrastructure/rewriting-the-heart-of-our-sync-engine), Dropbox, 2020 | Python | It took four years. Dropbox calls it an excellent idea for itself and a terrible one in many other places |
| [Stack trace tool for Firefox](https://blog.mozilla.org/nnethercote/2020/04/15/better-stack-fixing-for-firefox/), Mozilla, 2020 | Python | A large memory report takes 21 s instead of 4 min 44 s. One kind of trace got slower, 13 s instead of 9 |
| [RubyGems log parser](https://andre.arko.net/2018/10/25/parsing-logs-230x-faster-with-rust/), André Arko, 2018 | Python (Spark) | 121,153 log lines per second on one core instead of about 525. The author calls the comparison not very fair |
| [sccache, a compiler cache](https://blog.mozilla.org/ted/2016/11/21/sccache-mozillas-distributed-compiler-cache-now-written-in-rust/), Mozilla, 2016 | Python | The first step of a Firefox build got about 40% faster on Linux and 20% on macOS |
| [Source maps](https://blog.sentry.io/fixing-python-performance-with-rust/), Sentry, 2016 | Python | One very bad file takes less than 0.5 s instead of more than 20. The build setup got fragile |
| [litData, loads training data](https://github.com/Lightning-AI/litData/blob/main/rust/litdata-rs/README.md), Lightning AI | Python | Loading text got 7.0x faster, the best case 348x, and one case slightly slower |
| [rust_xlsxwriter, writes Excel files](https://rustxlsxwriter.github.io/performance.html), John McNamara | Python | A sheet of 4,000 rows takes 240.8 ms instead of 919.1. The author's C version is still a little faster |
| [prek, a take on pre-commit](https://prek.j178.dev/benchmark/index.md), prek | Python | 13 checks take 105 ms instead of 1,942 with its built-in Rust checks, and 1,534 ms without them |
| [Code-Graph-RAG, indexes code](https://docs.code-graph-rag.com/reports/INDEXER_RUST_PLAN/), Vitali Avagyan | Python | Single functions got up to 9.5x faster. Indexing a whole project got about 1.9x faster, partly through a fix in Python |

## From JavaScript and TypeScript

| Program | Before | What came out of it |
| --- | --- | --- |
| [Vite 8](https://vite.dev/blog/announcing-vite8), 2026 | Rollup (TypeScript) and esbuild (Go) | The new bundler is 10 to 30 times faster than Rollup and about as fast as esbuild. One company's build went from 46 to 6 seconds |
| [Xbox app for PC](https://labs.xbox.com/xbox-pc-app/), Microsoft, 2026 | JavaScript ([React Native](https://www.tomshardware.com/software/windows/microsoft-rewrites-xbox-pc-app-in-rust-cutting-start-up-time-to-1-7-seconds-and-ram-usage-by-up-to-70-percent-experimental-preview-build-now-live-for-xbox-insiders-to-begin-testing)) | The home screen is ready after 1.7 s instead of 10.7. A redesign before Rust had already cut that to 4.6. Still a preview |
| [Copilot agent runtime](https://blog.github.com/ai-and-ml/generative-ai/migrating-the-github-copilot-runtime-to-rust-using-copilot/), GitHub, 2026 | TypeScript | One turn takes 1.33 s instead of 5.25 without the model's time, or 292 ms inside one process. AI agents did most of the port, and other changes came with it |
| [pnpm 12](https://pnpm.io/blog/releases/12.0), pnpm, 2026 | TypeScript | A fresh install of a test project takes [4.45 s instead of 7.26](https://pnpm.io/benchmarks) with pnpm 11. With nothing to do it takes 16 ms instead of 474 |
| [Markdown in Astro 7](https://astro.build/blog/astro-7/), Astro, 2026 | JavaScript | Building the docs of Astro and Cloudflare takes over a minute less. Old plugins need the old way |
| [React Compiler](https://github.com/react/react/pull/36173), Meta, 2026 | TypeScript | About 3x faster inside Babel, although passing the data over costs a lot. Early numbers, hardly checked |
| [Syntax colors for VS Code](https://github.com/microsoft/vscode-textmate/blob/main/rust/README.md), Microsoft, 2026 | TypeScript | A port that VS Code can load, with the same output. 3.06x faster once warmed up, 2.11x as WebAssembly |
| [Editor core of VS Code](https://github.com/microsoft/vscode/pull/352758), Microsoft, 2026 | TypeScript | An experiment that brought no real speed. In a huge file, drawing while typing took 157 ms in a profile instead of 141 |
| [Parcel 3](https://v3.parceljs.org/blog/v3-alpha/), Parcel, 2026 | JavaScript | A large docs site builds in 810 ms instead of 87.59 s. It is an alpha, some features are missing |
| [Yarn 6](https://v6.yarnpkg.com/blog/2026-01-28-yarn-6-preview.html), Yarn, 2026 | TypeScript | Installs a Next.js project in 2.5 s instead of 4.1. Still a preview without Windows |
| [Ray, a debugging app](https://spatie.be/blog/ray-is-getting-rusty), Spatie, 2026 | JavaScript (Electron) | About 194x faster with 10,000 log entries and a download about 5x smaller. The first version made by AI looked rough |
| [Compiler for data models](https://www.holistics.io/blog/rewriting-aml-in-rust/), Holistics, 2026 | TypeScript | The largest project takes 1.8 s instead of 67 and 2.0 GB of memory instead of 8.5 |
| [Prime Agent](https://www.primeintellect.ai/blog/prime-agent-rust), Prime Intellect, 2026 | TypeScript | Ready after 51.9 ms instead of 736.1. The first Rust version still took 293.3 ms |
| [Node.js driver for its database](https://www.scylladb.com/2026/02/11/cassandra-scylladb-driver-for-node-js-with-rust/), ScyllaDB, 2026 | JavaScript | Often faster than the DataStax driver it replaces, but not always: one test took 16.05 s instead of 14.27 |
| [Angular compiler, an experiment](https://voidzero.dev/posts/oxc-angular-compiler), VoidZero, 2026 | TypeScript | One app builds 6.4x faster, but without type checks. The makers say the design matters more than Rust |
| [Desktop app](https://github.com/CapSoftware/Cap/blob/main/apps/web/content/blog/rebuilding-cap-in-gpui.mdx), Cap, 2026 | TypeScript (the interface) | First test build: 77% less CPU and 88% less memory during playback, 46% and 87% while recording. The engine was already Rust |
| [Backend](https://blue.app/blog/rewriting-blues-backend-in-rust), Blue, 2026 | JavaScript (Node.js) | Building 50,000 records takes 5.7 s instead of 131 in a test. Part of it still runs on Node.js |
| [ccusage, counts AI tokens](https://github.com/ccusage/ccusage/blob/main/docs/blog/ccusage-20.md), ccusage, 2026 | TypeScript | 1 GiB of logs took 284.1 ms instead of 15.099 s in an early test. Against tuned JavaScript the gain was 4.83x |
| [FormatJS command](https://github.com/formatjs/formatjs/blob/main/crates/formatjs_cli/README.md), FormatJS, 2026 | TypeScript | Collects the messages from 1,000 files in 35.65 ms. Pure TypeScript took about 8.5 s, a mix with native code 745 ms |
| [Merman, draws Mermaid diagrams](https://github.com/Latias94/merman/pull/558), Latias94, 2026 | TypeScript | The first diagram takes 10.18 ms instead of 32.15. Some text comes out differently |
| [Desktop app](https://github.com/lemonade-sdk/lemonade/pull/1611), Lemonade, 2026 | JavaScript (Electron) | The Windows installer shrank from 112.6 to 8.1 MB, the Linux package only by 27% |
| [zg, searches your files](https://users.rust-lang.org/t/zg-0-3-0-moving-our-local-search-tool-from-node-js-to-rust/143510), zvec-ai, 2026 | TypeScript (Node.js) | Starts in 26.8 ms instead of 153.1 and builds its index in 77.84 s instead of 219.13. The way it works changed too |
| [fs-extra, a test with AI agents](https://jscpd.dev/blog/when-code-clones-matter), jscpd, 2026 | JavaScript | Faster in 17 of 30 cases, the same in 6 and slower in 7 |
| [TV app](https://www.infoq.com/presentations/prime-video-rust/), Prime Video, 2025 | TypeScript (React) | On a very slow TV the longest wait after a key press fell from 247 to 33 ms. One panic stops the whole app |
| [Reads in the Node.js client](https://kurrentdb.kurrent.io/blog/how-we-increased-the-read-performance-of-our-nodejs-client-by-2x-using-rust/), Kurrent, 2025 | JavaScript | About 60 events per millisecond instead of about 31 |
| [Backend](https://tech.switch2.co.uk/blog/our-tech-rust), Switch2, 2025 | TypeScript (Node.js) | In a database test the Node.js version was around 30% slower and used 5x the memory |
| [Chat for shops on Douyin](https://developer.cloud.tencent.com/article/2391941), ByteDance, 2024 | JavaScript | Sending a message takes 40% less time, and stutter in busy sessions fell by 50% |
| [Server for 3D models](https://inside.pixiv.blog/2024/02/05/120100), pixiv, 2024 | JavaScript (Node.js) | Answers in 150 to 200 ms instead of 700 to 800, together with a new compression format. Memory use stayed about the same |
| [Tailwind CSS 4](https://tailwindcss.com/blog/tailwindcss-v4-alpha), Tailwind Labs, 2024 | TypeScript | Its own website builds in 105 ms instead of 960. The engine was redesigned, and only the heaviest parts are in Rust |
| [Functions](https://vercel.com/blog/vercel-functions-are-now-faster-and-powered-by-rust), Vercel, 2024 | JavaScript (Node.js) | Only the layer around Node.js moved. Cold starts of larger apps got up to 80 ms faster on average |
| [Batch job](https://zenn.dev/monicle/articles/46c7093afd3d52), Monicle, 2024 | TypeScript (Node.js) | Done within 10 seconds instead of about 90, with about 40 MB of memory instead of over 400 |
| [Log parser](https://gal.hagever.com/posts/my-node-js-is-a-bit-rusty), Wix, 2023 | JavaScript (Node.js) | A large file takes 1145 ms instead of 5878 and 1.75 MB of memory instead of 381 |
| [Automerge 2](https://automerge.org/blog/automerge-2/), Ink & Switch, 2023 | JavaScript | 260,000 edits take 1,816 ms instead of 13,052. Yjs, which is plain JavaScript, was still faster with 1,074 |
| [File hashing](https://nx.dev/blog/nx-15-8-rust-hasher-nx-console-for-intellij-deno-node-and-storybook), Nx, 2023 | TypeScript (calling Git) | 72 ms instead of 330 on Windows. Slightly slower on large projects without changes |
| [Low-level parts of the TV app](https://www.amazon.science/blog/how-prime-video-updates-its-app-for-more-than-8-000-device-types), Prime Video, 2022 | JavaScript | A frame takes 18 ms instead of 28 on average on a mid-range TV |
| [VegaFusion, prepares chart data](https://arxiv.org/html/2208.06631), VegaFusion, 2022 | JavaScript | Charts of a million rows appear after 600 ms instead of 9470. It covers only part of Vega |
| [GraphQL gateway](https://www.apollographql.com/blog/apollo-router-our-graphql-federation-runtime-in-rust), Apollo, 2021 | JavaScript (Node.js) | Up to 19,000 requests per second, the old one stopped at 3,000 |
| [Relay compiler](https://relay.dev/blog/2021/12/08/introducing-the-new-relay-compiler/), Meta, 2021 | JavaScript | Nearly 5x faster on average on Meta's own code |
| [Code transforms in Next.js](https://nextjs.org/blog/next-11-1), Vercel, 2021 | JavaScript | Whole builds got about twice as fast in early tests |
| [JavaScript compiler in Parcel](https://parceljs.org/blog/beta3/), Parcel, 2021 | JavaScript | One benchmark takes 3.2 s instead of 34, or 18 instead of 56 with minifying |
| [Log intake](https://cycode.com/blog/how-rust-lets-us-monitor-30k-api-calls-min/), Bearer, 2020 | JavaScript (Node.js) | About 100 MB of memory instead of about 1.5 GB. The setup around it changed too |
| [Reader for 3D models](https://medium.com/cognite/speeding-up-3d-model-loading-with-rust-and-webassembly-75949fa42c31), Cognite, 2020 | TypeScript | The basic shapes of a big oil rig load in 6.7 s instead of 11.4 in Chrome. Its meshes got no faster |
| [Page templates](https://nodebb.org/blog/optimizing-benchpress), NodeBB, 2020 | JavaScript | About 30x faster. The JavaScript version stayed as a fallback until 2020 |
| [Service that checks who may publish](https://www.rust-lang.org/static/pdfs/Rust-npm-Whitepaper.pdf), npm, 2019 | JavaScript (Node.js) | No alert in a year and a half. The price is a second set of tools for monitoring and logs |
| [Figma's document server](https://www.figma.com/blog/rust-in-production-at-figma/), 2018 | TypeScript | Turning documents into bytes got over 10x faster. Only that part moved, the plan to rewrite the whole server was dropped |
| [Source maps in Firefox](https://hacks.mozilla.org/2018/01/oxidizing-source-maps-with-rust-and-webassembly/), Mozilla, 2018 | JavaScript | Setting the first breakpoint takes 0.30x the time. The code to download grew from 8,365 to 20,996 bytes |
| [Query planner](https://www.apollographql.com/docs/graphos/routing/query-planning/native-query-planner), Apollo | JavaScript | 10x faster at the median with 2.9x less CPU. Its plans differ slightly |
| [wt-tracker, for WebTorrent](https://novage.com.ua/case-studies/wt-tracker), Novage | TypeScript (Node.js) | Up to a third less CPU per message and about 3 to 5x less memory per connection |

## From C and C++

| Program | Before | What came out of it |
| --- | --- | --- |
| [Binder](https://github.com/torvalds/linux/commit/fd2bc059ed466bdd95347a4f7891d150d94e7de2), Linux and Android, 2026 | C | About the same size and speed in the [first tests](https://lkml.iu.edu/hypermail/linux/kernel/2311.0/00612.html). Linux 7.4 removed the C version |
| [`ls`, `cp` and the other basic commands](https://discourse.ubuntu.com/t/an-update-on-rust-coreutils/80773), Ubuntu, 2025 and 2026 | C | The Rust versions became the default in 25.10. A security check found 113 issues, so `cp`, `mv` and `rm` only [moved in 26.10](https://documentation.ubuntu.com/release-notes/26.10/) |
| [wamedia](https://engineering.fb.com/2026/01/27/security/rust-at-scale-security-whatsapp/), WhatsApp, 2026 | C++, 160,000 lines | 90,000 lines with tests. Meta reports better speed and less memory, without numbers |
| [giflib](https://bughunters.google.com/blog/scaling-memory-safety), Google, 2026 | C | The same results on over 30 million GIFs, without getting slower. Written with Gemini, and safe from a hole that was found in the C version soon after |
| [XML in Chrome](https://www.mail-archive.com/blink-dev%40chromium.org/msg16709.html), Google, 2026 | C | Slower, 36% at the median on Android. It ships anyway, because it rules out a whole class of security bugs |
| [BMP images in Chromium](https://microsoftedge.github.io/edgevr/posts/Rustifying-Image-Codecs-in-Chromium/), Microsoft, 2026 | C++ | 20% to 50% less time per image on average. It took about six months |
| [Brotli in Edge](https://microsoftedge.github.io/edgevr/posts/Beyond-Images-Bringing-Rust-Brotli-to-Edge-Network-Stack/), Microsoft, 2026 | C | The speed held in a trial with real users. It showed crashes that other tests had missed, all of them controlled stops |
| [DNS in the modem of the Pixel 10](https://blog.google/security/bringing-rust-to-the-pixel-baseband/), Google, 2026 | C or C++ | Adds 371 KB to the firmware. The goal was safety, not speed |
| [Blastbeat, watches the network](https://rustlab.it/talks/blastbeat-replacing-10-years-of-c-with-rust-and-iouring), Meta, 2026 | C++ | 80% less CPU and 98% fewer system calls. Two programs became one |
| [AV1 video decoder](https://research.google/blog/advancing-science-engineering-with-antigravitys-teamwork-feature/), Google, 2026 | C++ | Around 4x slower as a plain port, 20 to 30% faster after AI agents tuned it. A demo of an AI tool |
| [SQL parser](https://posthog.com/blog/sql-parser), PostHog, 2026 | C++ | 454x faster on average on real queries. It answers a few unusual queries differently |
| [Windows input and output](https://github.com/oven-sh/bun/pull/49254), Bun, 2026 | C (libuv) | 22 to 42% less CPU for busy servers, but bursts of messages between processes got 3 to 8x slower |
| [Brotli](https://github.com/oven-sh/bun/pull/49035), Bun, 2026 | C | Unpacks 1.3 to 1.9x faster. Packing is mostly faster too, but not for every kind of input |
| [PNG images](https://github.com/oven-sh/bun/commit/2b0ace8c6870427b8910038dafb9700d7878d8f7), Bun, 2026 | C | 24 large images take 255 ms instead of 548. No image over 64x64 pixels got slower |
| [Regular expressions](https://github.com/LadybirdBrowser/ladybird/pull/8612), Ladybird browser, 2026 | C++ | Its benchmark score went from 266 to 814. The design is new too |
| [Garbage collector](https://github.com/LadybirdBrowser/ladybird/pull/15296), Ladybird browser, 2026 | C++ | The scripts of 23 idle sites hold 1371 MiB instead of 1671, because it now tidies memory up. The browser is about as fast as before |
| [Image decoding](https://github.com/LadybirdBrowser/ladybird/pull/20087), Ladybird browser, 2026 | C++ | PNG and GIF take about 8% less time. Full-size JPEGs are 6 to 9% faster, shrunken ones 3 to 12% slower |
| [Graph database](https://www.falkordb.com/blog/announcing-falkordb-6-0/), FalkorDB, 2026 | C | 39% fewer CPU instructions over more than 300 test queries. The engine was built from scratch |
| [pgrust, a take on PostgreSQL](https://github.com/malisper/pgrust/releases/tag/v0.2-release), malisper, 2026 | C | 30% more work in a read-only test at 300GB. The published files don't quite reach that |
| [Web server core](https://blog.nearlyfreespeech.net/2026/04/17/how-and-why-we-rewrote-our-production-c-frontend-infrastructure-in-rust/), NearlyFreeSpeech.NET, 2026 | C++ | A couple of percent slower, and visitors don't notice a difference |
| [Text model for Vietnamese](https://github.com/undertheseanlp/underthesea/blob/main/docs/blog/2026-02-02-rewrite-rust-crf-model.md), underthesea, 2026 | C++ | Splits text in 1.18 ms instead of 1.45. Training one of two models got 4% slower |
| [`join`](https://github.com/uutils/coreutils/pull/9982), uutils, 2026 | C | Slower than GNU, 63.1 ms instead of 31.0 with an American English setup |
| [FL2 proxy](https://blog.cloudflare.com/20-percent-internet-upgrade/), Cloudflare, 2025 | NGINX (C) and Lua | Less than half the CPU, and sites answer 10 ms faster at the median. More than 100 engineers worked on it |
| [Fonts in Chrome](https://developer.chrome.com/blog/memory-safety-fonts), Google, 2025 | C | Chasing bugs in the C library cost at least a quarter of an engineer. Tests found 39 bugs in the new code, none critical for security |
| [PNG images in Chrome](https://github.com/image-rs/image-png/discussions/562), Google, 2025 | C | About 15% less time in total on computers, although the median got 4% slower. 8.99% more on Android |
| [Number encoding in RediSearch](https://github.com/RediSearch/RediSearch/pull/6287), Redis, 2025 | C | About as fast as C. A large speedup in the first numbers was a mistake in the benchmark |
| [zlib-rs](https://trifectatech.org/blog/zlib-rs-is-faster-than-c/), Trifecta Tech Foundation, 2025 | C | Unpacks up to 12.95% faster than the C library zlib-ng. Packs faster at the default level and slightly slower at most others |
| [HarfRust, shapes text](https://github.com/harfbuzz/harfrust/discussions/257), HarfBuzz, 2025 | C++ | Slower, 7.34 ms instead of 6.54 in a test with the Roboto font |
| [Security software, 30,000 lines](https://runsafesecurity.com/blog/convert-c-to-rust/), RunSafe Security, 2025 | C++ | Files got 35% smaller. The first version was 2x slower, after tuning it was roughly on par |
| [`sort`](https://github.com/uutils/coreutils/pull/7567), uutils, 2025 | C | A million numbers take 175.1 ms instead of 198.2 with GNU |
| [fish shell](https://fishshell.com/blog/rustport/), 2024 | C++, 57,000 lines | Usually slightly faster. Planned as half a year, it took almost two years |
| [rav1d, an AV1 decoder](https://www.memorysafety.org/blog/rav1d-performance-optimization/), Prossimo and Immunant, 2024 | C | Still slower than C, but by less than 6% instead of about 11% at first |
| [Limbo, a take on SQLite](https://turso.tech/blog/introducing-limbo-a-complete-rewrite-of-sqlite-in-rust), Turso, 2024 | C | One small query took 506 ns instead of 620. It was still an experiment |
| [Firmware for protected virtual machines](https://security.googleblog.com/2023/10/bare-metal-rust-in-android.html), Android, 2023 | C | The file grew from 220 to around 460 kB. It also does more than the old one |
| [YJIT, makes Ruby faster](https://shopify.engineering/ruby-yjit-is-production-ready), Shopify, 2023 | C | Its extra memory fell to about a third of what the last C version needed, through several changes made along with the port |
| [h3o, a take on Uber's H3](https://grim7reaper.github.io/blog/2023/01/09/the-hydronium-project/), Sylvain Laperche, 2023 | C | Faster in most tests. Finding the cells around a point is up to 55x faster for wide circles, but 2x slower for one ring |
| [Pingora](https://blog.cloudflare.com/how-we-built-pingora-the-proxy-that-connects-cloudflare-to-the-internet/), another Cloudflare proxy, 2022 | NGINX (C) and Lua | About 70% less CPU and 67% less memory for the same traffic |
| [Vibrato, a take on MeCab](https://tech.legalforce.co.jp/entry/2022/09/20/133132), LegalOn Technologies, 2022 | C++ | Splits Japanese text at least 2x faster with the same results |
| [libimagequant, shrinks PNG files](https://pngquant.org/rust.html), ImageOptim, 2022 | C | About the same speed. The code got about 11% bigger without threads and 4% smaller with them, not counting Rust's standard library |
| [hotdog, sends logs to Kafka](https://tech.scribd.com/blog/2020/shipping-rust-to-production.html), Scribd, 2020 | C (rsyslog) | The first version was about 2x slower and needed double the containers. After fixes the author guesses it is about even |
| [Loudness of sound (ebur128)](https://github.com/sdroege/ebur128/commit/adc557d227805885cf810489274f21a077f6069d), sdroege, 2020 | C | 9% slower with all functions switched on, with the same results |
| [Part of librsvg, draws SVG images](https://viruta.org/rsvg-bench-a-benchmark-for-librsvg.html), GNOME, 2018 | C | As fast as before: 95.89 s instead of 95.54 for 5,522 icons. An earlier version with Rust needed 209.50 s |
| [Text encodings in Firefox](https://hsivonen.fi/encoding_rs/), Mozilla, 2018 | C++ | Reads German text 3.36x as fast, but writes old Japanese encodings slower |
| [Settings file of Firefox](https://blog.mozilla.org/nnethercote/2018/03/09/a-new-preferences-parser-for-firefox/), Mozilla, 2018 | C++ | Close to 2x faster, and stricter with broken files |
| [Network streams in GStreamer](https://coaxion.net/blog/2018/04/improving-gstreamer-performance-on-a-high-number-of-network-streams-by-sharing-threads-between-elements-with-rusts-tokio-crate/), Centricular, 2018 | C | 13% CPU instead of 44% for 1,000 streams, because they now share a few threads |
| [miniz_oxide, for zip files](https://github.com/Frommi/miniz_oxide/issues/5), miniz_oxide, 2018 | C | Unpacks code in 395,393 ns instead of 521,172. Packing is mostly close, but over 4x slower for very short inputs |
| [Stylo](https://hacks.mozilla.org/2019/02/rewriting-a-browser-component-in-rust/), Firefox, 2017 | C++, about 160,000 lines | [About 85,000 lines](https://blog.rust-lang.org/2017/11/14/Fearless-Concurrency-In-Firefox-Quantum/). 51 of the part's 69 security bugs could not have happened in Rust, but the rewrite brought one old bug back |
| [MP4 files in Firefox](https://hacks.mozilla.org/2016/07/shipping-rust-in-firefox/), Mozilla, 2016 | C++ | The first Rust in Firefox. Mozilla counted no problems in over a billion uses |
| [Brotli](https://dropbox.tech/infrastructure/lossless-compression-with-brotli), Dropbox, 2016 | C | Unpacks at 72% of the speed of C. Clearing memory and checking every access explain only a part of that |
| [fast_rsync](https://github.com/dropbox/fast_rsync/), Dropbox | C | Fingerprints 4 MB in 1.0696 ms instead of 5.8521. It supports only the old format |
| [bzip2](https://trifectatech.org/blog/bzip2-crate-switches-from-c-to-rust/), Trifecta Tech Foundation | C | Up to about 15% fewer CPU cycles for packing and 4 to 10% fewer for unpacking |
| [jaq, a take on jq](https://github.com/01mf02/jaq), 01mf02 | C | Faster in most of the author's tests, once 260 ms instead of 1790, and slower in a few |
| [Spellbook, a take on Nuspell](https://github.com/helix-editor/spellbook/blob/master/docs/compare.md), Helix editor | C++ | Checks a word in 42.82 ns instead of 125.89. One case is slightly slower |
| [Snappy](https://github.com/burntsushi/rust-snappy/), BurntSushi | C++ | About as fast as the C++ library |
| [Ryū, prints decimal numbers](https://github.com/dtolnay/ryu), dtolnay | C | As fast as the C version, a line by line port |

## From Go

| Program | Before | What came out of it |
| --- | --- | --- |
| [tsrs, checks TypeScript](https://building.owner.com/tsrs), Owner.com, 2026 | Go | 37,000 files take 8.75 s instead of 61.4 and 6.1 GiB of memory instead of 36.0. A newer version in Go needs 43.4 s and 28.8 GiB |
| [tsc-rs, also checks TypeScript](https://github.com/pingdotgg/ts-rust/), pingdotgg, 2026 | Go | One app takes 1.46 s instead of 21.30 in fast mode. 200 small projects take longer, 1794 ms instead of 971 |
| [Counter Service](https://engineering.grab.com/counter-service-how-we-rewrote-it-in-rust), Grab, 2025 | Go | 4.5 CPU cores instead of 20 for the same traffic, but the slowest answers got no faster |
| [GotaTun](https://mullvad.net/en/blog/announcing-gotatun-the-future-of-wireguard-at-mullvad-vpn), Mullvad VPN, 2025 | Go | On Android, the crash rate that users notice fell from 0.40% to 0.01% in the first weeks |
| [Lambda extension](https://www.datadoghq.com/blog/engineering/datadog-lambda-extension-rust/), Datadog, 2025 | Go | Adds 70 ms to a cold start instead of about 450, with almost 40% less memory |
| [Lambda extension](https://newrelic.com/blog/infrastructure-monitoring/a-new-era-for-new-relics-lambda-extension-from-go-to-rust), New Relic, 2025 | Go | About 40% less billed time and 13% less memory on cold starts. It was redesigned too |
| [Payments for TikTok LIVE](https://wxiaoyun.com/blog/rust-rewrite-case-study/), TikTok, 2025 | Go | 99 of 100 answers arrive within 4.79 ms, before it was 19.87. Only the busiest parts moved |
| [Media Proxy](https://discord.com/blog/discord-patch-notes-february-3-2025), Discord, 2025 | Go | About 22% less waiting overall and over 40% less at the slow end. The setup around it was renewed too |
| [Account services](https://www.influxdata.com/blog/rust-monolith-migration-influxdb/), InfluxData, 2025 | Go | Five people moved them in three months, one endpoint at a time and without downtime. No speed numbers |
| [Gateway](https://rivet.dev/blog/2025-06-02-faster-route-propagation-by-rewriting-our-traefik-gateway-in-rust/), Rivet, 2025 | Go (Traefik) | New routes work after 1 ms instead of 2 seconds, because of the design more than the language |
| [Reader for Ethereum logs](https://dev.to/arnaudbriche/from-go-to-rust-supercharging-our-clickhouse-udfs-with-alloy-376l), Agnostic, 2025 | Go | 1.21 million events per second instead of 632,860. Before the tuning it was only 17% better |
| [Index for metrics](https://www.datadoghq.com/blog/engineering/timeseries-indexing-at-scale/), Datadog, 2024 | Go | Heavy operations run up to 6x faster. The new index writes noticeably more to disk |
| [Turborepo](https://turborepo.dev/blog/turbo-1-12-0), Vercel, 2024 | Go | The program got 58% smaller when the last Go code was gone |
| [tailspin, colors log files](https://github.com/bensadeh/tailspin/blob/main/CHANGELOG.md), bensadeh, 2023 | Go | A 44 MB log takes 8.80 s instead of 74.90, and 0.15 since version 7. The Go version built its patterns again for every line |
| [Read States](https://discord.com/blog/why-discord-is-switching-from-go-to-rust), Discord, 2020 | Go | The pauses about every two minutes are gone, and speed, CPU and memory all got better. Only charts, no exact figures |
| [Kata Containers agent](https://katacontainers.io/blog/kata-containers-version-2-0-ships-with-rust-agent-for-improved-security-performance-with-10x-footprint-reduction/), Kata Containers, 2020 | Go | 300 KB instead of 11 MB. It also moved from gRPC to the smaller ttRPC |

## From Java, Kotlin and Scala

| Program | Before | What came out of it |
| --- | --- | --- |
| [Gateway for turbine data](https://corradomazzarelli.com/professional/icebox), GE Vernova, 2026 | Java | 0.45% CPU instead of about 15% and 46 MiB of memory instead of 310. The first Rust design was hardly better |
| [Part of the online shop](https://corrode.dev/blog/otto-rust-interview/), OTTO, 2026 | Kotlin | Roughly half the waiting for 99 of 100 answers, with a quarter of the resources |
| [Data streams](https://goldsky.com/blog/open-sourcing-streamling), Goldsky, 2026 | Java (Apache Flink) | One job needs 0.3 CPU cores instead of more than 10. It is a new engine, not a port |
| [FastQC, checks DNA data](https://ewels.github.io/FastQC-Rust/about/performance/), Phil Ewels, 2026 | Java | A 7.3 GB file takes 37 s instead of 7 min 32 s. The newest Java version needs 2 min 47 s |
| [Core of an ad SDK](https://www.cloudx.ai/posts/one-sdk-core-in-rust), CloudX, 2026 | Kotlin and Objective-C | Starts in 1.56 s instead of 1.82 in one Android game |
| [Adjudicator](https://www.allthingsdistributed.com/2025/05/just-make-it-scale-an-aurora-dsql-story.html), part of Amazon Aurora DSQL, 2025 | Kotlin | 30,000 transactions per second after a few weeks. Years of tuning had brought the Kotlin version to 3,000 |
| [FishDB, finds posts for the feed](https://www.linkedin.com/blog/engineering/infrastructure/fishdb-a-generic-retrieval-engine-for-scaling-linkedins-feed), LinkedIn, 2025 | Java | Twice the queries per server and 50% less hardware. The design is new too |
| [Feature Store](https://medium.com/agoda-engineering/why-we-bet-on-rust-to-supercharge-feature-store-at-agoda-ed4a70d2efb7), Agoda, 2025 | Scala | 13% of the old CPU use at the switch, and 84% less yearly cost than staying on Scala |
| [API gateway](https://blog.paypay.ne.jp/en/scaling-paypay-with-rust/), PayPay, 2025 | Java and Node.js | For one feature 2.4 CPUs instead of 40 and 240 MB of memory instead of 24 GB. A service that was no longer needed went away too |
| [Monitoring data](https://tech.dewu.com/article?id=162), Dewu, 2025 | Java | 68% less memory and 40% less CPU in tests. Rust is harder to learn and slower to write |
| [TypeDB 3](https://typedb.com/blog/first-look-at-typedb-3-benchmarks), TypeDB, 2025 | Java | 19,278 test jobs in ten minutes instead of 4,204. The design is new too |
| [Sign-in service](https://medium.com/cimb-niaga-engineering/delivering-superior-banking-experiences-bc7ca491eae5), CIMB Niaga, 2024 | Java | Starts in less than a second instead of about 31.9, with 8 MB of memory instead of 3.8 GB |
| [Static analyzer](https://www.datadoghq.com/blog/engineering/how-we-migrated-our-static-analyzer-from-java-to-rust/), Datadog, 2024 | Java | Three times the speed and a tenth of the memory. The move took one month instead of the planned three |
| [Data pipeline](https://velvia.github.io/presentations/2023-conviva-scala-to-rust/index.html), Conviva, 2023 | Scala | 22x the throughput in the team's test. Neither version was tuned or in production |
| [Raphtory, for graphs](https://github.com/Pometry/Raphtory/releases/tag/v0.3.1), Pometry, 2023 | Scala | A test graph needs 7 GB of memory instead of about 120 |
| [List of decks in AnkiDroid](https://github.com/ankidroid/Anki-Android/pull/11599), AnkiDroid, 2022 | Java | 70 ms instead of 2.4 s with a large collection in a simulator |
| [Linkerd proxy](https://www.infoq.com/articles/linkerd-v2-production-adoption/), Buoyant, 2019 | Scala | Well under 10 MB of memory. The old one was hard to get below 150 |
| [Gnirehtet, shares internet with a phone](https://blog.rom1v.com/2017/09/gnirehtet-rewritten-in-rust/), Genymobile, 2017 | Java | About 4x less CPU time and under 3 MB of memory instead of about 86. The program file is bigger |
| [Buck2, builds code](https://buck2.build/docs/about/why/), Meta | Java | Twice as fast as Buck1 in Meta's own tests. The design is new too |
| [Data platform](https://www.infoq.com/presentations/rust-lessons/), Momento | Kotlin | 32,000 requests per second instead of 20,000 on one server. At that load the slowest answers first jumped to 100 ms |

## From Ruby and PHP

| Program | Before | What came out of it |
| --- | --- | --- |
| [Storefront Renderer](https://shopify.engineering/rust), Shopify, 2026 | Ruby | Less than half the CPU and 48% less server time at the median. AI agents wrote most of it, and it was compared with the Ruby version more than a billion times |
| [Campfire, a chat app](https://github.com/basecamp/once-campfire-rust/blob/main/bench/results/v0.1.2-20260929/report.md), Basecamp, 2026 | Ruby (Rails) | Starts in 143 ms instead of 2,607 and idles at 15.0 MB of memory instead of 355 |
| [First APIs of the server](https://appwrite.io/blog/post/appwrite-is-moving-from-php-to-rust), Appwrite, 2026 | PHP | 2,758 requests per second instead of 1,045 for the Users API. Most of the server still runs on PHP |
| [MySQL reader for SQLite](https://github.com/WordPress/sqlite-database-integration/pull/381), WordPress, 2026 | PHP | Reading a set of queries takes 1.1574 s instead of 14.3114, without running them. Servers without the extension keep using PHP |
| [Book club app](https://tweedegolf.nl/en/blog/120/green-rust/), Tweede golf, 2024 | PHP | 11,297 pages in 20 seconds instead of 283. The design and the database queries changed too |
| [API that syncs a user's data](https://pen.so/2022/05/30/ruby-vs-rust-memory-usage/), Beam, 2022 | Ruby (Rails) | Over 50,000 rows need up to 4 MB of memory. The whole Rails app went up to 2 GB |
| [Reading IDs](https://github.hausgold.de/extending-ruby-with-rust), HAUSGOLD, 2022 | Ruby | 19.8x faster than plain Ruby, 4.1x faster than tuned Ruby |
| [Dispatcher](https://deliveroo.engineering/2019/02/14/moving-from-ruby-to-rust.html), Deliveroo, 2019 | Ruby | A large zone takes 0.8 s instead of about 4. Loading and saving data is now most of the time |
| [One slow calculation](https://vericred.github.io/2019/11/11/why-we-chose-to-use-rust.html), Vericred, 2019 | Ruby (Rails) | Over 98% less time |
| [File paths (FasterPath)](https://github.com/danielpclark/faster_path), danielpclark | Ruby | Saves 31% to 95.5% of the time on Ruby 3.4, depending on the function |

## From other languages

| Program | Before | What came out of it |
| --- | --- | --- |
| [Bun](https://bun.com/blog/bun-in-rust), owned by Anthropic, 2026 | Zig, 535,496 lines | 2% to 5% faster, and 128 old bugs are gone. AI agents ported it in 11 days for about $165,000. The port brought 19 new bugs, since fixed |
| [Flow, checks types](https://medium.com/flow-type/flows-ocaml-to-rust-port-78b95bcf49e9), Meta, 2026 | OCaml | Generally 2x faster on huge code bases. The first Rust version was much slower and ran out of memory on some |
| [Proton Mail for iOS and Android](https://proton.me/blog/next-generation-proton-mail-mobile-apps), Proton, 2026 | Two separate apps | Almost 80% of the code is now shared. The crash rate on iOS fell from 0.12% to 0.05%, on Android it is where it was before |
| [Search for sensitive data](https://www.island.io/blog/crossing-runtimes-accelerating-c-with-rust-and-cursor), Island, 2026 | C# | In the best case a 1MB file takes 5.2 ms instead of 42.9. C# was still better for simple patterns |
| [FVCOM, an ocean model](https://antigravity.google/blog/modernizing-40-year-old-scientific-code-with-gemini-4-argon/), Google, 2026 | Fortran | The core takes 469 ms instead of 883. An AI agent ported it, as a demo of the tool |
| [Game statistics](https://www.scylladb.com/2025/06/03/rust-rewrite-postgres-exit-blitz/), Blitz, 2025 | Elixir | Four cloud servers instead of over a hundred cores. The database changed too |
| [SeekStorm, a search engine](https://seekstorm.com/blog/sneak-peek-seekstorm-rust/), SeekStorm, 2023 | C# | 2 to 4x faster, the makers say. The design is new too |

## The ones that went another way

| Program | Before | What happened |
| --- | --- | --- |
| [Prisma](https://www.prisma.io/blog/from-rust-to-typescript-a-new-chapter-for-prisma-orm), 2025 | Query engine in Rust | Moved to TypeScript. Reading 25,000 records went from 185 to 55 ms, because the data no longer has to cross between two languages |
| [TypeScript 7](https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/), 2026 | TypeScript | Microsoft [chose Go](https://github.com/microsoft/typescript-go/discussions/411) for it. Full builds are typically 8 to 12 times faster |
| [curl with hyper](https://daniel.haxx.se/blog/2024/12/21/dropping-hyper/), 2024 | An optional HTTP part in Rust | Removed after four years. It was about 95% done, but no users asked for it and almost no developers could work on it |
| [Architect of Ruin](https://deadmoney.gg/news/articles/migrating-away-from-rust), a game, 2025 | Rust with Bevy | Rewritten in C# with Unity in about six weeks. Trying out ideas was slow, and engine updates kept breaking things |
| [`brew` in Rust](https://github.com/Homebrew/brew-rs), Homebrew, 2026 | Ruby | Dropped. New downloads got 1.14x faster and cached ones 3.99x, but installing 50 packages took 93.54 s instead of 8.87 |
| [ESLint](https://github.com/eslint/eslint/discussions/21626), ESLint, 2026 | JavaScript | Stays in JavaScript. The volunteers lack the time, and keeping all the plugins working would be very hard |
| [Roc, a programming language](https://rtfeldman.com/rust-to-zig), Roc, 2026 | Rust | Rewritten in Zig for faster builds and more control over memory. A small change now builds in 0.035 s. The old code needs 3.4 s with a current Rust |
| [openui-lang parser](https://www.openui.com/blog/rust-wasm-parser), Thesys, 2026 | Rust in the browser | Moved to TypeScript and got 2.2 to 4.6x faster, because the data no longer has to be copied |
| [Dates in FormatJS, for browsers](https://github.com/formatjs/formatjs/commit/1e56b50d533d08c1c2d6a05e909d4414c2562eaa), FormatJS, 2026 | Rust in the browser | Removed. TypeScript had won all 43 speed tests against it. The native Rust version stays and is faster than TypeScript |
| [Orchestrion-JS](https://github.com/nodejs/orchestrion-js/issues/42), Node.js, 2026 | Rust | Moved to JavaScript, although that runs slower. It is smaller, needs no compiler, and more people can help |
| [Orbit](https://github.com/coollabsio/orbit/pull/205), coollabs, 2026 | Rust | Moved to Go. A build after a small change takes about 0.5 s instead of 16 |
| [Downloads in ProteinPaint](https://github.com/stjude/proteinpaint/pull/4656), St. Jude, 2026 | Rust | Moved to TypeScript to share limits and settings with the rest. A download takes 29 s instead of 27 |
| [Bref, PHP on AWS Lambda](https://mnapoli.fr/bref-runtime-in-rust), Bref, 2026 | PHP | Stays in PHP. With Rust a warm request took 6.0 ms instead of 6.8, but that came from dropping PHP-FPM, not from the language |
| [New backend systems](https://wso2.com/library/blogs/goodbye-java-hello-go/), WSO2, 2026 | Java | Chose Go. Rust gives more control than their software needs |
| [ClickHouse](https://clickhouse.com/blog/alexey-p99-2025-rust-in-clickhouse), ClickHouse, 2025 | C++ | Stays in C++. Rewriting 1.5 million lines would take years. New parts may be in Rust |
| [Market data feeds](https://databento.com/blog/why-we-didnt-rewrite-our-feed-handler-in-rust), Databento, 2025 | C++ | Rewritten in C++ again. Reusing memory was hard in Rust, and the team knew C++ better |
| [Reading database changes](https://risingwave.com/blog/why-we-didnt-rewrite-debezium-in-rust/), RisingWave, 2025 | Java (Debezium) | Stays with Java after failed tries. Redoing the tested readers could take years |
| [Railpack, builds apps](https://blog.railway.com/p/introducing-railpack), Railway, 2025 | Rust | The new version is in Go, because the libraries it needs are |
| [One step in Qiskit](https://github.com/Qiskit/qiskit/pull/14381), IBM, 2025 | Python | The Rust version was taken back because it blocked other work. It gained less speed than hoped, but the team still wants one |
| [Rate limiter](https://github.com/DataDog/dd-trace-py/pull/10225), Datadog, 2024 | Rust | Back to Python after a bug fix failed. Rust was much faster, but the speed did not matter there |
| [Media converter in Proton](https://github.com/ValveSoftware/Proton/commit/da36c977f919e4744769b55384cec23000c83419), Valve, 2024 | Rust | Removed, 4,547 lines. Another part of the program does the job now |
| [MarkupSafe](https://github.com/pallets/markupsafe/issues/433), Pallets, 2024 | C | Stays in C for now. An early Rust version was about as fast and just as complex. The maintainer is still open to one |
| [stc, checks TypeScript](https://github.com/swc-project/swc/issues/571), SWC, 2024 | Rust | Given up. The maintainer could not keep up with TypeScript in another language |
| [Data API](https://www.infoq.com/presentations/rust-adoption-journey/), TrueLayer, 2023 | C# | A much faster Rust prototype never went live, because the company was not ready in 2019. Other services moved to Rust later |
| [Taskwarrior](https://github.com/GothenburgBitFactory/taskwarrior/discussions/3187), Taskwarrior, 2023 | C++ | The command line stays in C++. Copying every old behavior would be too hard |
| [wasmCloud host](https://wasmcloud.com/blog/host-there-and-back-again/), wasmCloud, 2023 | Rust | Went to Elixir in 2021, then decided to come back to Rust |
| [Omnigres](https://yrashk.com/blog/2023/01/07/why-not-rust-for-omnigres/), Yurii Rashkovskii, 2023 | A new project | Chose C. The Rust tools for Postgres did not cover enough, and builds were slow |
| [Direct File, a tax service](https://github.com/IRS-Public/direct-file/blob/main/docs/adr/adr-language.md), IRS, 2022 | Ruby | Chose Scala. The team did not know Rust well enough |
| [Images in Micrio](https://engineering.q42.nl/webassembly-beyond-the-browser/), Q42, 2022 | Rust | Redone in C after five months, because WebP output was missing |
| [zk, for notes](https://github.com/zk-org/zk/discussions/248), mickael-menu, 2022 | Rust | Moved to Go after a month. Learning Rust slowed the work down |
| [dumb-init](https://github.com/Yelp/dumb-init/pull/262), Yelp, 2021 | C | Said no to a Rust port from outside. The team had neither time nor practice to look after it |
| [esbuild](https://github.com/evanw/esbuild/issues/189), Evan Wallace, 2020 | Rust | Moved to Go in the early days. The author got far more done in Go |
| [Dark](https://blog.darklang.com/why-dark-didnt-choose-rust/), Dark, 2020 | OCaml | Chose F#. A good library for Google Cloud was missing, and Rust was too low level for the work |
| [Image previews in Pinafore](https://github.com/nolanlawson/pinafore/pull/1781), Nolan Lawson, 2020 | JavaScript | Stays in JavaScript. Rust won only the first runs, and WebAssembly made the code more complex |
| [vdirsyncer](https://github.com/pimutils/vdirsyncer/issues/790), pimutils, 2020 | Rust | Back to Python. The Rust branch was broken and too hard for others to work on |
| [Way Cooler, a window manager](https://way-cooler.org/blog/2019/04/29/rewriting-way-cooler-in-c.html), Way Cooler, 2019 | Rust | Rewritten in C. About 11,000 lines of wrapper code covered less than half of the library it needs |
| [Shapes in Dust3D](https://github.com/huxingyi/blogs/blob/master/_posts/2019-03-13-why-i-rewrote-the-mesh-generator-of-dust3d-from-rust-to-cplusplus.md), Dust3D, 2019 | Rust | Rewritten in C++. The borrow checker kept distracting the author, and Rust lacked good libraries for windows and 3D shapes |

## What the list teaches

- **People write about rewrites that worked.** So this list looks better than the average rewrite. The rows with a "but" are the ones to read twice.
- **It depends on where you come from.** Only one of the 51 programs that came from Python reports no gain at all. Of the 55 that came from C or C++, 18 ended up about as fast as before or slower. Several of those moved for safety.
- **The first version is often slow.** The Rust version of Flow ran out of memory at first, the one of librsvg took over twice as long as the C code, and Prime Agent needed more than five times as long to start as it does now. Plan time for tuning.
- **It is not only the language.** More than 20 rows say that something else changed too, such as the design, the number of threads or the database. Cloudflare says its biggest reason is that the new system does less work.
- **Checking takes longer than writing.** Anthropic's version passed about 98% of its tests while only about a quarter of the inputs matched on live traffic. [These 40 lines](/docs/migrate/what-breaks) show how that happens.
- **Saying no has three common reasons.** The team doesn't know Rust or has no time for it, a library is missing, or copying data between two languages eats the gain. The last one is also why our port of the tiny [`ms` library](/docs/real-world/vercel-ms) is slower than the original.

## Before you add yours

Measure first. This runs your program once and says which part is worth moving, and the answer can be "keep the original":

```sh
npm install -g rust-anything
rust-anything worth-it . -- python3 bench.py
```

Put the result into the [speedup calculator](/docs/migrate/speedup-calculator) to see what the whole program would gain. If it still looks good, [move one piece at a time](/docs/migrate/rewrite-in-rust) and compare each piece with the old code.

## Questions

### Is a program always faster after a rewrite in Rust?

No. 18 of the 55 programs that came from C or C++ ended up about as fast as before or slower, and Grab's service in Go got no faster answers. Most of the big jumps came from Python, JavaScript, Ruby, PHP and Java.

### Has anyone gone back from Rust?

Yes. Prisma and the parser of openui-lang moved to TypeScript, Roc to Zig and Orbit to Go. [The last table](#the-ones-that-went-another-way) has them with their reasons, next to the teams that decided against Rust before they started.

### Were any of these written by AI?

At least 25, nearly all of them in 2026. Among them are Bun, Shopify's Storefront Renderer, GitHub's Copilot runtime and the first version of Anthropic's Messages API. The good posts describe at length how the result was checked. What such a move costs: [57 published bills](/docs/migrate/ai-rewrite-cost).

### Did any of them use Rust Anything?

No. What we ported with our own tool is on [a page of its own](/docs/real-world/overview), with the slow results next to the fast ones.

### How do I add a case?

[Open an issue](https://github.com/erkamyaman/rust-anything/issues/new) with a link to a page by the makers. It needs a number or a clear result, good or bad.

Next: [When a rewrite pays off](/docs/migrate/rewrite-in-rust) · [Speedup calculator](/docs/migrate/speedup-calculator) · [What an AI rewrite costs](/docs/migrate/ai-rewrite-cost)
