# transcribe-server

OpenAI-compatible transcription endpoint on localhost for any speech-to-text
GGUF that transcribe.cpp 0.6.0 loads. Used with GigaAM-v4 for Orca's voice
dictation.

## Install

Take a package from the Releases page, copy `.env.example` to `.env` next to the
binary, set `TRANSCRIBE_SERVER_MODEL` and run `transcribe-server` from there. Then
open <http://127.0.0.1:18765/> to record speech or drop in an audio file.

| Package | Runs on | Compute |
| --- | --- | --- |
| `macos-arm64` | macOS 11+, Apple silicon | Metal |
| `macos-x64` | macOS 10.15+, Intel | CPU |
| `linux-x64` | glibc 2.35+, CPU with AVX2 | CPU |
| `linux-x64-vulkan` | glibc 2.39+, CPU with AVX2, Vulkan loader | Vulkan |
| `linux-arm64` | glibc 2.35+, ARMv8.2 with dot product (not Raspberry Pi 4) | CPU |
| `windows-x64` | CPU with AVX2 | CPU |
| `windows-x64-vulkan` | CPU with AVX2, GPU driver with Vulkan | Vulkan |

The macOS binaries are not notarized. If macOS refuses a downloaded one, run
`xattr -d com.apple.quarantine transcribe-server`.

## Build

```sh
cp .env.example .env   # then set TRANSCRIBE_SERVER_MODEL
cargo build --release
./target/release/transcribe-server
```

The first build compiles transcribe.cpp from source, so it needs CMake and a C++
toolchain. `--features vulkan` adds the Vulkan backend and needs the Vulkan SDK.
On Linux and Windows the result is tuned to the CPU it was built on; set
`TRANSCRIBE_CMAKE_ARGS=-DGGML_NATIVE=OFF` for a binary to move elsewhere.

## Test

```sh
cargo test
TRANSCRIBE_TEST_MODEL=/path/to/model.gguf cargo test --release -- --include-ignored
```

The second form also runs the server with a real model, which must know English.

## Release

Set `version` in `Cargo.toml`, commit, then push the tag `v<version>`. The Release
workflow builds and tests every package, then publishes them with checksums. Run
it by hand from the Actions page to build without publishing.

## Settings

Read from the environment, then from `.env` in the working directory or the
nearest parent that has one.

| Variable | Default |
| --- | --- |
| `TRANSCRIBE_SERVER_MODEL` | none, required |
| `TRANSCRIBE_SERVER_HOST`, then `HOST` | `127.0.0.1` |
| `TRANSCRIBE_SERVER_PORT`, then `PORT` | `18765` |
| `TRANSCRIBE_SERVER_KEEP_PERIOD` | unset; `1` keeps the final period |

The server has no password or HTTPS. `HOST=0.0.0.0` opens it to the whole network;
browsers then allow the page's microphone only through an HTTPS proxy, files work
either way.

## API

`POST /v1/audio/transcriptions` takes a multipart `file`: 16 kHz mono 16-bit WAV,
which is what Orca sends. `model` and `language` are ignored. A single final
period is dropped from the text. `GET /v1/models` names the loaded model.

In Orca: Settings → Voice → model "OpenAI-compatible", base URL
`http://127.0.0.1:18765/v1`, any model name, no key.

## Start at login (macOS)

The agent runs a copy outside `~/Downloads`, which macOS guards from background
programs.

```sh
mkdir -p ~/.config/transcribe-server
cp .env.example ~/.config/transcribe-server/.env   # then set TRANSCRIBE_SERVER_MODEL
install -m 755 target/release/transcribe-server ~/.local/bin/
sed "s|__HOME__|$HOME|g" launchd/one.igk.transcribe-server.plist > ~/Library/LaunchAgents/one.igk.transcribe-server.plist
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/one.igk.transcribe-server.plist
```

After a rebuild, `install` again; after that or a settings change, restart:

```sh
launchctl kickstart -k gui/$(id -u)/one.igk.transcribe-server
```

Stop and disable: `launchctl bootout gui/$(id -u)/one.igk.transcribe-server`.
Log: `~/Library/Logs/transcribe-server.log`.
