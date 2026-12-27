"""Starts an Encore and drives it over `--test-driver`: lines of JSON on its stdin and stdout.

`apps/desktop/src/driver.rs` has the commands. What a person sees and does is the same for a debug build, an installed
release, an AppImage or a Flatpak.
"""

import contextlib
import json
import os
import queue
import re
import shutil
import signal
import subprocess
import threading
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

from PIL import Image

WINDOWS = os.name == "nt"


class Refused(Exception):
    """Encore answered a command with an error."""


class Encore:
    """`patience` stretches every wait, for slow computers."""

    def __init__(self, command: list[str], env: dict[str, str], work: Path, out: Path, patience: float = 1):
        self.command, self.env, self.work, self.out, self.patience = command, env, work, out, patience
        self.log: list[str] = []
        self.process: subprocess.Popen[str] | None = None
        self._answers: dict[int, queue.Queue[dict[str, Any]]] = {}
        self._last_id = 0

    # Starting and quitting

    def start(self) -> "Encore":
        # Its own: the output of the one before can end later than its process
        self._answers = {}
        self.process = subprocess.Popen(
            [*self.command, "--test-driver"],
            env={**os.environ, **self.env},
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            encoding="utf-8",
            errors="replace",
            bufsize=1,
            start_new_session=not WINDOWS,
        )
        # Each on its own: sound drivers write a line in pieces, and an answer in the middle of one would be lost
        threading.Thread(target=self._read_answers, args=[self.process, self._answers], daemon=True).start()
        threading.Thread(target=self._read_messages, args=[self.process], daemon=True).start()
        self.ask("screen", within=60)
        if self.env.get("ENCORE_HEADLESS") != "1":
            try:
                # macOS doesn't draw a window that others cover
                self.ask("front")
            except Refused as e:
                self.log.append(f"not put to the front: {e}")
        return self

    def _read_answers(self, process: subprocess.Popen[str], questions: dict[int, queue.Queue[dict[str, Any]]]) -> None:
        assert process.stdout
        for line in process.stdout:
            # Libraries write here too, and not always to the end of the line
            message, answers, text = line.partition("@encore ")
            if message.strip():
                self.log.append(message.rstrip())
            if answers:
                answer = json.loads(text)
                if waiting := questions.pop(answer["id"], None):
                    waiting.put(answer)
        for waiting in list(questions.values()):
            waiting.put({"error": "Encore ended"})

    def _read_messages(self, process: subprocess.Popen[str]) -> None:
        assert process.stderr
        for line in process.stderr:
            self.log.append(line.rstrip())

    def quit(self) -> int:
        """Encore ends when the program that drives it lets go of its stdin."""
        assert self.process and self.process.stdin
        self.process.stdin.close()
        return self.process.wait(10 * self.patience)

    def restart(self) -> None:
        assert self.quit() == 0
        self.start()

    def stop(self) -> None:
        if self.process:
            end(self.process)

    # Commands

    def ask(self, cmd: str, /, within: float = 30, **args: Any) -> Any:
        assert self.process and self.process.stdin
        self._last_id += 1
        number = self._last_id
        answers: queue.Queue[dict[str, Any]] = queue.Queue()
        self._answers[number] = answers
        try:
            self.process.stdin.write(
                json.dumps({"id": number, "cmd": cmd, "args": args} if args else {"id": number, "cmd": cmd}) + "\n"
            )
            self.process.stdin.flush()
            answer = answers.get(timeout=within * self.patience)
        except (OSError, queue.Empty) as e:
            self._save_stacks()
            raise AssertionError(f"Encore didn't answer {cmd!r} (exit code {self.process.poll()})") from e
        if "error" in answer:
            raise Refused(answer["error"])
        return answer["ok"]

    def _save_stacks(self) -> None:
        """What every thread of an Encore that doesn't answer is doing, where gdb is there to ask."""
        if not shutil.which("gdb"):
            return
        pids = subprocess.run(["pgrep", "-x", "encore"], capture_output=True, text=True, check=False)
        with (self.out / "stacks.txt").open("w") as file:
            for pid in pids.stdout.split():
                ask = ["-ex", "set print frame-arguments none", "-ex", "thread apply all bt 40"]
                subprocess.run(
                    ["sudo", "-n", "gdb", "-batch", "-p", pid, *ask], stdout=file, stderr=file, timeout=300, check=False
                )

    def until[T](self, what: str, check: Callable[[], T], seconds: float = 15) -> T:
        """Waits until `check` returns something, and returns it."""
        end_ = time.monotonic() + seconds * self.patience
        while True:
            if found := check():
                return found
            if time.monotonic() > end_:
                screen = self.ask("screen")
                with contextlib.suppress(Refused):
                    self.picture("failed")
                raise AssertionError(f"no {what} on the screen {screen['screen']}, which says:\n{screen['text']}")
            time.sleep(0.1)

    # What a person does

    def press(self, *keys: str) -> None:
        """Keys such as `Enter` or `Control+f`; other words are typed."""
        for key in keys:
            self.ask("press", key=key)
            time.sleep(0.05)
        self.settle()

    def pad(self, button: str) -> None:
        self.ask("pad", button=button)
        self.settle()

    def swipe(self, dx: int = 0, dy: int = 0) -> None:
        """Steps of a swipe on a gamepad's trackpad, to the right and down."""
        self.ask("swipe", dx=dx, dy=dy)
        self.settle()

    def thumb(self, at: tuple[float, float] | None) -> None:
        """Rests a thumb on a gamepad's trackpad, so far (-1 to 1) toward the next step, or lifts it."""
        self.ask("thumb", at=at)
        self.settle()

    def click(self, text: str | None = None, key: str | None = None) -> None:
        """Clicks what says `text`, or the part with this key, as soon as it is there."""
        target = {"text": text} if text else {"selector": key}

        why = ""

        def clicked() -> bool:
            nonlocal why
            try:
                self.ask("click", **target)
                return True
            except Refused as e:
                why = str(e)
                return False

        try:
            self.until("click", clicked)
        except AssertionError as e:
            raise AssertionError(f"can't click {text or key!r}: {why}") from e
        self.settle()

    def settle(self) -> None:
        """Waits until nothing moves, but not for long: some screens never rest."""
        time.sleep(0.3)
        for _ in range(30):
            if not self.ask("screen")["moving"]:
                break
            time.sleep(0.05)

    def back_to_the_menu(self) -> None:
        for _ in range(5):
            if self.screen == "main-menu":
                return
            self.press("Escape")
        self.on("main-menu")

    # What a person sees

    @property
    def screen(self) -> str:
        return self.ask("screen")["screen"]

    @property
    def text(self) -> str:
        return self.ask("screen")["text"]

    def focused(self) -> str | None:
        """What the focus ring is around says."""
        focused = self.ask("screen")["focused"]
        return focused and focused["text"]

    def on(self, screen: str, seconds: float = 15) -> None:
        self.until(f"screen {screen!r}", lambda: self.screen == screen, seconds)

    def says(self, text: str, seconds: float = 15) -> None:
        self.until(repr(text), lambda: text in self.text, seconds)

    def picture(self, name: str) -> Image.Image:
        # In the work folder first: a sandbox can't write anywhere else
        inside = self.work / f"{name}.png"
        self.ask("picture", file=str(inside))
        with Image.open(inside) as file:
            image = file.convert("RGB")
        inside.unlink()
        image.save(self.out / f"{name}.png")
        return image

    def songs(self, **query: Any) -> list[dict[str, Any]]:
        return self.ask("library", **{"limit": 1000, **query})

    def errors(self) -> list[str]:
        return [line for line in self.log if re.search(r"(^|\s)ERROR\s", line)]


def end(process: subprocess.Popen[Any]) -> None:
    """Ends a program with everything it started: an AppImage and a Flatpak are more than one process."""
    if process.poll() is not None:
        return
    if WINDOWS:
        process.kill()
    else:
        os.killpg(process.pid, signal.SIGTERM)
    try:
        process.wait(5)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL) if not WINDOWS else None
        process.wait(5)
