//! Runs the server with a real English-capable model:
//! `TRANSCRIBE_TEST_MODEL=/path/to/model.gguf cargo test -- --include-ignored`

use std::{
    env,
    net::TcpListener,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;
use ureq::Agent;

const JFK: &[u8] = include_bytes!("fixtures/jfk.wav");
const QUOTE: &str = "ask what you can do for your country";
const STARTUP_LIMIT: Duration = Duration::from_secs(180);

struct Server {
    process: Child,
    agent: Agent,
    base: String,
}

impl Server {
    fn start(settings: &[(&str, &str)]) -> Self {
        let model = env::var("TRANSCRIBE_TEST_MODEL").expect("set TRANSCRIBE_TEST_MODEL");
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let process = Command::new(env!("CARGO_BIN_EXE_transcribe-server"))
            .env("TRANSCRIBE_SERVER_MODEL", model)
            .env("TRANSCRIBE_SERVER_HOST", "127.0.0.1")
            .env("TRANSCRIBE_SERVER_PORT", port.to_string())
            .env("TRANSCRIBE_SERVER_KEEP_PERIOD", "0")
            .envs(settings.iter().copied())
            .spawn()
            .unwrap();
        let mut server = Self {
            process,
            agent: Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into(),
            base: format!("http://127.0.0.1:{port}/v1"),
        };
        server.wait_until_ready();
        server
    }

    /// The socket accepts connections before the model is loaded, so this waits for a reply.
    fn wait_until_ready(&mut self) {
        let started = Instant::now();
        while self
            .agent
            .get(format!("{}/models", self.base))
            .call()
            .is_err()
        {
            if let Some(status) = self.process.try_wait().unwrap() {
                panic!("the server stopped at startup: {status}");
            }
            assert!(
                started.elapsed() < STARTUP_LIMIT,
                "the server did not start"
            );
            thread::sleep(Duration::from_millis(100));
        }
    }

    fn post(&self, field: &str, content: &[u8]) -> (u16, Value) {
        let head = format!(
            "--XBOUNDARYX\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nany\r\n\
             --XBOUNDARYX\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"dictation.wav\"\r\n\
             Content-Type: audio/wav\r\n\r\n"
        );
        let body = [head.as_bytes(), content, b"\r\n--XBOUNDARYX--\r\n"].concat();
        let mut response = self
            .agent
            .post(format!("{}/audio/transcriptions", self.base))
            .header("Content-Type", "multipart/form-data; boundary=XBOUNDARYX")
            .send(&body)
            .unwrap();
        (
            response.status().as_u16(),
            response.body_mut().read_json().unwrap(),
        )
    }

    fn transcribe(&self, wav: &[u8]) -> String {
        let (status, body) = self.post("file", wav);
        assert_eq!(status, 200, "{body}");
        body["text"].as_str().unwrap().to_owned()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn silence(sample_rate: u32, samples: u32) -> Vec<u8> {
    let bytes = samples * 2;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes()));
    wav.extend(
        [sample_rate, sample_rate * 2]
            .iter()
            .flat_map(|v| v.to_le_bytes()),
    );
    wav.extend([2u16, 16].iter().flat_map(|v| v.to_le_bytes()));
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    wav.resize(wav.len() + bytes as usize, 0);
    wav
}

fn error_message(body: &Value) -> &str {
    body["error"]["message"].as_str().unwrap()
}

#[test]
#[ignore = "needs TRANSCRIBE_TEST_MODEL"]
fn transcribes_and_reports_errors() {
    let server = Server::start(&[]);

    let text = server.transcribe(JFK);
    assert!(text.to_lowercase().contains(QUOTE), "{text}");
    assert!(!text.ends_with('.'), "{text}");

    assert_eq!(server.transcribe(&silence(16_000, 0)), "");
    assert_eq!(server.transcribe(&silence(16_000, 800)), "");

    let (status, body) = server.post("file", &silence(44_100, 44_100));
    assert_eq!(status, 400);
    assert!(error_message(&body).contains("16 kHz"), "{body}");

    let (status, body) = server.post("file", b"not audio");
    assert_eq!(status, 400);
    assert!(error_message(&body).contains("WAV"), "{body}");

    let (status, body) = server.post("audio", JFK);
    assert_eq!(status, 400);
    assert!(error_message(&body).contains("file field"), "{body}");

    let mut models = server
        .agent
        .get(format!("{}/models", server.base))
        .call()
        .unwrap();
    let models: Value = models.body_mut().read_json().unwrap();
    assert!(!models["data"][0]["id"].as_str().unwrap().is_empty());
}

#[test]
#[ignore = "needs TRANSCRIBE_TEST_MODEL"]
fn serves_parallel_requests() {
    let server = Server::start(&[]);
    thread::scope(|scope| {
        let requests: Vec<_> = (0..3)
            .map(|_| scope.spawn(|| server.transcribe(JFK)))
            .collect();
        for request in requests {
            let text = request.join().unwrap();
            assert!(text.to_lowercase().contains(QUOTE), "{text}");
        }
    });
}

#[test]
#[ignore = "needs TRANSCRIBE_TEST_MODEL"]
fn keeps_the_final_period_when_asked() {
    let server = Server::start(&[("TRANSCRIBE_SERVER_KEEP_PERIOD", "1")]);
    let text = server.transcribe(JFK);
    assert!(text.ends_with('.'), "{text}");
}

#[test]
#[ignore = "needs TRANSCRIBE_TEST_MODEL"]
fn serves_the_page() {
    let server = Server::start(&[]);
    let root = server.base.strip_suffix("v1").unwrap();
    let mut page = server.agent.get(root).call().unwrap();
    assert_eq!(page.status(), 200);
    assert_eq!(page.headers()["content-type"], "text/html; charset=utf-8");
    assert!(
        page.body_mut()
            .read_to_string()
            .unwrap()
            .contains("<title>transcribe-server")
    );
}

#[cfg(unix)]
#[test]
#[ignore = "needs TRANSCRIBE_TEST_MODEL"]
fn stops_cleanly_on_sigterm() {
    let mut server = Server::start(&[]);
    let pid = server.process.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-TERM", &pid])
            .status()
            .unwrap()
            .success()
    );
    assert!(server.process.wait().unwrap().success());
}
