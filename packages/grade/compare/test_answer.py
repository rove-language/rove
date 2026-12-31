import json
import pytest


def test_answer():
    with open("answer.json") as f:
        found = json.load(f)
    assert found["answer"] == pytest.approx(0.75)
