import argparse
import hashlib
import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
PYTHON_PAGE = HERE.parent / "rust-vs-python"
RUST = HERE / "rust"
PROGRAMS = {
    "planets": ["10000000"],
    "typos": ["words.txt", "typos.txt"],
    "route": ["grid.txt"],
    "top": ["sales.csv"],
    "sales": ["sales.csv"],
    "words": ["text.txt"],
    "sort": ["names.txt"],
    "logs": ["access.log"],
    "hello": [],
}
LANGUAGES = ["js", "rust"]
SOURCE = {"js": "{}.js", "rust": "src/bin/{}.rs"}


def node_command(path):
    found = shutil.which(path)
    if not found:
        raise argparse.ArgumentTypeError(f"no node command at {path}")
    return os.path.abspath(found)


def cargo_build(crate, *more):
    subprocess.run(["cargo", "build", "--release", "--locked", "--quiet", *more], cwd=crate, check=True)
    about = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--no-deps"], cwd=crate))
    return Path(about["target_directory"])


def once(command):
    start = time.perf_counter()
    child = subprocess.Popen(command, stdout=subprocess.PIPE)
    answer = hashlib.file_digest(child.stdout, "sha256").hexdigest()
    _, status, used = os.wait4(child.pid, 0)
    seconds = time.perf_counter() - start
    child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode:
        sys.exit(f"{command[0]} {command[1:]} ended with {child.returncode}")
    memory = used.ru_maxrss if platform.system() == "Darwin" else used.ru_maxrss * 1024
    return answer, {"seconds": seconds, "cpu": used.ru_utime + used.ru_stime, "memory": memory}


def middle(runs):
    return {name: round(statistics.median(run[name] for run in runs), 4) for name in runs[0]}


def lines(paths):
    return sum(bool(line.strip()) for path in paths for line in path.read_text().splitlines())


def measure(commands, runs):
    samples = {name: {way: [] for way in ways} for name, ways in commands.items()}
    for name, ways in commands.items():
        if len({once(command)[0] for command in ways.values()}) > 1:
            sys.exit(f"{name}: the answers differ")
    for _ in range(runs):
        for name, ways in commands.items():
            for way, command in ways.items():
                samples[name][way].append(once(command)[1])
    return {name: {way: middle(found) for way, found in ways.items()} for name, ways in samples.items()}


def main():
    options = argparse.ArgumentParser(description="The same programs in JavaScript and Rust: same answers, then speed and memory.")
    options.add_argument("--node", type=node_command, default="node")
    options.add_argument("--data", type=Path, default=PYTHON_PAGE / "data")
    options.add_argument("--runs", type=int, default=15)
    options.add_argument("--only", type=lambda text: text.split(","), default=list(PROGRAMS))
    options.add_argument("--save", type=Path)
    options = options.parse_args()

    if not (options.data / "backup.bin").exists():
        subprocess.run([sys.executable, PYTHON_PAGE / "data.py", options.data], check=True)
    release = cargo_build(RUST) / "release"
    browser = cargo_build(HERE / "browser", "--target=wasm32-unknown-unknown") / "wasm32-unknown-unknown" / "release" / "planets_in_the_browser.wasm"

    commands = {}
    for name in options.only:
        inputs = [value if value.isdigit() else str(options.data / value) for value in PROGRAMS[name]]
        commands[name] = {"js": [options.node, str(HERE / "js" / f"{name}.js"), *inputs], "rust": [str(release / name), *inputs]}
    steps = PROGRAMS["planets"]
    others = {
        "hello": {"js": [options.node, str(HERE / "js" / "hello.js")], "ts": [options.node, str(HERE / "ts" / "hello.ts")]},
        "planets": {
            "js": [options.node, str(HERE / "js" / "planets.js"), *steps],
            "ts": [options.node, str(HERE / "ts" / "planets.ts"), *steps],
            "browser": [options.node, str(HERE / "browser" / "run.js"), str(browser), *steps],
            "rust": [str(release / "planets"), *steps],
        },
    }
    rows = measure(commands, options.runs)
    print(f"{len(rows)} programs, the same answers in both languages")
    print(f"{'':10}{'time':>20}{'CPU time':>20}{'peak memory':>24}")
    print(f"{'':10}" + "".join(f"{language:>{width}}" for width in (10, 10, 12) for language in LANGUAGES))
    for name, found in rows.items():
        print(
            f"{name:10}"
            + "".join(f"{row['seconds']:>9.3f}s" for row in found.values())
            + "".join(f"{row['cpu']:>9.3f}s" for row in found.values())
            + "".join(f"{row['memory'] / 1e6:>9.1f} MB" for row in found.values())
        )
    more = measure(others, options.runs)
    for name, found in more.items():
        print(f"{name}: " + ", ".join(f"{way} {row['seconds']:.3f}s" for way, row in found.items()))

    counted = [name for name in rows if name != "hello"] or ["hello"]
    folders = {"js": HERE / "js", "rust": RUST}
    size = {language: lines([folders[language] / SOURCE[language].format(name) for name in counted]) for language in LANGUAGES}
    print("lines without blank ones: " + ", ".join(f"{language} {count}" for language, count in size.items()))
    ship = {
        "node": os.path.getsize(os.path.realpath(options.node)),
        "js": sum((HERE / "js" / f"{name}.js").stat().st_size for name in counted) // len(counted),
        "rust": sum((release / name).stat().st_size for name in counted) // len(counted),
    }
    print("bytes, middle program: " + ", ".join(f"{what} {count:,}" for what, count in ship.items()))
    if options.save:
        version = lambda *command: subprocess.check_output(command, text=True).splitlines()[0]
        about = {
            "date": time.strftime("%Y-%m-%d"),
            "node": version(options.node, "--version"),
            "rust": version("rustc", "--version"),
            "machine": f"{platform.system()} {platform.release()} {platform.machine()}, {os.cpu_count()} cores",
            "runs": options.runs,
            "lines": size,
            "bytes": ship,
        }
        options.save.parent.mkdir(parents=True, exist_ok=True)
        options.save.write_text(json.dumps({"about": about, "programs": rows, "more": more}, indent=1) + "\n")


if __name__ == "__main__":
    main()
