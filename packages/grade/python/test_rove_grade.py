# Run with: python3 -I python/test_rove_grade.py   (after building examples/serve/sums)
import os, shutil, subprocess, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rove_grade import Grader, GraderStopped

SUMS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "examples", "serve", "sums")


def test_scores_come_back_in_order():
    with Grader(SUMS, workers=3) as g:
        rows = [{"right": i, "answer": str(i if i % 3 else i + 1)} for i in range(1000)]
        assert g.score(rows) == [0.0 if i % 3 == 0 else 1.0 for i in range(1000)]
        assert g.score([]) == []


def test_wrong_shapes_and_cheats_score_nothing():
    with Grader(SUMS, workers=1) as g:
        assert g.score([{"right": 7, "answer": "7 or 8"}, {"right": 7, "answer": "nan"},
                        {"right": 7, "answer": "__import__('os').system('touch x')"},
                        {"right": 7, "answer": "7\n"}]) == [0, 0, 0, 1]


def test_a_bug_in_the_scorer_stops_the_run_with_its_report():
    with Grader(SUMS, workers=1) as g:
        try:
            g.score([{"answer": "7"}])
        except GraderStopped as e:
            assert "no key \"right\"" in str(e)
        else:
            raise AssertionError("no error")
        assert g.score([{"right": 2, "answer": "2"}]) == [1]


def test_trl_reward_function():
    with Grader(SUMS) as g:
        got = g.reward(
            completions=[[{"role": "assistant", "content": "5"}], [{"role": "assistant", "content": "6"}]],
            prompts=["What is 2 + 3?", "What is 2 + 3?"], right=[5, 5], trainer_state=object())
        assert got == [1, 0]
        assert g.__name__ == "rove_sums"


def test_long_answers_do_not_stall():
    with Grader(SUMS, workers=2) as g:
        rows = [{"right": 1, "answer": "x " * 20000 + "\n1"} for _ in range(200)]
        assert g.score(rows) == [1] * 200


def test_a_column_called_answer_is_refused():
    with Grader(SUMS) as g:
        try:
            g.reward(completions=["5", "999"], answer=["72", "72"])
        except ValueError as e:
            assert "column called \"answer\"" in str(e)
        else:
            raise AssertionError("no error")


def test_half_an_emoji_does_not_hang():
    with Grader(SUMS, workers=1) as g:
        assert g.score([{"right": 7, "answer": "half: \ud83d"}, {"right": 7, "answer": "7"}]) == [0, 1]


def test_what_cannot_be_sent_is_an_error():
    with Grader(SUMS, workers=1) as g:
        try:
            g.score([{"right": float("nan"), "answer": "7"}])
        except ValueError:
            pass
        else:
            raise AssertionError("no error")
        assert g.score([{"right": 7, "answer": "7"}]) == [1]


def test_a_print_in_the_scorer_is_not_a_score():
    rove = shutil.which("rove")
    if not rove:
        return  # it has to be built first
    with tempfile.TemporaryDirectory() as folder:
        package = os.path.join(folder, "rove_packages", "grade")
        os.makedirs(package)
        for name in ("grade.rv", "grade_files.h"):
            shutil.copy(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", name), package)
        with open(os.path.join(folder, "chatty.rv"), "w") as f:
            f.write("use grade\nfn score(row, answer):\n    print(1)\n    return answer == row[\"right\"]\ngrade.serve(score)\n")
        subprocess.run([rove, "build", "chatty.rv"], cwd=folder, check=True, stdout=subprocess.DEVNULL)
        with Grader(os.path.join(folder, "chatty"), workers=1) as g:
            assert g.score([{"right": "7", "answer": "6"}, {"right": "7", "answer": "7"}]) == [0, 1]
            assert g.score([{"right": "7", "answer": "6"}]) == [0]


if __name__ == "__main__":
    for name, test in list(globals().items()):
        if name.startswith("test_"):
            start = time.time()
            test()
            print(f"  ok      {name[5:].replace('_', ' ')} ({time.time() - start:.2f} s)")
