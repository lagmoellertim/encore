"""The driver itself, with a stand-in for Encore."""

import sys
from pathlib import Path

from encore import Encore

# What ALSA and JACK do: a message in pieces, with an answer in between
TALKS_INTO_ITS_ANSWERS = """
import json, sys
for line in sys.stdin:
    for out in (sys.stderr, sys.stdout):
        out.write("jack server is not running")
        out.flush()
    print("@encore " + json.dumps({"id": json.loads(line)["id"], "ok": "here"}), flush=True)
    print(" or cannot be started", file=sys.stderr, flush=True)
"""


def test_an_answer_in_the_middle_of_a_message_arrives(tmp_path: Path) -> None:
    program = tmp_path / "talks.py"
    program.write_text(TALKS_INTO_ITS_ANSWERS, encoding="utf-8")
    encore = Encore([sys.executable, str(program)], {"ENCORE_HEADLESS": "1"}, tmp_path, tmp_path)
    try:
        encore.start()
        for _ in range(20):
            assert encore.ask("screen", within=5) == "here"
        assert encore.quit() == 0
    finally:
        encore.stop()
    assert "jack server is not running" in encore.log


# What Flatpak does: something keeps the output open for a moment longer than Encore lives
LEAVES_ITS_OUTPUT_OPEN = """
import json, subprocess, sys, time
time.sleep(0.6)
for line in sys.stdin:
    print("@encore " + json.dumps({"id": json.loads(line)["id"], "ok": "here"}), flush=True)
subprocess.Popen([sys.executable, "-c", "import time; time.sleep(0.3)"], stdout=sys.stdout, stderr=sys.stderr)
"""


def test_the_end_of_the_one_before_is_not_the_end_of_the_new_one(tmp_path: Path) -> None:
    program = tmp_path / "lingers.py"
    program.write_text(LEAVES_ITS_OUTPUT_OPEN, encoding="utf-8")
    encore = Encore([sys.executable, str(program)], {"ENCORE_HEADLESS": "1"}, tmp_path, tmp_path)
    try:
        encore.start()
        encore.restart()
        assert encore.ask("screen", within=5) == "here"
        assert encore.quit() == 0
    finally:
        encore.stop()
