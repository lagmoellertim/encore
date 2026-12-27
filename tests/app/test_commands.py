"""Every way to drive Encore: keys, gamepad, mouse, and what no hand does."""

from pathlib import Path

import pytest

from encore import Encore, Refused


@pytest.mark.songs("Alpha", "Beta")
def test_keys_and_typing(encore: Encore):
    encore.until("three songs", lambda: len(encore.songs()) == 3)
    assert [s["title"] for s in encore.songs(limit=2)] == ["Alpha", "Beta"]
    encore.press("Enter")
    encore.on("library")
    first = encore.until("focused song", encore.focused)
    encore.press("ArrowRight")
    encore.until("next song", lambda: encore.focused() not in (None, first))
    encore.press("/", "two no")
    encore.says("two no")


def test_gamepad(encore: Encore):
    encore.press("Enter")
    encore.on("library")
    encore.pad("east")
    encore.on("main-menu")


@pytest.mark.songs("Alpha", "Beta")
def test_trackpad(encore: Encore):
    encore.until("three songs", lambda: len(encore.songs()) == 3)
    encore.press("Enter")
    encore.on("library")
    first = encore.until("focused song", encore.focused)
    # Further than there are songs: it stops at the end of the row
    encore.swipe(dx=5)
    last = encore.focused()
    assert last not in (None, first)
    encore.thumb((0.9, -0.9))
    assert encore.focused() == last
    encore.thumb(None)
    encore.pad("touchpad_click")
    encore.on("get-ready")


def test_mouse(encore: Encore):
    with pytest.raises(Refused):
        encore.ask("click", text="Not on this screen")
    encore.click("Settings")
    encore.on("settings")
    assert encore.ask("move", x=400, y=300) == {"x": 400, "y": 300}
    encore.ask("wheel", x=400, y=300, down=100)
    assert any(p["key"] and p["visible"][2] > 0 for p in encore.ask("parts")["parts"])


@pytest.mark.debug_build  # a real window gets what its screen has room for
def test_resize(encore: Encore):
    assert encore.ask("resize", width=1600, height=900) == {"width": 1600, "height": 900}
    assert encore.ask("screen")["size"] == {"width": 1600, "height": 900}


def test_notes_and_a_lost_output(encore: Encore):
    # A slow sound system tells after the start
    encore.until("fake mic", lambda: any(d["id"] == "fake:1" for d in encore.ask("devices")))
    encore.ask("pitch", mic=1, midi=69)
    encore.ask("output_loss", lost=True)
    encore.ask("output_loss", lost=False)
    assert encore.ask("state")["library_song_count"] == 1


@pytest.mark.debug_build
def test_recording_the_output(encore: Encore):
    assert Path(encore.ask("record_output", seconds=1)).is_file()


@pytest.mark.debug_build
def test_the_made_up_source(encore: Encore):
    def ready() -> bool:
        plugins = encore.ask("state")["plugins"]
        return any(p["id"] == "fake-source" and (p.get("readiness") or {}).get("ready") for p in plugins)

    encore.until("made-up source", ready)


def test_quitting_from_the_menu_ends_its_work_and_leaves_a_log(encore: Encore):
    assert encore.process
    encore.ask("click", selector="mm_btn_3")
    assert encore.process.wait(10 * encore.patience) == 0
    log = (encore.work / "data" / "logs" / "encore.log").read_text(encoding="utf-8")
    assert "vocal splitting and plugins have ended" in log
