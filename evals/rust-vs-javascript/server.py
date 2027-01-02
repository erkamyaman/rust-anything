import argparse
import http.client
import json
import os
import platform
import random
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from run import LANGUAGES, cargo_build, lines, middle, node_command

HERE = Path(__file__).resolve().parent
SHOP = {"js": HERE / "server" / "js" / "shop.js", "rust": HERE / "server" / "rust" / "src" / "main.rs"}
STYLES = ["Blue", "Red", "Crème", "Black & White", "Small", "Folding", "Jalapeño", "Child's"]
MATERIALS = ["Steel", "Wooden", "Glass", "Cotton", "Leather", "Bamboo", "Ceramic", "Copper"]
THINGS = ["Kettle", "Lamp", "Chair", "Mug", "Knife", "Bowl", "Blanket", "Bag", "Clock", "Mirror"]
THINGS += ["Shelf", "Pan", "Teapot", "Candle", "Basket", "Bottle", "Brush", "Towel", "Vase", "Stool"]
SIZES = ["", ' 12"', ' 24"', " <XL>", " 2-pack"]
ODD_IDS = ["0", "-1", "+5", "%2B5", "05", "5.0", "abc", "%35", "5%2F6", "%FF", "5?x=1", "9223372036854775808"]
ODD_LIMITS = ["", "0", "-0", "-1", "+5", "%2B5", "007", "5.0", "1e1", "abc", "%205", "%EF%BC%95", "101", "5&limit=7"]
ODD_LIMITS += ["9223372036854775807", "9223372036854775808", "99999999999999999999"]
ODD_QUERIES = ["", "?", "?q", "?q=", "?q=+", "?q=%20", "?Q=lamp", "?%71=lamp", "?=lamp", "?limit=5", "?&&q=lamp", "?q=lamp&q=mug"]
ODD_QUERIES += ["?q=CR%C3%88ME", "?q=%C4%B0", "?q=%CE%A3", "?q=%E2%84%AA", "?q=%FF", "?q=%26", "?q=%22", "?q=%3Cxl%3E", "?q=a=b"]
ODD_QUERIES += ["?q=a;b", "?q=lamp;limit=5", "?q=%", "?q=%2", "?q=%zz", "?q=lamp&x=%zz", "?q=lamp%00", "?q=" + "a" * 5000]
PIECES = ["q=", "limit=", "&", "=", "+", "%", ";", "%20", "%c3%a9", "%C3%89", "%FF", "%2", "lamp", "MUG", "e", "S", "5", "-", "0", "é".encode().hex("%")]


def make(folder):
    rng = random.Random(2027)
    products = [
        {
            "id": number,
            "name": f"{rng.choice(STYLES)} {rng.choice(MATERIALS)} {rng.choice(THINGS)}{rng.choice(SIZES)}",
            "category": rng.choice(["kitchen", "garden", "home"]),
            "price": rng.randint(100, 99999),
            "stock": rng.randint(0, 500),
            "tags": rng.sample(["new", "sale", "eco", "gift"], rng.randint(0, 3)),
        }
        for number in range(1, 10001)
    ]
    (folder / "products.json").write_text(json.dumps(products, ensure_ascii=False), encoding="utf-8")
    word = lambda: rng.choice([str.lower, str.upper, str])(rng.choice(THINGS + MATERIALS))
    kinds = {
        "product": [f"/products/{rng.randint(1, 10000)}" for _ in range(10000)],
        "search": [f"/search?q={word()}&limit=20" for _ in range(1000)],
    }
    for kind, paths in kinds.items():
        (folder / kind).write_text("\n".join(paths) + "\n")
    checks = [f"/products/{number}" for number in [*range(1, 10001, 7), *range(10001, 10501), *ODD_IDS]]
    checks += [f"/search?q={word()}&limit={limit}" for limit in [*range(0, 120), *ODD_LIMITS]]
    checks += [f"/search{query}" for query in ODD_QUERIES]
    checks += ["/search?" + "".join(rng.choices(PIECES, k=rng.randint(1, 8))) for _ in range(3000)]
    return list(kinds), checks


def build(node):
    release = cargo_build(HERE / "server" / "rust") / "release"
    loader = cargo_build(HERE / "server" / "load") / "release" / "shop-load"
    return {"js": [node, str(SHOP["js"])], "rust": [str(release / "rust-vs-javascript-shop")]}, loader


