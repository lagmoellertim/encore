# dmgbuild settings for the universal Encore DMG (see make-universal-dmg.sh).
# Mirrors bundle.macOS.dmg in tauri.conf.json so every DMG looks the same.
# Passed in with `-D app=<path to Encore.app> -D background=<path to background.tiff>`.
import os

app = defines["app"]  # noqa: F821 (provided by dmgbuild)

format = "UDZO"
filesystem = "HFS+"
files = [app]
symlinks = {"Applications": "/Applications"}
background = defines["background"]  # noqa: F821
window_rect = ((200, 120), (547, 373))  # height = 343 content + ~30 title bar
icon_size = 104
text_size = 13
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
default_view = "icon-view"
arrange_by = None
icon_locations = {
    os.path.basename(app): (150, 134),
    "Applications": (397, 134),
}
