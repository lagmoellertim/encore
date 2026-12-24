"""An evening with Encore, on whatever build it is.

Not covered: real microphones and gamepads, how it sounds, splitting vocals with a real model.
"""

import re
import subprocess
import time

from encore import WINDOWS, Encore


def add_the_mic(encore: Encore) -> None:
    encore.click("Settings")
    encore.on("settings")
    encore.click("Mics")
    encore.click(key="set_row_0")  # Add a mic
    encore.says("Fake mic")
    encore.click(key="input_1")
    encore.click("Add mic")
    encore.says("Mic 1")


def test_it_starts_and_shows_its_menu(encore: Encore):
    picture = encore.picture("menu")
    assert len(picture.resize((40, 40)).getcolors(1600) or []) > 5, "the picture is empty"
    if WINDOWS and encore.env["ENCORE_HEADLESS"] == "0":
        titles = subprocess.check_output(
            ["powershell", "-NoProfile", "-Command", "(Get-Process encore).MainWindowTitle"], text=True
        )
        assert "Encore" in titles.splitlines()


def test_it_brings_its_version_and_programs(encore: Encore, tested):
    has = encore.ask("tools")
    if tested.version:
        assert has["version"] == tested.version
    if tested.released:
        assert has["ffmpeg"]["own"] and has["ffmpeg"]["says"].startswith("ffmpeg version")
        assert has["uv"]["own"] and has["uv"]["says"].startswith("uv ")


def test_mics_and_settings_are_kept(encore: Encore):
    add_the_mic(encore)
    encore.click("Gameplay")
    encore.says("Line rating messages\nOn")
    encore.click(key="set_row_1")
    encore.says("Line rating messages\nOff")
    encore.picture("settings")

    encore.restart()
    encore.on("main-menu")
    encore.click("Settings")
    encore.click("Mics")
    encore.says("Mic 1")
    encore.click("Gameplay")
    encore.says("Line rating messages\nOff")


def test_a_song_is_sung_and_scored(encore: Encore):
    assert len(encore.songs(shelf="never_sung")) == 1
    add_the_mic(encore)
    encore.back_to_the_menu()
    encore.click("Sing")
    encore.on("library")
    encore.says("Two Notes")
    encore.picture("library")
    encore.press("Enter")
    encore.on("get-ready")
    encore.press("m")
    encore.on("sing", 30)
    began = time.monotonic()

    def the_video_shows() -> bool:
        """It is red on the left and blue on the right."""
        picture = encore.picture(f"sing-{time.monotonic() - began:04.1f}s")
        middle = picture.height // 2
        (red, _, not_blue), (not_red, _, blue) = (
            picture.getpixel((int(picture.width * x), middle)) for x in (0.1, 0.9)
        )
        return red > not_blue + 20 and blue > not_red + 20

    encore.until("video", the_video_shows, 8)
    encore.on("results", 40)
    encore.until("counted score", lambda: "\nSkip\n" not in encore.text, 30)
    encore.picture("results")
    numbers = [int(n.replace(",", "")) for n in re.findall(r"^\d{1,3}(?:,\d{3})*$", encore.text, re.MULTILINE)]
    assert 7000 <= max(numbers) <= 10_000, encore.text

    encore.restart()
    assert encore.songs(shelf="never_sung") == []
