# Third-Party Notices

Encore is licensed under the MIT License (see [LICENSE](LICENSE)). This file lists vendored third-party code, dependencies with copyleft or non-permissive licenses, and bundled external binaries.

## Vendored Libraries

### Signalsmith Stretch & Signalsmith Linear

- **Location:** `crates/encore-stretch/vendor/`
- **License:** MIT License
- **Copyright:**
  - Signalsmith Stretch: `Copyright (c) 2022 Geraint Luff / Signalsmith Audio Ltd.` (`crates/encore-stretch/vendor/LICENSE-signalsmith-stretch.txt`)
  - Signalsmith Linear: `Copyright (c) 2025 Signalsmith Audio` (`crates/encore-stretch/vendor/signalsmith-linear/LICENSE.txt`)

### Noto 3D Emoji

- **Location:** `apps/desktop/src/design-system/encore/assets/emoji/` (the emojis the player emoji picker offers, from the 128 px PNGs, converted to WebP)
- **Source:** https://github.com/googlefonts/noto-emoji (`3D/png/128/`)
- **License:** SIL Open Font License 1.1 (`apps/desktop/src/design-system/encore/assets/emoji/LICENSE-noto-emoji.txt`); the project names the Apache License 2.0 for its image resources
- **Copyright:** `Copyright 2013 Google LLC`

## Rust Dependencies (Non-MIT/Apache-2.0/BSD/ISC/Zlib/Unicode/Unlicense)

### Mozilla Public License 2.0 (MPL-2.0)

- **Symphonia** (`symphonia`, `symphonia-bundle-flac`, `symphonia-bundle-mp3`, `symphonia-codec-aac`, `symphonia-codec-adpcm`, `symphonia-codec-pcm`, `symphonia-codec-vorbis`, `symphonia-core`, `symphonia-format-isomp4`, `symphonia-format-mkv`, `symphonia-format-ogg`, `symphonia-format-riff`, `symphonia-metadata`, `symphonia-utils-xiph` 0.5.4) — https://github.com/pdeljanov/Symphonia
- **cssparser** (`cssparser` 0.37.0, `cssparser-macros` 0.7.1) — https://github.com/servo/rust-cssparser
- **selectors** (`selectors` 0.38.0) — https://github.com/servo/stylo
- **dtoa-short** (`dtoa-short` 0.3.5) — https://github.com/upsuper/dtoa-short
- **option-ext** (`option-ext` 0.2.0) — https://github.com/soc/option-ext.git

### Community Data License Agreement – Permissive – Version 2.0 (CDLA-Permissive-2.0)

- **webpki-root-certs** (`webpki-root-certs` 1.0.9) — https://github.com/rustls/webpki-roots

## Bundled External Binaries

### FFmpeg

Release builds bundle a prebuilt `ffmpeg` sidecar binary from [Tyrrrz/FFmpegBin](https://github.com/Tyrrrz/FFmpegBin) (FFmpeg upstream: https://ffmpeg.org).

- **License:** GNU Lesser General Public License (LGPL) v2.1 or later, or GNU General Public License (GPL) v2 or later depending on the build configuration.
- **Source code:** https://ffmpeg.org/download.html

## Runtime Downloads

Stem-separation models listed in `crates/encore-stems/models.toml` are not bundled with Encore; they are downloaded at runtime if enabled by the user and remain subject to their own upstream licenses.
