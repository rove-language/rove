#!/usr/bin/env python3
"""Time the loop that coding goes round in: change a line, check, run the tests.

The same small program, with the same five tests, in five languages. Each
round changes a message in the program and its test, so nothing can be
answered from an earlier round. Then one number is broken on purpose, to see
how much each language's tools say about it.

    python3 loop.py

See README.md for what it needs.
"""
import os
import re
import shutil
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROUNDS = 7

# folder, files with the program first, commands
LANGUAGES = {
    "Rove": ("rove", ["cart.rv"], ["rove check", "rove test"]),
    "Rust": ("rust", ["src/lib.rs"], ["cargo test -q"]),
    "Go": ("go", ["cart.go", "cart_test.go"], ["go vet ./...", "go test ./..."]),
    "Python": ("py", ["cart.py", "test_cart.py"], ["mypy cart.py test_cart.py", "pytest -q"]),
    "TypeScript": ("ts", ["cart.ts", "cart.test.ts"], ["node_modules/.bin/tsc", "node_modules/.bin/vitest run"]),
}


def run(commands, folder):
    """How long they took, what they said, and whether the last went well."""
    start, said = time.perf_counter(), ""
    for command in commands:
        done = subprocess.run(command.split(), cwd=folder, capture_output=True, text=True,
                              env={**os.environ, "NO_COLOR": "1"})
        said += done.stdout + done.stderr
    return time.perf_counter() - start, said, done.returncode == 0


def tokens(text):
    count = 'const t = require("gpt-tokenizer/encoding/o200k_base");' \
            'console.log(t.encode(require("fs").readFileSync(0, "utf8")).length)'
    return int(subprocess.run(["node", "-e", count], cwd=HERE, input=text, text=True,
                              capture_output=True, check=True).stdout)


def change(paths, pattern, new):
    for path in paths:
        path.write_text(re.sub(pattern, new, path.read_text()))


def measure(name):
    folder, files, commands = LANGUAGES[name]
    with tempfile.TemporaryDirectory() as temporary:
        here = Path(temporary) / folder
        shutil.copytree(HERE / folder, here, symlinks=True)
        paths = [here / file for file in files]
        program = sum(tokens(path.read_text()) for path in paths)
        run(commands, here)  # the first time, everything is built
        times = []
        for _ in range(ROUNDS):
            # Python only notices a change that's a second newer.
            time.sleep(1.1 if name == "Python" else 0)
            change(paths, r"a discount (v\d+ )?is from", f"a discount v{time.time_ns()} is from")
            seconds, passing, good = run(commands, here)
            if not good:
                raise SystemExit(f"{name}: the tests should pass\n{passing}")
            times.append(seconds)
        time.sleep(1.1 if name == "Python" else 0)
        change(paths[:1], r"100((?:\.0)?(?: - |-)percent)", r"90\1")
        _, failing, good = run(commands, here)
        if good:
            raise SystemExit(f"{name}: a test should fail")
    return statistics.median(times), program, tokens(passing), tokens(failing)


print(f"{'':12}{'change to result':>18}{'program':>10}{'passing':>10}{'failing':>10}   (words in tokens)")
for language in LANGUAGES:
    seconds, *counts = measure(language)
    print(f"{language:12}{seconds * 1000:15.0f} ms" + "".join(f"{n:10}" for n in counts), flush=True)
