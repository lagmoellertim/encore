"""What must not be possible with an Encore that people get."""

import os
import subprocess
import threading
import time
from pathlib import Path

import pytest

from encore import WINDOWS, Encore, Refused, end

pytestmark = pytest.mark.released
PIPES = "\\\\.\\pipe\\"


@pytest.mark.parametrize("command", ["record_voice", "record_output"])
def test_nobody_records_through_the_driver(encore: Encore, command: str):
    with pytest.raises(Refused, match="unknown variant"):
        encore.ask(command, seconds=1)


def test_nobody_drives_it_without_the_option(tested, work: Path):
    """Started as people start it, with everything a curious program could try."""

    def address(name: str) -> str:
        return f"{PIPES}encore-test-{os.getpid()}-{name}" if WINDOWS else str(work / name)

    by_option, by_variable, data, home = address("option"), address("variable"), work / "never", work / "home"
    home.mkdir()
    env = {**os.environ, "ENCORE_MUTE": "1", "RUNE_INSPECT_SOCKET": by_variable, "ENCORE_DATA_DIR": str(data)}
    if not os.environ.get("CI"):
        env["HOME"] = str(home)  # not the songs of whoever runs this
    process = subprocess.Popen(
        [*tested.command, "--inspect-socket", by_option],
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        start_new_session=not WINDOWS,
    )
    said: list[bytes] = []
    assert process.stdin and process.stdout
    threading.Thread(target=lambda: said.extend(process.stdout), daemon=True).start()
    try:
        for seconds in (6, 3):
            time.sleep(seconds * tested.patience)
            assert process.poll() is None, "it ended by itself"
            process.stdin.write(b'{"id": 1, "cmd": "screen"}\n')
            process.stdin.flush()
        time.sleep(1)
        assert not [line for line in said if b"@encore" in line], "it answered"
        # Looking for a pipe by its name would open it
        there = [PIPES + name for name in os.listdir(PIPES)] if WINDOWS else [str(p) for p in work.iterdir()]
        assert by_option not in there and by_variable not in there, "it listens"
        assert not data.exists(), "a variable told it where its data is"
    finally:
        end(process)
