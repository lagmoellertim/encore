Encore - Party Karaoke for TV
=============================

Quick start:
  ./encore

Notes:
  - FFmpeg is bundled next to the executable and is detected automatically.
  - uv (for plugins written in Python) is bundled next to the executable too.
  - libwebgpu_dawn.so lets vocal splitting use the graphics card; keep it next to
    the executable. Its licence and ONNX Runtime's are in licenses/.
  - Encore draws with Vulkan, so the graphics card needs a Vulkan driver, and it
    needs ALSA (libasound2). Sound goes through PipeWire (libpipewire-0.3) when it
    is installed.
  - To add Encore to your app menu, copy de.lagmoellertim.encore.desktop to
    ~/.local/share/applications/ (set Exec= to the full path of ./encore)
    and icon.png to ~/.local/share/icons/hicolor/512x512/apps/de.lagmoellertim.encore.png.
