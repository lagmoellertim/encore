"""Which Encore is tested, and what it finds: songs, a singer and a folder of its own for each test.

just test-app                                    this checkout's debug build, without a window
just test-app --encore <program>                 a finished Encore, in its window
    --encore-arg=<argument>                      what the program needs, such as --encore-arg=-x86_64 (repeat it)
    --expect-version <version>                   the version it has to be
    --work <folder>                              where songs and data go; a sandbox has to see it
    --out <folder>                               where pictures and logs go
    --windowless                                 don't open its window
    --slow                                       wait longer: a translated program, no graphics card
"""

import os
import shutil
import subprocess
import tempfile
import wave
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from pathlib import Path

import pytest

from encore import WINDOWS, Encore, Refused

HERE = Path(__file__).parent
ROOT = HERE.parent.parent
# A4 from 0.5 s, C4 from 1.5 s: the song, and a perfect singer
RECORDING = ROOT / "crates/encore-audio/tests/fixtures/synthesized_test.wav"
CHART = "#TITLE:{title}\n#ARTIST:Encore Stars\n#MP3:audio.wav\n#VIDEO:video.mp4\n#BPM:120\n#GAP:500\n" + (
    ": 0 8 21 NoteA\n- 8\n* 8 8 12 NoteC\nE\n"
)


def pytest_addoption(parser: pytest.Parser) -> None:
    group = parser.getgroup("encore")
    group.addoption("--encore", help="a finished Encore (default: build this checkout's debug build)")
    group.addoption("--encore-arg", action="append", default=[], help="an argument the program needs")
    group.addoption("--expect-version", help="the version it has to be")
    group.addoption("--work", type=Path, help="where songs and data go")
    group.addoption("--out", type=Path, default=ROOT / "target/test-app", help="where pictures and logs go")
    group.addoption("--windowless", action="store_true", help="don't open its window")
    group.addoption("--slow", action="store_true", help="wait longer")


@dataclass
class Tested:
    command: list[str]
    released: bool
    windowless: bool
    version: str | None
    patience: float


@pytest.fixture(scope="session")
def tested(request: pytest.FixtureRequest) -> Tested:
    option = request.config.getoption
    patience = 4 if option("--slow") else 1
    if program := option("--encore"):
        return Tested(
            [program, *option("--encore-arg")], True, option("--windowless"), option("--expect-version"), patience
        )
    subprocess.run(["node", "scripts/onnxruntime.ts"], cwd=ROOT, check=True)
    packages = ["-p", "encore-rune", "-p", "encore-fake-source-plugin"]
    subprocess.run(
        ["cargo", "build", *packages, "--bins", "--features", "encore-rune/fake-model"], cwd=ROOT, check=True
    )
    program = ROOT / "target/debug" / ("encore.exe" if WINDOWS else "encore")
    return Tested([str(program)], False, True, option("--expect-version"), patience)


@pytest.fixture(autouse=True)
def only_for(request: pytest.FixtureRequest, tested: Tested) -> None:
    if request.node.get_closest_marker("released") and not tested.released:
        pytest.skip("only a finished Encore has to be like this")
    if request.node.get_closest_marker("debug_build") and tested.released:
        pytest.skip("only in debug builds")


def pytest_configure(config: pytest.Config) -> None:
    config.addinivalue_line("markers", "songs(*titles): songs besides Two Notes")
    config.addinivalue_line("markers", "released: for finished builds only")
    config.addinivalue_line("markers", "debug_build: for debug builds only")


@pytest.fixture
def work(request: pytest.FixtureRequest) -> Iterator[Path]:
    folder = Path(tempfile.mkdtemp(prefix="encore-test-", dir=request.config.getoption("--work"))).resolve()
    yield folder
    shutil.rmtree(folder, ignore_errors=True)


@pytest.fixture
def out(request: pytest.FixtureRequest) -> Path:
    folder = (request.config.getoption("--out") / request.node.name).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def copy_recording(to: Path, silence: int) -> None:
    """With seconds of silence at the end."""
    with wave.open(str(RECORDING)) as recording, wave.open(str(to), "wb") as copy:
        copy.setparams(recording.getparams())
        copy.writeframes(recording.readframes(recording.getnframes()))
        copy.writeframes(
            bytes(silence * recording.getframerate() * recording.getsampwidth() * recording.getnchannels())
        )


@pytest.fixture
def add_song(tested: Tested, work: Path) -> Callable[[str], None]:
    def add(title: str) -> None:
        folder = work / "songs" / f"Encore Stars - {title}"
        folder.mkdir(parents=True)
        # One picture can take 12 s without a graphics card, and the song has to last longer than that
        copy_recording(folder / "audio.wav", 25 if tested.patience > 1 else 0)
        shutil.copy(HERE / "fixtures/red-blue.mp4", folder / "video.mp4")
        # The same notes and words would be the same song
        words = CHART.format(title=title).replace("NoteA", title.replace(" ", ""))
        (folder / "song.txt").write_text(words, encoding="utf-8")

    return add


@pytest.fixture
def encore(tested: Tested, work: Path, out: Path, add_song: Callable[[str], None], request: pytest.FixtureRequest):
    """An Encore on its main menu, with the song `Two Notes`, a singer to plug in and nothing else."""
    songs = request.node.get_closest_marker("songs")
    for title in ["Two Notes", *(songs.args if songs else [])]:
        add_song(title)
    shutil.copy(RECORDING, work / "singer.wav")
    env = {
        "ENCORE_HEADLESS": "1" if tested.windowless else "0",
        "ENCORE_MUTE": "1",
        "ENCORE_LIBRARY_DIR": str(work / "songs"),
        "ENCORE_DATA_DIR": str(work / "data"),
        "ENCORE_FAKE_MICS": str(work / "singer.wav"),
    }
    if not tested.released:
        env["ENCORE_FAKE_SOURCES"] = "1"
    app = Encore(tested.command, env, work, out, tested.patience)
    try:
        app.start()
        app.on("main-menu")
        app.until("song", app.songs)
        yield app
        assert app.errors() == []
        if app.process and app.process.poll() is None:
            assert app.quit() == 0
    finally:
        failed = getattr(request.node, "failed", False)
        if failed and app.process and app.process.poll() is None:
            try:
                app.picture("failed")
            except (AssertionError, Refused, OSError) as e:  # the test's own failure is what matters
                app.log.append(f"no picture: {e}")
        app.stop()
        (out / "encore.log").write_text("\n".join(app.log) + "\n", encoding="utf-8")
        if failed:
            print("\n".join(["The end of Encore's log:", *app.log[-30:]]))


@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(item: pytest.Item, call: pytest.CallInfo[None]):
    report = yield
    if report.failed:
        item.failed = True  # type: ignore[attr-defined]
        if os.environ.get("GITHUB_ACTIONS") and call.excinfo:
            print(
                f"\n::error title={item.name}::{str(call.excinfo.value).splitlines()[0] if str(call.excinfo.value) else call.excinfo.typename}"
            )
    return report
