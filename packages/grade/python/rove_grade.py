"""Use a scorer written in Rove from Python, for example as a reward in a
training run.

    from rove_grade import Grader

    grader = Grader("./sums")              # a program built from grade.serve
    grader.score([{"right": 7, "answer": "7"}])   # [1]

    # As a reward function for TRL's GRPOTrainer: every column of the
    # dataset goes to the scorer with the answer.
    trainer = GRPOTrainer(..., reward_funcs=[grader.reward])

The scorer runs in programs of its own, so nothing in an answer can reach
the training process, and a bug in the scorer stops the run with the
scorer's own report instead of handing out zeros. One file, no packages
beyond Python's own. Copyright 2026 The Rove Project Developers. Licensed
under the Apache License 2.0.
"""

import collections
import json
import os
import subprocess
import threading

__all__ = ["Grader", "GraderStopped"]


class GraderStopped(RuntimeError):
    """The scorer ended. The message is what it said about why."""


class _Worker:
    def __init__(self, command):
        self.process = subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, text=True, encoding="utf-8", bufsize=1)
        self.said = collections.deque(maxlen=40)
        threading.Thread(target=self._listen, daemon=True).start()

    def _listen(self):
        for line in self.process.stderr:
            self.said.append(line.rstrip("\n"))

    def alive(self):
        return self.process.poll() is None

    def score(self, lines):
        failed = []

        def write():
            try:
                self.process.stdin.write("".join(lines))
                self.process.stdin.flush()
            except (BrokenPipeError, OSError):
                pass  # it ended; its errors say why
            except Exception as e:
                # Half a line went out, so nothing more can come back.
                failed.append(e)
                self.process.kill()

        writer = threading.Thread(target=write, daemon=True)
        writer.start()
        scores = []
        for _ in lines:
            out = self.process.stdout.readline()
            if not out:
                break
            out = out.strip()
            scores.append(None if out == "null" else float(out))
        writer.join()
        if failed:
            raise failed[0]
        if len(scores) < len(lines):
            self.process.wait(timeout=5)
            raise GraderStopped("\n".join(self.said) or "the scorer ended without saying why")
        return scores

    def close(self):
        if self.alive():
            self.process.stdin.close()
            try:
                self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.kill()


class Grader:
    """Scorers that stay running. `command` is a built program, like
    "./sums", or a list like ["rove", "run", "sums.rv"]. `workers` is how
    many run side by side: one per processor by default."""

    def __init__(self, command, workers=None):
        self.command = [command] if isinstance(command, str) else list(command)
        self.workers = [None] * (workers or os.cpu_count() or 1)
        self.__name__ = "rove_" + os.path.basename(self.command[-1]).split(".")[0]
        self._lock = threading.Lock()

    def _worker(self, i):
        worker = self.workers[i]
        if worker is None or not worker.alive():
            worker = self.workers[i] = _Worker(self.command)
        return worker

    def score(self, rows):
        """A score for each row, from 0 to 1, in order. A row is a dict with
        an "answer" (text) and whatever else the scorer reads. None means the
        scorer couldn't read that row, and says why on its errors."""
        lines = []
        for row in rows:
            if not isinstance(row.get("answer"), str):
                raise TypeError("each row needs an \"answer\" that is text")
            line = json.dumps(row, ensure_ascii=False, allow_nan=False) + "\n"
            # An answer cut off in the middle of an emoji holds half of one,
            # which isn't text: it becomes a ?.
            lines.append(line.encode("utf-8", "replace").decode("utf-8"))
        if not lines:
            return []
        with self._lock:
            count = min(len(self.workers), max(1, len(lines) // 64))
            parts = [lines[i::count] for i in range(count)]
            results = [None] * count
            problems = []

            def run(i):
                try:
                    results[i] = self._worker(i).score(parts[i])
                except Exception as e:
                    problems.append(e)

            threads = [threading.Thread(target=run, args=(i,)) for i in range(count)]
            for t in threads:
                t.start()
            for t in threads:
                t.join()
            if problems:
                raise problems[0]
        scores = [None] * len(lines)
        for i in range(count):
            scores[i::count] = results[i]
        return scores

    def reward(self, completions, **columns):
        """A reward function for TRL: the answer is the completion's text
        (the last message's, in a conversation), and every column of the
        dataset that is plain data goes along with it. The scorer calls the
        completion "answer", so a column can't have that name too."""
        if "answer" in columns:
            raise ValueError(
                "the dataset has a column called \"answer\", and that's what the scorer calls the "
                "completion. Give the column another name: dataset.rename_column(\"answer\", \"right\")")
        rows = []
        for i, completion in enumerate(completions):
            if isinstance(completion, list):
                completion = completion[-1]["content"] if completion else ""
            row = {}
            for name, values in columns.items():
                if isinstance(values, list) and len(values) == len(completions) and _plain(values[i]):
                    row[name] = values[i]
            row["answer"] = completion
            rows.append(row)
        return self.score(rows)

    def close(self):
        for worker in self.workers:
            if worker is not None:
                worker.close()
        self.workers = [None] * len(self.workers)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


def _plain(value):
    try:
        json.dumps(value, allow_nan=False)
        return True
    except (TypeError, ValueError):
        return False
