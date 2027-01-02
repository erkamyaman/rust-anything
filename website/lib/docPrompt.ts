import { stripLocale, messages } from './i18n'
import { localizedNav } from './nav'

const tasks: Record<string, string> = {
  'worth-it': 'Check rust-anything --version (6.3.0 or newer). Identify a representative local workload and confirm it and my speedup target with me. Run rust-anything worth-it . -- <workload> with the actual command. Report the verdict, bottleneck, measured share and theoretical whole-run ceiling. If evidence is insufficient, suggest a longer run. Stop before porting anything.',
  'the-loop': 'Locate the last completed migration step from project artifacts. Explain the evidence for that step and propose the next check before proceeding.',
  go: 'Find the slow command used in this repository. Prepare a rust-anything go command for that workload and describe how to verify and undo the port. Stop before running it.',
  batches: 'Trace calls across the Rust boundary. Compare per-item and batch overhead and propose a benchmark that preserves ordering and errors.',
  bridge: 'Identify one function and map its parameters, return type, errors and ownership across the Rust boundary. Show the proposed bridge command.',
  record: 'Select representative, boundary and invalid inputs for one function. Explain how to record them locally and exclude secrets.',
  coverage: 'Inspect the recorded cases and list untested branches, boundary values and failure paths. Suggest the three most useful additional cases.',
  diff: 'Find the first mismatch, reduce it to a reproducible case and explain the behavior on both sides. Do not accept differences automatically.',
  'float-tolerance': 'Compare absolute and relative float errors in the recorded cases. Check NaN, infinities and near-zero values before proposing a justified tolerance.',
  port: 'Locate the port.rs target and describe the original behavior, required dependencies and edge cases. Propose the smallest implementation and replay check.',
  bench: 'Find the generated crate and its recorded cases. Compare original and Rust timings including bridge costs, and flag noisy or missing measurements.',
  shadow: 'Plan a local shadow run using safe inputs. Identify side effects that must be isolated and explain how to inspect mismatches without switching implementations.',
  switch: 'Check the current implementation and gate evidence. Show enable, disable and recovery steps without changing the active implementation.',
  limits: 'Review one candidate port for behavior that replay cannot prove. Identify missing evidence for side effects, concurrency and unrecorded inputs.',
  'incremental-rewrite': 'Map the smallest independently reversible slice of this project. Identify the first parity check, rollout condition and rollback path.',
  'front-door': 'Map which commands or routes can delegate to Rust and which must stay on the original. Propose a fallback test for each.',
  servers: 'Choose one HTTP route and map its dependencies, side effects and failure modes. Propose local parity checks and a reversible cutover.',
  libraries: 'Map the public API of one module and identify a stable boundary for a Rust port. Explain compatibility risks for its callers.',
  analyze: 'Identify a realistic workload, profile it locally and rank the functions by measured time. Explain which costs Rust could actually change.',
  'rewritten-in-rust': 'Look at this repository first: its language, what it does and why someone may want Rust here. Then read the list and pick the three to five cases closest to it, also ones that got slower or went back. For each, give what the makers published, what it cost them and the link. Finish with what these cases say about this repository and what to measure first. Do not port anything yet.',
  'port-to-blood': 'Run rust-anything --version and blood --version. If one is missing, show me how to install it and wait. Then find one small command line tool or server in this repository that is a good first port to Blood. Tell me the exact rust-anything app record command for it, five inputs you would add yourself and what must not end up in a recording. Do not write any Blood yet.',
  'rust-vs-python': 'Find out if Rust would help this Python project. Look for a command that does realistic work and confirm it with me. Then run rust-anything worth-it . -- <command> (6.3.0 or newer) and say how much of the time is spent in the Python code of the project, and how much in C libraries, the database or the network. Recommend one of three: stay on Python, move one function, or write it in Rust. Give the reason and the next step.',
  'rust-vs-c': 'Find out if Rust would help this C or C++ project. List the files that read data from strangers: files, network messages, command line arguments. For each, look for these mistakes: reading or writing past the end, a pointer kept after the memory moved, a missing check for NULL, an int that gets too big, two threads that change the same data. Name the one file that would be the best first port and say why. If the compiler warnings or the sanitizers are off in the build, tell me how to turn them on first. Do not write any Rust yet.',
  'after-the-port': 'Look at the Rust port in this repository. Check that its cases.jsonl is committed, that rust-anything gate runs on every pull request with base set, and that every line in known-diffs.jsonl has a reason. Then list what a new teammate could not find out from the code alone. Change nothing before I say so.',
  'rust-vs-javascript': 'Find out if Rust would help this JavaScript or TypeScript project. First ask me what hurts: a slow command, a slow build, memory, processor time of a service, or mistakes that reach production. Measure it with a realistic run (node --cpu-prof) and say how much of the time is spent in the code of the project, and how much in Node itself, npm packages, the database or the network. Then look for these mistakes: a promise nobody waits for, text added to a number, || where 0 is a real value, sort without a compare function on numbers, JSON.parse results used without a check, a list changed while looping over it. Leave everything that draws the user interface where it is. If Rust makes sense, name the loop, command or service that should move first, because single small functions get no faster. Do not write any Rust yet.',
  'port-checker': 'Take one function I want to port. Go through its lines and list where the obvious Rust would answer differently from the original: rounding, division, text length and slices, sorting, numbers from text, JSON and regular expressions. For each, give one input that shows it. Do not write the port yet.',
  'ai-rewrite-cost': 'Estimate what it would cost to move this project to Rust with AI agents. Count the lines of code that would move, without tests, generated files and dependencies. Use the published bills on this page: a bit less than 1 cent per old line in the middle, half of them between 0.4 and 4 cents. Give me the range for this project and say that it is a range from other projects. Then name one small part to move first, so that its real bill can replace the estimate, and how we would check that it still gives the same answers. Do not port anything yet.',
  'cost-and-speedup': 'Use measured runtime shares to estimate the whole-run speedup at 2×, 5× and the theoretical limit. Separate measurements from assumptions. Flag any missing evidence for cost estimates.',
  'quick-start': 'Walk me through one local example. Show the original inputs, replay result and first mismatch. Explain how I can reproduce the result.',
  install: 'Check my platform, existing tool versions and PATH. Recommend one compatible install method and show how to verify the installation.',
  doctor: 'Run rust-anything doctor locally and explain each failed check. Prioritize the smallest fix for my environment.',
  'claude-code': 'Run rust-anything --version. If it is missing, show me the two install lines for Claude Code and wait. Then find one function or command in this repository that could move to Rust, show me how to measure it and give me the plan before you write any Rust.',
  codex: 'Run rust-anything --version. If it is missing, show me the three install lines for Codex and wait. Then use the rust-anything skill: find one function or command in this repository that could move to Rust, show me how to measure it and give me the plan before you write any Rust.',
  agents: 'Check which Rust Anything tools are already available to this agent. Explain any missing setup and how to verify it.',
  rustify: 'Help me assess this project in Rustify on Mac. Recommend a mode, folder, workload and target. Explain which information stays local and which optional steps use Pro.',
  gate: 'Review the existing replay evidence and explain whether the gate passes. List exact mismatches and missing test cases. Keep the original active.',
  'cli-parity': 'Identify CLI cases covering flags, exit status, stdout, stderr and invalid input. Propose a replay plan using local fixtures.',
  'http-server-parity': 'Choose one route and design a parity check for status, headers, body and failures using local fixtures. Avoid production requests.',
  'record-replay': 'Plan a recording using non-sensitive fixtures. Explain which outputs to compare and how to reproduce the first divergence.',
  rollout: 'Draft a reversible rollout plan with acceptance criteria, stop conditions and the exact steps to restore the original.',
}

