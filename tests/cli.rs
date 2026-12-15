//! Startup behaviour that needs no model.

use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn workdir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::create_dir_all(&dir).unwrap();
    // An empty file stops the lookup from reaching a .env further up.
    fs::write(dir.join(".env"), "").unwrap();
    dir
}

fn server(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_transcribe-server"));
    command.current_dir(dir);
    for name in ["MODEL", "HOST", "PORT", "KEEP_PERIOD"] {
        command.env_remove(format!("TRANSCRIBE_SERVER_{name}"));
    }
    command.env_remove("HOST").env_remove("PORT");
    command
}

fn assert_fails_with(output: &Output, message: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains(message), "{stderr}");
}

#[test]
fn prints_its_version() {
    let output = server(&workdir("version"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        concat!("transcribe-server ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn refuses_unknown_arguments() {
    let output = server(&workdir("argument")).arg("--nope").output().unwrap();
    assert_fails_with(&output, "unknown argument --nope");
}

#[test]
fn requires_a_model() {
    let output = server(&workdir("no-model")).output().unwrap();
    assert_fails_with(&output, "no model: pass --model");
}

#[test]
fn reads_settings_from_dotenv() {
    let dir = workdir("dotenv");
    let settings = "TRANSCRIBE_SERVER_PORT=0\nTRANSCRIBE_SERVER_MODEL=\"no such model.gguf\"\n";
    fs::write(dir.join(".env"), settings).unwrap();
    assert_fails_with(&server(&dir).output().unwrap(), "no such model.gguf");
}

#[test]
fn refuses_a_bad_port() {
    let output = server(&workdir("bad-port"))
        .env("TRANSCRIBE_SERVER_MODEL", "model.gguf")
        .env("TRANSCRIBE_SERVER_PORT", "99999")
        .output()
        .unwrap();
    assert_fails_with(&output, "TRANSCRIBE_SERVER_PORT");
}

#[test]
fn refuses_a_taken_port() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let output = server(&workdir("taken-port"))
        .env("TRANSCRIBE_SERVER_MODEL", "model.gguf")
        .env(
            "TRANSCRIBE_SERVER_PORT",
            taken.local_addr().unwrap().port().to_string(),
        )
        .output()
        .unwrap();
    assert_fails_with(&output, "cannot listen on");
}

#[test]
fn reads_the_plain_host_and_port() {
    // 203.0.113.0/24 is reserved for documentation, so no machine has this address.
    let output = server(&workdir("plain-names"))
        .env("TRANSCRIBE_SERVER_MODEL", "model.gguf")
        .env("HOST", "203.0.113.1")
        .env("PORT", "8123")
        .output()
        .unwrap();
    assert_fails_with(&output, "cannot listen on 203.0.113.1:8123");
}

#[test]
fn prefers_the_prefixed_host_and_port() {
    let output = server(&workdir("prefixed-names"))
        .env("TRANSCRIBE_SERVER_MODEL", "no such model.gguf")
        .env("TRANSCRIBE_SERVER_HOST", "127.0.0.1")
        .env("TRANSCRIBE_SERVER_PORT", "0")
        .env("HOST", "203.0.113.1")
        .env("PORT", "99999")
        .output()
        .unwrap();
    assert_fails_with(&output, "no such model.gguf");
}

#[test]
fn prefers_the_model_argument() {
    let output = server(&workdir("model-argument"))
        .args(["--model", "from argument.gguf"])
        .env("TRANSCRIBE_SERVER_MODEL", "from environment.gguf")
        .env("TRANSCRIBE_SERVER_PORT", "0")
        .output()
        .unwrap();
    assert_fails_with(&output, "from argument.gguf");
}

#[test]
fn refuses_a_model_argument_without_a_path() {
    let output = server(&workdir("no-path")).arg("--model").output().unwrap();
    assert_fails_with(&output, "--model needs a path");
}
