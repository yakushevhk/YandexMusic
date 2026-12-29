# macOS ARM64 platform separation and AudioQueue bridge (BLOCKED on Linux)

## What was added

- `src/audio_macos.c`: native macOS AudioQueue output bridge implementing the exact same
  `ym_audio_*` ABI as `audio_linux.c` (start/stop/close/pause/seek/volume/status/last_error).
  Uses `AudioToolbox`/`CoreFoundation` with a 3-buffer AudioQueue, generation counter to drop
  stale buffers on seek/start, fill callback advancing playback position, pause/volume/status
  state, and error text. No third-party audio library is required on macOS.
- `package.blood` has a target-specific FFI block:

  ```text
  ffi: Ffi {
      symbols: ["ym_audio_*"]
      linux: Link { c_sources: ["src/audio_linux.c"] libs: ["asound","pthread","m"] }
      macos: Link { c_sources: ["src/audio_macos.c"] frameworks: ["AudioToolbox","CoreFoundation"] }
  }
  ```

  UI/state/decoder remain the same Blood source; only the native PCM sink is separated.
- `fonts/`, `fixtures/`, docs and packaging scripts are platform-neutral (fixtures are WAV/PCM
  decoded by Blood). The package script builds Linux archives; a macOS package (0.3.0) uses the same
  file layout with an ARM64 Blood toolchain/macOS SDK.
- Reproducible platform scripts are provided as **unexecuted/blocked** entrypoints:
  `scripts/build_macos_arm64.sh` (refuses non-Darwin/arm64 hosts, runs frozen check/test/build
  with the `macos: Link` target) and `scripts/package_macos_arm64.sh` (stages binary + dylib +
  fixtures/fonts/docs/licenses + `run.sh` + `SHA256SUMS`). They have not been run on this Linux
  host; no macOS artifact, hash, size, audio or screenshot claim comes from Linux.

## Validation status on this Linux host

**BLOCKED / NOT COMPILED OR TESTED.** This host is Linux x86_64 with no macOS SDK, no Mach-O
linker/arm64 runtime, and no CoreAudio/AudioToolbox headers. `audio_macos.c` is source only; no
macOS build, link, launch, or audio claim is made. Linux evidence validates only
`audio_linux.c`.

## Reproducible macOS ARM64 build/validation checklist (run on a Mac)

1. Stage pinned Blood 0.0.26 macOS-arm64 toolchain + wgpu-native macOS arm64 `libwgpu_native.dylib`
   in a private directory; verify published SHA-256; never install globally.
2. From `blood/`: `BLOOD_TOOLCHAIN_DIR=... BLOOD_WGPU_DIR=... scripts/build_macos_arm64.sh`
   (or equivalently `BLOOD_OFFLINE=1 CARGO_BUILD_JOBS=2 BLOOD_JOBS=2 blood build --frozen
   --release bloodmusic.main -o out/yandexmusic-blood-macos-arm64`; the `macos: Link` target
   is selected by `package.blood`, and Xcode command line tools supply SDK +
   AudioToolbox/CoreFoundation).
3. Verify `otool -L` links only system frameworks/<private lib>; codesign/ad-hoc sign for local
   run; launch with X11-free AppKit/Blood macOS host.
4. Run `blood test --frozen`, play the synthetic 440 Hz fixture, verify audible output and pause
   silence via a loopback/virtual audio device capture; capture native screenshots at 1280×800
   dark/light and compare with Linux layout expectations.
5. Optionally stage the archive with `BLOOD_TOOLCHAIN_DIR=... BLOOD_WGPU_DIR=... BLOOD_BIN=...
   scripts/package_macos_arm64.sh`; then document the real macOS binary/archive hash, size,
   audio capture and any AppKit differences. Do not reuse Linux hashes/claims.
