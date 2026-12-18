mod audio;
mod parakeet;

use std::{
    env,
    error::Error,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::Instant,
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, State},
    http::StatusCode,
    response::Html,
    routing::{get, post},
};
use serde_json::{Value, json};
use tokio::{net::TcpListener, task::spawn_blocking};
use transcribe_cpp::{Model, RunOptions, Session};

const PAGE: &str = include_str!("index.html");
const USAGE: &str = "usage: transcribe-server [--model MODEL.gguf]";
const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 18765;
const MAX_BODY_BYTES: usize = 64 * 1024 * 1024;
/// The engine rejects clips this short; they hold no speech.
const MIN_SAMPLES: usize = audio::SAMPLE_RATE as usize / 10;

struct Server {
    session: Mutex<Session>,
    model_id: String,
    keep_period: bool,
    is_parakeet: bool,
}

type ApiError = (StatusCode, Json<Value>);

fn api_error(status: StatusCode, message: impl ToString) -> ApiError {
    let message = message.to_string();
    eprintln!("failed: {message}");
    (status, Json(json!({ "error": { "message": message } })))
}

fn bad_request(message: impl ToString) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, message)
}

/// Drops a single final period; an ellipsis stays.
fn drop_final_period(text: &str) -> &str {
    match text.strip_suffix('.') {
        Some(rest) if !rest.ends_with('.') => rest,
        _ => text,
    }
}

/// The prefixed name wins: some shells and tools set a plain `HOST` of their own.
/// Returns the name that was found together with its value.
fn address_setting(name: &'static str) -> Option<(String, String)> {
    [format!("TRANSCRIBE_SERVER_{name}"), name.to_owned()]
        .into_iter()
        .find_map(|name| {
            let value = env::var(&name).ok().filter(|value| !value.is_empty())?;
            Some((name, value))
        })
}

impl Server {
    fn transcribe(&self, pcm: &[f32]) -> transcribe_cpp::Result<String> {
        if pcm.len() < MIN_SAMPLES {
            return Ok(String::new());
        }
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let mut recognize = |pcm: &[f32]| -> transcribe_cpp::Result<String> {
            let transcript = session.run(pcm, &RunOptions::default())?;
            Ok(transcript.text.trim().to_owned())
        };
        let text = if self.is_parakeet {
            parakeet::transcribe(pcm, recognize)?
        } else {
            recognize(pcm)?
        };
        let text = if self.keep_period {
            &text
        } else {
            drop_final_period(&text)
        };
        Ok(text.to_owned())
    }
}

async fn transcriptions(
    State(server): State<Arc<Server>>,
    mut form: Multipart,
) -> Result<Json<Value>, ApiError> {
    let started = Instant::now();
    let mut file = None;
    while let Some(field) = form
        .next_field()
        .await
        .map_err(|e| api_error(e.status(), e.body_text()))?
    {
        if field.name() == Some("file") {
            file = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| api_error(e.status(), e.body_text()))?,
            );
        }
    }
    let file = file.ok_or_else(|| bad_request("the file field is missing"))?;
    let pcm = audio::decode_wav(&file).map_err(bad_request)?;
    let seconds = pcm.len() as f32 / audio::SAMPLE_RATE as f32;

    let text = spawn_blocking(move || server.transcribe(&pcm))
        .await
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    println!(
        "ok: {seconds:.1}s audio in {}ms",
        started.elapsed().as_millis()
    );
    Ok(Json(json!({ "text": text })))
}

async fn models(State(server): State<Arc<Server>>) -> Json<Value> {
    Json(json!({ "object": "list", "data": [{ "id": server.model_id, "object": "model" }] }))
}

#[cfg(unix)]
async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};

    let mut terminate = signal(SignalKind::terminate()).expect("install the SIGTERM handler");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = terminate.recv() => {}
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut model_arg = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--version" | "-V") => {
                println!("transcribe-server {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            Some("--help" | "-h") => {
                println!("{USAGE}");
                return Ok(());
            }
            Some("--model") => {
                let path = args.next().filter(|path| !path.is_empty());
                model_arg = Some(path.ok_or_else(|| format!("--model needs a path ({USAGE})"))?);
            }
            _ => {
                let arg = arg.display();
                return Err(format!("unknown argument {arg} ({USAGE})").into());
            }
        }
    }
    if let Err(e) = dotenvy::dotenv()
        && !e.not_found()
    {
        return Err(format!("cannot read .env: {e}").into());
    }
    let path = model_arg
        .or_else(|| env::var_os("TRANSCRIBE_SERVER_MODEL"))
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            format!("no model: pass --model or set TRANSCRIBE_SERVER_MODEL in .env ({USAGE})")
        })?;
    let host = address_setting("HOST").map_or_else(|| DEFAULT_HOST.to_owned(), |(_, host)| host);
    let port = match address_setting("PORT") {
        Some((name, port)) => port.parse().map_err(|e| format!("{name}: {e}"))?,
        None => DEFAULT_PORT,
    };
    let keep_period = env::var("TRANSCRIBE_SERVER_KEEP_PERIOD").is_ok_and(|value| value == "1");

    // Before the model: a taken port should fail at once.
    let listener = TcpListener::bind((host.as_str(), port))
        .await
        .map_err(|e| format!("cannot listen on {host}:{port}: {e}"))?;
    let address = listener.local_addr()?;

    // Engine output goes to the `log` crate, which has no logger here.
    transcribe_cpp::init_logging();
    let model = Model::load(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let server = Arc::new(Server {
        session: Mutex::new(model.session()?),
        model_id: model.variant(),
        keep_period,
        is_parakeet: model.arch() == "parakeet",
    });
    // The first run compiles GPU shaders; do it before a request has to wait for it.
    server.transcribe(&vec![0.0; audio::SAMPLE_RATE as usize])?;

    let app = Router::new()
        .route("/", get(|| async { Html(PAGE) }))
        .route("/v1/audio/transcriptions", post(transcriptions))
        .route("/v1/models", get(models))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(server);
    println!(
        "{} on {}, http://{address}/",
        model.variant(),
        model.backend()
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::drop_final_period;

    #[test]
    fn drops_only_a_single_final_period() {
        assert_eq!(drop_final_period("Да. Нет."), "Да. Нет");
        assert_eq!(drop_final_period("Ну..."), "Ну...");
        assert_eq!(drop_final_period("Правда?"), "Правда?");
        assert_eq!(drop_final_period(""), "");
    }
}
