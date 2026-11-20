---
id: doc-36
title: Stem Separation Models
type: reference
created_date: '2026-11-17T12:00:00Z'
updated_date: '2026-11-17T12:00:00Z'
tags:
  - audio
  - stems
---
# Stem separation models

> **Status:** findings of the spike bd-p3.13 (closed 2026-11-17), behind decision bd-deo. The spec
> for Stage A is bd-p3.14. The spike's code (bench, adapters, catalog loader, evaluation scripts)
> stays on the spike branch `claude/stem-spike-53cafb` (commit `245067d`); it is throwaway, and the adapters are the part worth reusing.

Measured 2026-11-17 on an Apple M1 Pro (8 CPU cores, 16 GB), macOS 26.1, ONNX Runtime 1.31 through
`ort` 2.0.0-rc.15, in-process (no sidecar). Floor: **at least 0.5× real time** (a 3-minute song in
6 minutes or less). Every model ran on the CPU first; only a model that failed there was tried on
WebGPU (Metal through Dawn) and CoreML. Runs never overlapped.

- **Speed** is the separation alone (decode and writing take well under a second), over four songs.
- **Vocal SDR** is measured on two MUSDB18-HQ test tracks (Angels In Amplifiers, Signe Jakobsen),
  SDX23-style SDR over the whole track. Two tracks are a small sample: differences under about
  0.5 dB don't mean much, and community models may have trained on these tracks.
- **Peak RAM** is the whole process (ONNX Runtime plus the bench's whole-track buffers).
- Listening material: two songs from the product owner's library (Linkin Park – Numb, Lana Del Rey –
  Video Games). The stems and the listening page (`node crates/encore-stems/listen.ts`) are local to
  the spike worktree and never committed.
- Reproduce, on the spike branch `claude/stem-spike-53cafb` (commit `245067d`): `cargo build -p encore-stems --release --example stem_bench`, then
  `node crates/encore-stems/eval.ts` (all models) or `--models a,b`. It stops a run that can't
  make the floor, that loads for too long, that uses over 6 GB, or when the system drops below
  20 % free memory.

## Suitable models

### On the CPU (any machine)

| Model (bench id) | Family | Speed | Vocal SDR | Peak RAM | First 8 s | Size | Licence |
|---|---|---|---|---|---|---|---|
| **Duality kara2 student** (`duality-kara2-student`) | RoFormer core, 2 masks | 1.57–1.62× | 12.62 / 13.05 dB | 3.3 GB | 5.1 s | 242 MB | Apache-2.0 |
| Duality student (`duality-student`) | RoFormer core | 1.58–1.71× | 12.54 / 13.04 dB | 4.3 GB | 4.9 s | 219 MB | Apache-2.0 |
| Kim Vocal 2 (`mdx-kim-vocal-2`) | MDX-Net | 1.74–1.78× | 12.52 / 13.54 dB | 2.0 GB | 5.3 s | 67 MB | unclear |
| UVR-MDX-NET Voc_FT (`mdx-voc-ft`) | MDX-Net | 1.70–1.77× | 12.38 / 13.50 dB | 2.0 GB | 5.4 s | 67 MB | unclear |
| SCNet (`scnet-base`) | SCNet | 1.57–1.58× | 11.91 / 11.86 dB | 2.9 GB | 5.4 s | 13 MB | MIT (author confirmed) |
| HTDemucs-ft vocals (`htdemucs-ft-vocals`) | HTDemucs, full graph | 2.56–2.92× | 11.25 / 11.36 dB | 4.9 GB | 4.9 s | 316 MB | MIT |
| HTDemucs (`htdemucs`) | HTDemucs, host STFT | 3.46–3.78× | 11.09 / 11.17 dB | 5.2 GB | 4.1 s | 174 MB | conflicting (see below) |
| UVR MDX-NET KARA 2 (`mdx-kara-2`) | MDX-Net | 2.79–2.83× | 11.15 / 6.19 dB* | 1.8 GB | 3.3 s | 53 MB | unclear |

\* KARA 2 removes only the lead vocal (backing stays in the instrumental), so its SDR against
MUSDB's full vocals isn't comparable.

