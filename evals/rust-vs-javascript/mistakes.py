import argparse
import re
import subprocess
from pathlib import Path

from run import node_command

HERE = Path(__file__).resolve().parent / "mistakes"
STRICT = ["--noEmit", "--strict", "--target", "esnext", "--module", "nodenext", "--types", "", "--pretty", "false"]


def run(command):
    try:
        ran = subprocess.run(command, capture_output=True, text=True, timeout=5)
    except subprocess.TimeoutExpired as late:
        return f"hangs, stopped after 5 seconds, had printed {(late.stdout or b'').decode().strip()!r}"
    out, error = ran.stdout.strip(), ran.stderr
    if ran.returncode:
        said = re.search(r"^\w*Error: .*|^.*attempt to .*", error, re.M)
        return f"stops: {said[0] if said else error.strip()}, exit code {ran.returncode}, had printed {out!r}"
    return f"prints {out!r}"


def in_rust(name, flags):
    command = ["cargo", "run", "--quiet", "--locked", "--bin", name, *flags]
    built = subprocess.run([*command[:1], "build", *command[2:]], cwd=HERE / "rust", capture_output=True, text=True)
    said = re.findall(r"^(?:error|warning)(?!: could not|: `).*", built.stderr, re.M)
    if built.returncode:
        return "doesn't compile: " + said[0]
    return "".join(f"{line}, " for line in said) + run([*command, "--manifest-path", str(HERE / "rust" / "Cargo.toml")])


def main():
    options = argparse.ArgumentParser(description="Twelve classic mistakes: what the tools say and what the program does.")
    options.add_argument("--node", type=node_command, default="node")
    options.add_argument("--tsc", nargs="+", default=["npx", "--yes", "--package=typescript", "tsc"])
    options.add_argument("--only", type=lambda text: text.split(","), default=sorted(path.stem for path in (HERE / "ts").glob("*.ts")))
    options = options.parse_args()
    for name in options.only:
        source = HERE / "ts" / f"{name}.ts"
        print(name)
        print("  JavaScript           " + run([options.node, source]))
        checked = subprocess.run([*options.tsc, *STRICT, source], capture_output=True, text=True)
        print("  TypeScript           " + (re.sub(r"^.*?: ", "", checked.stdout.splitlines()[0]) if checked.returncode else "says nothing"))
        print("  Rust, debug build    " + in_rust(name, []))
        print("  Rust, release build  " + in_rust(name, ["--release"]))


if __name__ == "__main__":
    main()
