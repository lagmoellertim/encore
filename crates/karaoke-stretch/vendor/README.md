# Vendored: Signalsmith Stretch

Header-only C++ pitch/time library by Geraint Luff / Signalsmith Audio, MIT licensed
(`LICENSE-signalsmith-stretch.txt`, `signalsmith-linear/LICENSE.txt`).

- `signalsmith-stretch.h` from https://github.com/Signalsmith-Audio/signalsmith-stretch
- `signalsmith-linear/{fft.h,stft.h}` from https://github.com/Signalsmith-Audio/linear

Copied unmodified from the copies bundled in the `signalsmith-stretch` crate 0.1.3 (crates.io,
2025-09-18). Vendored instead of depending on that crate because its build runs `bindgen`, which
needs libclang on every build machine; our own `cpp/wrapper.cpp` only needs a C++ compiler.
To update, replace these files with newer upstream versions and run `cargo test -p karaoke-stretch`
and `cargo test -p karaoke-audio`.
