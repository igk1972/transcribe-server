# transcribe-server

OpenAI-compatible transcription endpoint on localhost for any speech-to-text
GGUF that transcribe.cpp 0.6.0 loads. Used with GigaAM-v4 for Orca's voice
dictation.

```sh
cp .env.example .env   # then set TRANSCRIBE_SERVER_MODEL
cargo build --release
./target/release/transcribe-server
```

The first build compiles transcribe.cpp from source, so it needs CMake and a C++
toolchain.

## Settings

Read from the environment, then from `.env` in the working directory or the
nearest parent that has one.

| Variable | Default |
| --- | --- |
| `TRANSCRIBE_SERVER_MODEL` | none, required |
| `TRANSCRIBE_SERVER_PORT` | `18765` |
| `TRANSCRIBE_SERVER_KEEP_PERIOD` | unset; `1` keeps the final period |

## API

`POST /v1/audio/transcriptions` takes a multipart `file`: 16 kHz mono 16-bit WAV,
which is what Orca sends. `model` and `language` are ignored. A single final
period is dropped from the text. `GET /v1/models` names the loaded model.

In Orca: Settings → Voice → model "OpenAI-compatible", base URL
`http://127.0.0.1:18765/v1`, any model name, no key.