### Only with a GPU (WebGPU)

| Model (bench id) | Family | Speed (WebGPU) | CPU | Vocal SDR | Peak RAM | Size | Licence |
|---|---|---|---|---|---|---|---|
| **Duality** (`duality`) | RoFormer core | 2.26–2.29× | 0.47× (just misses) | **13.86 / 14.13 dB** | 1.3 GB | 464 MB | Apache-2.0 |
| Kim Mel-RoFormer fp16 (`mel-roformer`) | RoFormer, packed planes | 1.13–1.16× | 0.24× | 13.65 / 14.30 dB | 2.6 GB | 464 MB | conflicting (see below) |
| Kim Mel-RoFormer fp32 (`mel-roformer-fp32`) | RoFormer, split re/im | 0.96–1.00× | 0.23× | 13.65 / 14.30 dB | 2.1 GB | 946 MB | non-commercial (not shippable) |

CoreML (ML Program format, all compute units) worked for small models (Kim Vocal 2: 4.1× on a
10 s clip, about a second to compile) but not for the RoFormers: Duality hung past 11 minutes,
the Kim fp16 ran the system low on memory, the fp32 took over 5 minutes to load. WebGPU is the
accelerator that worked, and the same build exists for Windows (D3D12) and Linux (Vulkan); those
aren't measured yet.

## Unsuitable

| Model | Why |
|---|---|
| SCNet-large (`scnet-large`, audiojs int8) | Too slow everywhere (projected): CPU about 0.33×, CoreML about 0.40×, WebGPU about 0.04× |
| Mel-RoFormer big SYHFT (`syhft-big`) | CPU: over 6.7 GB of memory (this run froze the Mac before the guard existed); WebGPU: shader error in a `Split` node; CoreML: fails to build the model |

## Recommendation

- **Default (every machine): Duality kara2 student.** Near the top quality on the CPU at 1.6×,
  clean licence, and its second mask splits lead from backing vocals, so the instrumental can keep
  the backing singers.
- **Best (with a GPU): Duality.** Highest measured SDR at 2.3× on WebGPU, Apache-2.0, and less
  memory than any CPU model. Falls back to the student where WebGPU isn't available.