def serve(program, folder, visit, threads=None):
    limit = dict.fromkeys(["TOKIO_WORKER_THREADS"], str(threads)) if threads else {}
    server = subprocess.Popen([*program, folder / "products.json", "127.0.0.1:0"], stdout=subprocess.PIPE, text=True, env={**os.environ, **limit})
    try:
        found = visit(server.stdout.readline().strip())
    finally:
        server.terminate()
        _, status, used = os.wait4(server.pid, 0)
        server.returncode = os.waitstatus_to_exitcode(status)
    memory = used.ru_maxrss if platform.system() == "Darwin" else used.ru_maxrss * 1024
    return found, used.ru_utime + used.ru_stime, memory


def ask(paths):
    def visit(address):
        connection = http.client.HTTPConnection(address, timeout=30)
        answers = []
        for path in paths:
            connection.request("GET", path)
            answer = connection.getresponse()
            answers.append((answer.status, answer.getheader("content-type"), answer.read()))
        return answers

    return visit


def load(program, paths, connections, requests):
    def visit(address):
        seconds, size = subprocess.check_output([program, address, paths, str(connections), str(requests)], text=True).split()
        return float(seconds), int(size)

    return visit


def main():
    options = argparse.ArgumentParser(description="The same web service in JavaScript and Rust: same answers, then CPU time and memory.")
    options.add_argument("--node", type=node_command, default="node")
    options.add_argument("--runs", type=int, default=5)
    options.add_argument("--requests", type=int, default=200000)
    options.add_argument("--connections", type=int, default=32)
    options.add_argument("--threads", type=int)
    options.add_argument("--save", type=Path)
    options = options.parse_args()
    programs, loader = build(options.node)

    with tempfile.TemporaryDirectory() as folder:
        folder = Path(folder)
        kinds, checks = make(folder)
        answers = {language: serve(program, folder, ask(checks))[0] for language, program in programs.items()}
        for path, *both in zip(checks, *answers.values()):
            if both[0] != both[1]:
                sys.exit(f"{path}: the answers differ\n{both[0]}\n{both[1]}")
        print(f"{len(checks)} requests, the same answers in both languages")

        start = {language: statistics.median(serve(program, folder, lambda _: None, options.threads)[1] for _ in range(options.runs)) for language, program in programs.items()}
        samples = {kind: {language: [] for language in programs} for kind in kinds}
        for _ in range(options.runs):
            for kind in kinds:
                sizes = set()
                for language, program in programs.items():
                    (seconds, size), cpu, memory = serve(program, folder, load(loader, folder / kind, options.connections, options.requests), options.threads)
                    sizes.add(size)
                    samples[kind][language].append(
                        {
                            "cpu_per_100000": (cpu - start[language]) * 100000 / options.requests,
                            "memory": memory,
                            "requests_a_second": options.requests / seconds,
                        }
                    )
                if len(sizes) > 1:
                    sys.exit(f"{kind}: the servers sent a different number of bytes")

    print(f"{'':10}{'CPU s per 100,000 requests':>30}{'peak memory':>26}{'requests a second':>24}")
    print(f"{'':10}" + "".join(f"{'js':>{width}}{'rust':>{width}}" for width in (15, 13, 12)))
    rows = {}
    for kind, found in samples.items():
        rows[kind] = {language: middle(runs) for language, runs in found.items()}
        print(
            f"{kind:10}"
            + "".join(f"{row['cpu_per_100000']:>15.2f}" for row in rows[kind].values())
            + "".join(f"{row['memory'] / 1e6:>10.1f} MB" for row in rows[kind].values())
            + "".join(f"{row['requests_a_second']:>12,.0f}" for row in rows[kind].values())
        )
    counted = {language: lines([SHOP[language]]) for language in LANGUAGES}
    print("lines without blank ones: " + ", ".join(f"{language} {count}" for language, count in counted.items()))
    if options.save:
        version = lambda *command: subprocess.check_output(command, text=True).splitlines()[0]
        about = {
            "date": time.strftime("%Y-%m-%d"),
            "node": version(options.node, "--version"),
            "rust": version("rustc", "--version"),
            "machine": f"{platform.system()} {platform.release()} {platform.machine()}, {os.cpu_count()} cores",
            "runs": options.runs,
            "requests": options.requests,
            "connections": options.connections,
            "threads": options.threads or os.cpu_count(),
            "checked": len(checks),
            "lines": counted,
        }
        options.save.parent.mkdir(parents=True, exist_ok=True)
        options.save.write_text(json.dumps({"about": about, "server": rows}, indent=1) + "\n")


if __name__ == "__main__":
    main()