export function docPrompt(path: string, title: string, locale: string) {
  const route = stripLocale(path).replace(/\/$/, '')
  const topic = route.split('/').at(-1) ?? ''
  const task = tasks[topic] ?? (route.startsWith('/docs/languages/') || topic.endsWith('-to-rust')
    ? 'Identify one candidate function, the language boundary and the inputs needed to prove an equivalent Rust implementation. Flag unsupported types and behavior.'
    : 'Apply this guide to my repository. Identify the relevant files, explain which steps apply and give one concrete next step with a command or example and an expected result.')
  return [
    `Use the Rust Anything guide “${title}” as reference (https://rustanything.ai${path}).`,
    task,
    'Keep the assessment local and use free tools. Ask before executing project code, changing files, installing packages or sending data. Report what you verified and what remains unknown.',
    ...(locale === 'en' ? [] : [`Reply in the language of the guide (${locale}).`]),
  ].join('\n\n')
}

export function promptProps(path: string, locale: string) {
  const m = messages(locale)
  const title = localizedNav(locale).flatMap(g => g.items).find(i => i.path === path)?.title
  return {
    prompt: docPrompt(path, title ?? path.split('/').pop() ?? 'Rust Anything', locale),
    label: locale === 'en' ? 'Copy agent prompt' : locale === 'tr' ? 'İstemi kopyala' : m.ui.copy,
    copiedLabel: m.ui.copied,
    preview: locale === 'en' ? 'Preview prompt' : locale === 'tr' ? 'Ajan istemini göster' : m.hero.agentLabel,
  }
}