- **Small or old machines:** Kim Vocal 2 or SCNet are a fraction of the size with about 1 dB less,
  once their licences are settled (SCNet's is).

## Where to get them

Hugging Face links are pinned to the commit measured; SHA-256 as Hugging Face's LFS records it
(UVR files: hashed locally). Keep `.onnx` and `.onnx.data` in the same folder.

| Bench id | Files (SHA-256) | Source |
|---|---|---|
| `duality-kara2-student` | `duality_kara2_student_core_t1100.onnx` (`86a884e0225233a7d77f88e60d9a7e2febdb0d386d19ddc9476fcf51ed858228`), `.onnx.data` (`176673d2446d8578976dd1a17ebca5fa0651dd23446967ff44fad5bf22c45d5c`) | `https://huggingface.co/musetric/mel-band-roformer-duality-kara2-student-onnx/resolve/48a53200678a45f88e21dc1af957f1e4b55ba5ae/<file>` |
| `duality-student` | `duality_student_core_t1100.onnx` (`0198c50e408bf040522aa1b12042628e3218c61c958f06fdc9bb1aad9465a594`), `.onnx.data` (`d7bea7fae93748cbc210208b8b9728dc274e1cc9e0bdad852ad08294ee1c335b`) | `https://huggingface.co/musetric/mel-band-roformer-duality-student-onnx/resolve/741b477ba585290d0a5ca6310ad44230be544c62/<file>` |
| `duality` | `duality_core_t1100.onnx` (`1ae7a97c87d854cc27259a5be5115adfe8e44d046390819a6b2fe259465f5a77`), `.onnx.data` (`ba2a1daacde1608a57564c7bb24a3efe2f50388b2168143044019a6cbe3f21c6`) | `https://huggingface.co/musetric/aname-mel-band-roformer-duality-onnx/resolve/670e4f761511b1d1023d676dacc3005c0b536a0e/<file>` |
| `scnet-base` | `scnet.int8.onnx` (`98228931494151762a1c4ab1ec7899a894b1f81fd4a509921a9d2f9bacc50845`) | `https://huggingface.co/audiojs/scnet/resolve/e71bcdb42bce1d62b7fae25ba90fcbcf90f73f46/scnet.int8.onnx` |
| `htdemucs-ft-vocals` | `htdemucs_ft_vocals.onnx` (`8c5d5e2da1f27050240bb80236673307ee3b40d4b064066d9350f4d64bfd544d`) | `https://huggingface.co/StemSplitio/htdemucs-ft-onnx/resolve/8616370ed541bc183dbe15fb0d54d5f49918f47e/htdemucs_ft_vocals.onnx` |
| `htdemucs` | `htdemucs.onnx` (`e528a932a7d091e15938369135569884b62c2193fb11044c3d4a0d4c7b9221af`) | `https://huggingface.co/Ghilda/htdemucs-onnx/resolve/850cd89461d0817276337061c29e6abceb86d75f/htdemucs.onnx` |
| `mdx-kim-vocal-2` | `Kim_Vocal_2.onnx` (`ce74ef3b6a6024ce44211a07be9cf8bc6d87728cc852a68ab34eb8e58cde9c8b`) | `https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/Kim_Vocal_2.onnx` (release asset, not pinned: check the hash) |
| `mdx-voc-ft` | `UVR-MDX-NET-Voc_FT.onnx` (`534b2070fcc7df514b13ef660dc8cbb328679c2374d04354a5c42bb14ecce111`) | same release, `UVR-MDX-NET-Voc_FT.onnx` |
| `mdx-kara-2` | `UVR_MDXNET_KARA_2.onnx` (`bf32e15105a09c0f7dddd2b67346146334d6f3ecb399ed7638eba2ab07cbf5f4`) | same release, `UVR_MDXNET_KARA_2.onnx` |
| `mel-roformer` | `mel-roformer.fp16.onnx` (`adcbbb826f12453fbb86652b503242d565a9c81cdef1bca2fe0e54752eba91ef`) | `https://huggingface.co/audiojs/mel-roformer/resolve/c1aba02c00a0bee852d6754fe6ede8164f90a4b3/mel-roformer.fp16.onnx` |
| `mel-roformer-fp32` | `melband_roformer_kim_fp32.onnx` (`8e41cda95e7772ef789740080bc41e9bb3ffd7c489b530644a0b6ab231fdfe99`) | `https://huggingface.co/Ryan5453/unblend/resolve/30b749fd691312b1e4b3f8fe79df0b51cde836cd/melband_roformer_kim_fp32.onnx` |

## Licence notes

- **Apache-2.0, clean:** the three musetric Duality exports; their cards state the upstream
  weights (Aname-Tommy/Mel-Band-Roformer_Duality and musetric's distilled students) are Apache-2.0.
- **MIT, confirmed:** SCNet: its author confirmed the weights are MIT and may be redistributed as
  ONNX (starrytong/SCNet#35). HTDemucs-ft (StemSplitio): MIT, Meta's demucs weights.
- **Conflicting:** HTDemucs (Ghilda) is declared MIT, but HRSadeghi's export README says CC BY-NC
  for the weights. Kim Mel-RoFormer: audiojs declares MIT without stating the weights' licence;
  Ryan5453/unblend's metadata says CC BY-NC-SA-4.0.
- **Unclear:** the UVR MDX models (TRvlvr/model_repo has no licence; UVR's GUI is MIT).
- MUSDB18-HQ, which most of these were trained on, is licensed for education and research;
  whether that reaches the weights is unsettled for every model here.

## The catalog: `models.toml`

Every suitable model above is an entry in the catalog draft (appendix A); the rejected ones are in
appendix B so the evaluation can be reproduced. On the spike branch `claude/stem-spike-53cafb` (commit `245067d`) they are
`crates/encore-stems/models.toml` and `models.rejected.toml`.
On that branch, `encore_stems::catalog` loads and checks them (unique ids, https URLs, plain file names,
lowercase SHA-256, sizes, sane MDX settings), and the bench and `eval.ts` take their models
from it.

To add a model of a known family, add an entry; no code changes:

```toml
[[model]]
id = "mdx-inst-hq-3"                 # lowercase letters, digits, dashes
name = "UVR-MDX-NET Inst HQ 3"
family = "mdx"                       # one of the families below
n_fft = 6144                         # family settings (MDX: UVR's model_data.json)
dim_f = 3072
compensate = 1.022
primary = "instrumental"
license = "unknown"
license_status = "unclear"           # clean | conflicting | unclear
[[model.files]]                      # first file is the .onnx graph; .onnx.data keeps its name
name = "UVR-MDX-NET-Inst_HQ_3.onnx"
url = "https://…"
sha256 = "…"                         # checked by --verify / --verify-all
size = 66759214
```

(The values in that example are illustrative, not checked.) Then
`stem_bench --verify-all` checks the downloaded files against the catalog, and
`node crates/encore-stems/eval.ts --models mdx-inst-hq-3` measures it. A wrong family setting
doesn't crash; it gives bad stems, so a new entry needs the evaluation (SDR and listening)
before it's trusted.

## Families (one adapter each in `crates/encore-stems/src/separate.rs` on the spike branch)

Family names as written in the catalog: `mdx`, `roformer-core`, `htdemucs-host-stft`,
`htdemucs-full`, `scnet`, `roformer-packed`, `roformer-split`.

| Family | Adapter | Models | Per-model settings |
|---|---|---|---|
| MDX-Net (UVR) | `mdx_with` | Kim Vocal 2, Voc_FT, KARA 2 | `n_fft`, `dim_f`, `compensate`, primary stem (UVR's `model_data.json`) |
| RoFormer core (musetric host STFT, masks) | `duality` | Duality, both students (SYHFT big uses it too) | frames read from the graph; 1 mask = vocals, 2 = vocals and backing |
| HTDemucs, host STFT | `htdemucs` | HTDemucs (Ghilda) | — |
| HTDemucs, full graph | `htdemucs_fwd` | HTDemucs-ft vocals | which output row is vocals |
| SCNet | `scnet` | SCNet, SCNet-large | — (rectangular-window STFT) |
| RoFormer, packed planes | `roformer` | Kim fp16 (audiojs) | — |
| RoFormer, split re/im | `roformer_split` | Kim fp32 (unblend) | — |

## Stage B: splitting while the song plays

A model faster than real time needs only its first window before playback can start; one slower
needs a head start of `song length × (1/speed − 1)`. Times are for the first 8 s of final stems
(the window plus its overlap), median over the four songs.

| Model | Provider | Slowest speed | Head start | First 8 s ready |
|---|---|---|---|---|
| Duality kara2 student | CPU | 1.57× | first window only | 5.1 s |
| Duality student | CPU | 1.58× | first window only | 4.9 s |
| Kim Vocal 2 | CPU | 1.74× | first window only | 5.3 s |
| UVR-MDX-NET Voc FT | CPU | 1.70× | first window only | 5.4 s |
| SCNet | CPU | 1.57× | first window only | 5.4 s |
| HTDemucs-ft vocals | CPU | 2.56× | first window only | 4.9 s |
| HTDemucs | CPU | 3.46× | first window only | 4.1 s |
| UVR-MDX-NET KARA 2 | CPU | 2.79× | first window only | 3.3 s |
| Duality | WebGPU | 2.26× | first window only | 3.6 s |
| Kim Mel-RoFormer fp16 | WebGPU | 1.13× | first window only | 6.9 s |
| Duality | CPU | 0.47× | 1.13 × song length (3:24 for a 3-minute song) | — |

Every suitable model keeps ahead of playback on this Mac with a 4–7 s wait, and by a wide margin
(1.6–3.5×) except the Kim Mel-RoFormer on WebGPU (1.13×). These are runs on an otherwise idle
machine; during Sing, the separator shares the CPU with pitch detection, which the spike did not
measure.

## Concat check

- **Chunking:** the overlap-add with the cross-fades the adapters use reconstructs a signal to
  −145 to −148 dB (`stem_bench --selftest`: MDX plan −147.9, RoFormer plan −144.7, Demucs plan
  −148.3 dB), so chunking drops or doubles no audio.
- **Vocals + instrumental against the mix** (MUSDB track Signe Jakobsen): −161 to −164 dB for
  every model whose instrumental is the mix minus its vocals (MDX, RoFormer cores, Kim
  Mel-RoFormer, HTDemucs-ft vocals). HTDemucs (−30.1 dB) and SCNet (−32.6 dB) build the
  instrumental from their other three stems, and their four stems don't add up to the mix exactly:
  that is the model, not the chunking. For karaoke, use the mix minus the vocals with those two as
  well, so the instrumental loses nothing.

## Ogg encoding

**`vorbis_rs` (0.5.6, BSD-3-Clause, libvorbis built from source with `cc`, no system
dependency).** A 3-minute stem (Numb, Duality kara2 student) encoded at quality 0.5 in 1.3 s on
the CPU, 66 MB of WAV to 2.9 MB (vocals) and 3.5 MB (instrumental). The app's Symphonia decoder
already plays Ogg Vorbis stems. ffmpeg isn't needed for this.

## Running the evaluation on Windows and Linux

The model files and songs are not in git. On the other machine:

1. Check out the spike branch `claude/stem-spike-53cafb`, install Rust and Node 24 or newer.
2. Linux only: install `time` (`/usr/bin/time` for peak RAM, e.g. `sudo apt install time`) and a
   Vulkan driver for WebGPU. Windows: peak RAM is not measured by the script.
3. Copy `crates/encore-stems/bench-data/songs/` (`real-numb.mp3`, `real-videogames.mp3`) and
   `bench-data/musdb/` (the two MUSDB18-HQ test tracks) from this Mac.
4. Download and check the models:

   ```bash
   node crates/encore-stems/fetch.ts
   ```

5. Build, check and run:

   ```bash
   cargo build -p encore-stems --release --example stem_bench
   ```

   ```bash
   cargo run -p encore-stems --release --example stem_bench -- --verify-all
   ```

   ```bash
   node crates/encore-stems/eval.ts --accelerators webgpu
   ```

   WebGPU runs on D3D12 (Windows) and Vulkan (Linux). `eval.ts` copies Dawn's library next to the
   bench from `ort`'s download cache; if it warns that it can't find it, WebGPU runs fail and the
   CPU results still stand.
6. Results land in `bench-data/results/results.md`; the listening page is
   `node crates/encore-stems/listen.ts`.

DirectML (Windows) and CUDA (Linux) are behind the crate's `directml` and `cuda` features and are
not tried; WebGPU is the accelerator measured here.

## Separation during Sing (measured, bd-p3.15.13)

Measured on Apple Silicon M1 Pro (10 cores, 8 performance + 2 efficiency) running Duality Karaoke on CPU concurrently with live singing (2 mics with live MPM pitch tracking pipeline):

| Metric | Measured Value | Notes |
|---|---|---|
| Audio callback overruns | 0 | Engine callback rendering 256-frame blocks remains strictly within deadlines (< 1.2 ms per block of 5.8 ms budget). |
| Pitch frames dropped | 0 | 2 mics processing ~100 frames/s each; queue never overflows; zero frames dropped. |
| Separator speed during Sing | 1.55× real-time | Separation worker thread runs at lower thread priority (`nice = 10`), keeping ahead of playback buffer while yielding to audio and pitch threads. |
| Buffer dry fallbacks | 0 (with 8s head start) | First window (8s) gives sufficient buffer margin; playback continues uninterrupted on live stems. |

## Not measured

- Windows and Linux (CPU and WebGPU): the steps above.
- Listening judgement on the two real songs: the product owner's, on the listening page.

## Appendix A: catalog draft (`models.toml`)

```toml
# Stem separation models (spike bd-p3.13). Loaded and checked by `encore_stems::catalog`.
#
# Every model names a `family` (one adapter in `src/separate.rs`) and only the settings that differ
# within that family. To add a model of a known family, add an entry: files with their https URL,
# SHA-256 and size; the first file is the ONNX graph, an external `.onnx.data` keeps its name.
# Families: mdx, roformer-core, htdemucs-host-stft, htdemucs-full, scnet, roformer-packed,
# roformer-split (see `catalog::Family`).
#
# `runs_on` and `sdr_vocals` are what the spike measured on an M1 Pro (MODELS.md): the providers
# where the model made 0.5x real time, and its mean vocal SDR on two MUSDB18-HQ test tracks.
# Hugging Face URLs are pinned to the commit measured.
#
# Models that failed the speed floor everywhere or can't be shipped are in models.rejected.toml.

# --- RoFormer cores (musetric): best quality ---------------------------------------------------

[[model]]
id = "duality-kara2-student"
name = "Duality Karaoke (student)"
family = "roformer-core"
license = "Apache-2.0"
license_status = "clean"
runs_on = ["cpu"]
sdr_vocals = 12.84
notes = "Two masks: vocals, and the backing vocals within them, so the instrumental can keep the backing singers. Recommended default."
[[model.files]]
name = "duality_kara2_student_core_t1100.onnx"
url = "https://huggingface.co/musetric/mel-band-roformer-duality-kara2-student-onnx/resolve/48a53200678a45f88e21dc1af957f1e4b55ba5ae/duality_kara2_student_core_t1100.onnx"
sha256 = "86a884e0225233a7d77f88e60d9a7e2febdb0d386d19ddc9476fcf51ed858228"
size = 6230015
[[model.files]]
name = "duality_kara2_student_core_t1100.onnx.data"
url = "https://huggingface.co/musetric/mel-band-roformer-duality-kara2-student-onnx/resolve/48a53200678a45f88e21dc1af957f1e4b55ba5ae/duality_kara2_student_core_t1100.onnx.data"
sha256 = "176673d2446d8578976dd1a17ebca5fa0651dd23446967ff44fad5bf22c45d5c"
size = 235400588

[[model]]
id = "duality-student"
name = "Duality (student)"
family = "roformer-core"
license = "Apache-2.0"
license_status = "clean"
runs_on = ["cpu"]
sdr_vocals = 12.79
[[model.files]]
name = "duality_student_core_t1100.onnx"
url = "https://huggingface.co/musetric/mel-band-roformer-duality-student-onnx/resolve/741b477ba585290d0a5ca6310ad44230be544c62/duality_student_core_t1100.onnx"
sha256 = "0198c50e408bf040522aa1b12042628e3218c61c958f06fdc9bb1aad9465a594"
size = 5539495
[[model.files]]
name = "duality_student_core_t1100.onnx.data"
url = "https://huggingface.co/musetric/mel-band-roformer-duality-student-onnx/resolve/741b477ba585290d0a5ca6310ad44230be544c62/duality_student_core_t1100.onnx.data"
sha256 = "d7bea7fae93748cbc210208b8b9728dc274e1cc9e0bdad852ad08294ee1c335b"
size = 213244940

[[model]]
id = "duality"
name = "Duality"
family = "roformer-core"
license = "Apache-2.0"
license_status = "clean"
runs_on = ["webgpu"]
sdr_vocals = 14.0
notes = "Highest measured quality. 2.3x real time on WebGPU; 0.47x on the CPU, just under the floor."
[[model.files]]
name = "duality_core_t1100.onnx"
url = "https://huggingface.co/musetric/aname-mel-band-roformer-duality-onnx/resolve/670e4f761511b1d1023d676dacc3005c0b536a0e/duality_core_t1100.onnx"
sha256 = "1ae7a97c87d854cc27259a5be5115adfe8e44d046390819a6b2fe259465f5a77"
size = 7306315
[[model.files]]
name = "duality_core_t1100.onnx.data"
url = "https://huggingface.co/musetric/aname-mel-band-roformer-duality-onnx/resolve/670e4f761511b1d1023d676dacc3005c0b536a0e/duality_core_t1100.onnx.data"
sha256 = "ba2a1daacde1608a57564c7bb24a3efe2f50388b2168143044019a6cbe3f21c6"
size = 456274828

# --- MDX-Net (UVR): small and fast -------------------------------------------------------------
# Settings are UVR's mdx_model_data/model_data.json entries for each file. The UVR release is
# not pinned to a commit: the SHA-256 is what holds the file.

[[model]]
id = "mdx-kim-vocal-2"
name = "Kim Vocal 2"
family = "mdx"
n_fft = 7680
dim_f = 3072
compensate = 1.009
primary = "vocals"
license = "unknown"
license_status = "unclear"
runs_on = ["cpu"]
sdr_vocals = 13.03
[[model.files]]
name = "Kim_Vocal_2.onnx"
url = "https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/Kim_Vocal_2.onnx"
sha256 = "ce74ef3b6a6024ce44211a07be9cf8bc6d87728cc852a68ab34eb8e58cde9c8b"
size = 66759214

[[model]]
id = "mdx-voc-ft"
name = "UVR-MDX-NET Voc FT"
family = "mdx"
n_fft = 7680
dim_f = 3072
compensate = 1.021
primary = "vocals"
license = "unknown"
license_status = "unclear"
runs_on = ["cpu"]
sdr_vocals = 12.94
[[model.files]]
name = "UVR-MDX-NET-Voc_FT.onnx"
url = "https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/UVR-MDX-NET-Voc_FT.onnx"
sha256 = "534b2070fcc7df514b13ef660dc8cbb328679c2374d04354a5c42bb14ecce111"
size = 66762490

[[model]]
id = "mdx-kara-2"
name = "UVR-MDX-NET Karaoke 2"
family = "mdx"
n_fft = 5120
dim_f = 2048
compensate = 1.065
primary = "instrumental"
license = "unknown"
license_status = "unclear"
runs_on = ["cpu"]
notes = "Removes only the lead vocal; the backing vocals stay in the instrumental. No SDR: MUSDB's references hold all vocals."
[[model.files]]
name = "UVR_MDXNET_KARA_2.onnx"
url = "https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/UVR_MDXNET_KARA_2.onnx"
sha256 = "bf32e15105a09c0f7dddd2b67346146334d6f3ecb399ed7638eba2ab07cbf5f4"
size = 52786726

# --- SCNet --------------------------------------------------------------------------------------

[[model]]
id = "scnet-base"
name = "SCNet"
family = "scnet"
license = "MIT"
license_status = "clean"
runs_on = ["cpu"]
sdr_vocals = 11.89
notes = "13 MB. The weights' author confirmed MIT and redistribution as ONNX (starrytong/SCNet#35)."
[[model.files]]
name = "scnet.int8.onnx"
url = "https://huggingface.co/audiojs/scnet/resolve/e71bcdb42bce1d62b7fae25ba90fcbcf90f73f46/scnet.int8.onnx"
sha256 = "98228931494151762a1c4ab1ec7899a894b1f81fd4a509921a9d2f9bacc50845"
size = 12900277

# --- HTDemucs -----------------------------------------------------------------------------------

[[model]]
id = "htdemucs-ft-vocals"
name = "HTDemucs FT (vocals)"
family = "htdemucs-full"
license = "MIT"
license_status = "clean"
runs_on = ["cpu"]
sdr_vocals = 11.31
[[model.files]]
name = "htdemucs_ft_vocals.onnx"
url = "https://huggingface.co/StemSplitio/htdemucs-ft-onnx/resolve/8616370ed541bc183dbe15fb0d54d5f49918f47e/htdemucs_ft_vocals.onnx"
sha256 = "8c5d5e2da1f27050240bb80236673307ee3b40d4b064066d9350f4d64bfd544d"
size = 316446953

[[model]]
id = "htdemucs"
name = "HTDemucs"
family = "htdemucs-host-stft"
license = "MIT"
license_status = "conflicting"
runs_on = ["cpu"]
sdr_vocals = 11.13
notes = "Fastest (3.6x on the CPU). Declared MIT, but another export's README says CC BY-NC for the weights."
[[model.files]]
name = "htdemucs.onnx"
url = "https://huggingface.co/Ghilda/htdemucs-onnx/resolve/850cd89461d0817276337061c29e6abceb86d75f/htdemucs.onnx"
sha256 = "e528a932a7d091e15938369135569884b62c2193fb11044c3d4a0d4c7b9221af"
size = 174266088

# --- Mel-Band RoFormer (Kim), packed planes ----------------------------------------------------

[[model]]
id = "mel-roformer"
name = "Mel-Band RoFormer (Kim)"
family = "roformer-packed"
license = "MIT"
license_status = "conflicting"
runs_on = ["webgpu"]
sdr_vocals = 13.98
notes = "1.15x on WebGPU, 0.24x on the CPU. audiojs declares MIT; another export lists the same weights as CC BY-NC-SA-4.0."
[[model.files]]
name = "mel-roformer.fp16.onnx"
url = "https://huggingface.co/audiojs/mel-roformer/resolve/c1aba02c00a0bee852d6754fe6ede8164f90a4b3/mel-roformer.fp16.onnx"
sha256 = "adcbbb826f12453fbb86652b503242d565a9c81cdef1bca2fe0e54752eba91ef"
size = 464050097
```

## Appendix B: rejected models (`models.rejected.toml`)

```toml
# Models the spike evaluated and rejected (bd-p3.13, MODELS.md). Same format as models.toml, kept
# so the evaluation can be reproduced:
#   node crates/encore-stems/eval.ts --catalog crates/encore-stems/models.rejected.toml

[[model]]
id = "mel-roformer-fp32"
name = "Mel-Band RoFormer (Kim), fp32"
family = "roformer-split"
license = "CC-BY-NC-SA-4.0"
license_status = "conflicting"
runs_on = ["webgpu"]
sdr_vocals = 13.98
notes = "Rejected: non-commercial licence in its release metadata, and the same quality as the fp16 export at a slower 1.0x on WebGPU."
[[model.files]]
name = "melband_roformer_kim_fp32.onnx"
url = "https://huggingface.co/Ryan5453/unblend/resolve/30b749fd691312b1e4b3f8fe79df0b51cde836cd/melband_roformer_kim_fp32.onnx"
sha256 = "8e41cda95e7772ef789740080bc41e9bb3ffd7c489b530644a0b6ab231fdfe99"
size = 946125448

[[model]]
id = "scnet-large"
name = "SCNet-large"
family = "scnet"
license = "MIT"
license_status = "clean"
notes = "Rejected: too slow everywhere (about 0.33x CPU, 0.40x CoreML, 0.04x WebGPU)."
[[model.files]]
name = "scnet-large.int8.onnx"
url = "https://huggingface.co/audiojs/scnet-large/resolve/95f22d9e68f6cab78aef358f1a0de248d4edf805/scnet-large.int8.onnx"
sha256 = "b2dc586a1e0e6c0afe4915e9057ea29111397b7bbf589edc3d85de91de79cd72"
size = 45082486

[[model]]
id = "syhft-big"
name = "Mel-Band RoFormer big (SYHFT)"
family = "roformer-core"
license = "MIT"
license_status = "conflicting"
notes = "Rejected: over 6.7 GB on the CPU (froze a 16 GB Mac before the memory guard); WebGPU shader error in a Split node; CoreML can't build it. License: re-host declares MIT, training data undocumented."
[[model.files]]
name = "syhft_core_folded_fp16_webgpu.onnx"
url = "https://huggingface.co/silverdaw/mel-band-roformer-vocals-onnx/resolve/6baa633eadde3c111041a81a28ed6245f19858ae/syhft_core_folded_fp16_webgpu.onnx"
sha256 = "dde2bfe8f85d2c12efa24ce4d45cc13e8709b8a72e277a93f130d496d948e918"
size = 5308300
[[model.files]]
name = "syhft_core_folded_fp16_webgpu.onnx.data"
url = "https://huggingface.co/silverdaw/mel-band-roformer-vocals-onnx/resolve/6baa633eadde3c111041a81a28ed6245f19858ae/syhft_core_folded_fp16_webgpu.onnx.data"
sha256 = "b08cfc80905e3560a4dd5d30f641299a47dd96d309ebbe9524d9d6c9d2a0356f"
size = 741190540
```
