# transcribe-server

OpenAI-compatible transcription endpoint on localhost for any speech-to-text
GGUF that transcribe.cpp 0.6.0 loads. Used with GigaAM-v4 for Orca's voice
dictation.

## Quick start

1. Take the [latest package](https://github.com/igk1972/transcribe-server/releases/latest)
   for your system and unpack it.
2. Download a model into the same folder:

   | Model | Size | Languages | License |
   | --- | --- | --- | --- |
   | [GigaAM v4](https://huggingface.co/handy-computer/gigaam-v4-e2e-rnnt-gguf/resolve/main/gigaam-v4-e2e-rnnt-Q8_0.gguf) | 255 MB | Russian, English | MIT |
   | [GigaAM Multilingual v2](https://huggingface.co/handy-computer/gigaam-multilingual-v2-e2e-rnnt-gguf/resolve/main/gigaam-multilingual-v2-e2e-rnnt-Q8_0.gguf) | 828 MB | 21, with Russian, English, French, Kazakh | MIT |
   | [Parakeet TDT 0.6B v3](https://huggingface.co/handy-computer/parakeet-tdt-0.6b-v3-gguf/resolve/main/parakeet-tdt-0.6b-v3-Q8_0.gguf) | 740 MB | 25 European | CC BY 4.0 |
   | [Whisper large v3 turbo](https://huggingface.co/handy-computer/whisper-large-v3-turbo-gguf/resolve/main/whisper-large-v3-turbo-Q8_0.gguf) | 886 MB | about 100; the slowest here | MIT |

   Parakeet can [silently lose speech](#parakeet-loses-speech).

3. Start the server in a terminal from that folder:

   ```sh
   ./transcribe-server --model gigaam-v4-e2e-rnnt-Q8_0.gguf
   ```

   On Windows: `.\transcribe-server.exe --model gigaam-v4-e2e-rnnt-Q8_0.gguf`
4. Open <http://127.0.0.1:18765/> to record speech or drop in an audio file. While
   you record, the text appears as you speak.

The macOS binaries are not notarized. If macOS refuses a downloaded one, run
`xattr -d com.apple.quarantine transcribe-server`.

More models: [handy-computer on Hugging Face](https://huggingface.co/handy-computer).

## Packages

| Package | Runs on | Compute |
| --- | --- | --- |
| `macos-arm64` | macOS 11+, Apple silicon | Metal |
| `macos-x64` | macOS 10.15+, Intel | CPU |
| `linux-x64` | glibc 2.35+, CPU with AVX2 | CPU |
| `linux-x64-vulkan` | glibc 2.39+, CPU with AVX2, Vulkan loader | Vulkan |
| `linux-arm64` | glibc 2.35+, ARMv8.2 with dot product (not Raspberry Pi 4) | CPU |
| `windows-x64` | CPU with AVX2 | CPU |
| `windows-x64-vulkan` | CPU with AVX2, GPU driver with Vulkan | Vulkan |

## Build

```sh
cargo build --release
./target/release/transcribe-server --model /path/to/model.gguf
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
nearest parent that has one; `.env.example` is a template. `--model` wins over
`TRANSCRIBE_SERVER_MODEL`.

| Variable | Default |
| --- | --- |
| `TRANSCRIBE_SERVER_MODEL` | none, required without `--model` |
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

## Parakeet loses speech

Parakeet TDT v3 can leave out a whole phrase of a long recording, or return no text
for a short one, with no error
([transcribe.cpp#71](https://github.com/handy-computer/transcribe.cpp/issues/71)).
With a Parakeet model the server therefore splits recordings longer than 12 seconds
at the quietest places and tries a piece again when its text comes back empty. This
makes losses rarer but does not rule them out, and a second try can add words that
nobody said. Check important transcripts against the recording or use another model.
Other models get every recording whole.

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
