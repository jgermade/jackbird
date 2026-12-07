//! A server's API asked natively (RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md, P5 step 5): the
//! engine's [`Effect::Service`] run here, as `src/lib/account.ts` runs it in a browser. Each server
//! is asked at its address (`https://music.example.org/api/…`), its session sent as a bearer token
//! kept here by server, and the token an answer brings kept (signing in) or forgotten (signing
//! out). The page keeps the tokens of its own requests (a root's songs), so whoever embeds the
//! host tells it the tokens it has ([`Sessions::set`]) and hears the ones kept here
//! ([`KeptToken`], in what is sent).
//!
//! A request that changes something carries the server's own origin: the service refuses a change
//! with no origin and no session (the first steps of signing in), which only its page could make.

use jackbird_ui_engine::library::{Outcome, TokenUse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

/// How long a request may take, all told.
const TIMEOUT: Duration = Duration::from_secs(60);

/// A token kept (or, none, forgotten) for a server: whoever embeds the host keeps it too.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KeptToken {
    /// The server's address.
    pub server: String,
    /// The session's token; none, forgotten.
    pub token: Option<String>,
}

/// The sessions' tokens, by server.
#[derive(Default)]
pub struct Sessions {
    tokens: Mutex<HashMap<String, String>>,
}

/// What asking a server gave.
pub struct Asked {
    /// The engine's outcome.
    pub outcome: Outcome,
    /// The token kept or forgotten, if it changed.
    pub kept: Option<KeptToken>,
    /// The server asks to sign in or pick a profile first (a 401 saying so): the account hears.
    pub unauthorized: bool,
}

/// Whether the host asks this server itself: one with an address (none is the page's own origin,
/// which only the page reaches).
pub fn served_here(server: &str) -> bool {
    server.starts_with("http://") || server.starts_with("https://")
}

/// A server's address, without the slash it may end with.
pub(crate) fn clean(server: &str) -> &str {
    server.trim_end_matches('/')
}

/// The origin of a server's address (`https://host:port`).
fn origin_of(server: &str) -> &str {
    let after = server.find("://").map_or(0, |at| at + 3);
    server[after..]
        .find('/')
        .map_or(server, |slash| &server[..after + slash])
}

impl Sessions {
    /// The token of a server, as the embedder has it (none: forgotten).
    pub fn set(&self, server: &str, token: Option<String>) {
        let mut tokens = self.tokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match token.filter(|token| !token.is_empty()) {
            Some(token) => tokens.insert(clean(server).to_string(), token),
            None => tokens.remove(clean(server)),
        };
    }

    /// The token of a server, if one is kept.
    pub fn get(&self, server: &str) -> Option<String> {
        let tokens = self.tokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        tokens.get(clean(server)).cloned()
    }

    /// Asks a server (after `delay_ms`): `body` posted as JSON, or a GET without one.
    pub fn ask(&self, server: &str, path: &str, body: Option<Value>, token: TokenUse, delay_ms: f64) -> Asked {
        if delay_ms > 0.0 {
            thread::sleep(Duration::from_millis(delay_ms as u64));
        }
        let server = clean(server);
        // A token is asked for: the answer brings one (the host always sends sessions as tokens).
        let body = match (token, body) {
            (TokenUse::Ask, Some(Value::Object(mut fields))) => {
                fields.insert("token".into(), Value::Bool(true));
                Some(Value::Object(fields))
            }
            (_, body) => body,
        };
        let (outcome, unauthorized) = request(server, path, body, self.get(server));
        let mut kept = None;
        if let Outcome::Answered { json } = &outcome
            && matches!(token, TokenUse::Ask | TokenUse::Keep)
            && let Some(got) = json.get("token").and_then(Value::as_str).filter(|got| !got.is_empty())
        {
            self.set(server, Some(got.to_string()));
            kept = Some(KeptToken {
                server: server.to_string(),
                token: Some(got.to_string()),
            });
        }
        if token == TokenUse::Forget {
            self.set(server, None);
            kept = Some(KeptToken {
                server: server.to_string(),
                token: None,
            });
        }
        Asked {
            outcome,
            kept,
            unauthorized,
        }
    }
}

fn failed(code: &str, message: impl Into<String>) -> Outcome {
    Outcome::Failed {
        code: code.into(),
        message: message.into(),
    }
}

/// What a request sends.
#[derive(Clone)]
pub(crate) enum Send {
    /// A GET.
    Get,
    /// A POST with this JSON (compact: ureq's `send_json` writes it pretty).
    Json(Value),
    /// A POST with these bytes.
    Bytes(Vec<u8>),
}

/// A request a server refused, or that did not reach it.
pub struct Refused {
    /// The server's code (`io`: no answer, or none given).
    pub code: String,
    /// Why, as the server says it.
    pub message: String,
    /// The server asks to sign in or pick a profile first (a 401 saying so).
    pub unauthorized: bool,
}

impl Refused {
    /// As the engine hears it.
    pub fn outcome(self) -> Outcome {
        failed(&self.code, self.message)
    }
}

/// One request to `{server}/api/{path}`, with the session's token if one is given: the answer's
/// bytes.
pub(crate) fn call(server: &str, path: &str, send: Send, token: Option<&str>) -> Result<Vec<u8>, Refused> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let server = clean(server);
    let url = format!("{server}/api/{path}");
    let authorization = token.map(|token| format!("Bearer {token}"));
    let answer = match send {
        Send::Get => {
            let mut asked = agent.get(&url);
            if let Some(authorization) = &authorization {
                asked = asked.header("authorization", authorization);
            }
            asked.call()
        }
        Send::Json(_) | Send::Bytes(_) => {
            let mut asked = agent.post(&url).header("origin", origin_of(server));
            if let Some(authorization) = &authorization {
                asked = asked.header("authorization", authorization);
            }
            match send {
                Send::Json(body) => asked
                    .header("content-type", "application/json")
                    .send(serde_json::to_vec(&body).unwrap_or_default()),
                Send::Bytes(bytes) => asked.header("content-type", "application/octet-stream").send(bytes),
                Send::Get => unreachable!(),
            }
        }
    };
    answered(answer)
}

/// The answer's bytes, or the server's refusal (its code and message; `io` when it was not
/// reached).
fn answered(answer: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Vec<u8>, Refused> {
    let mut response = match answer {
        Ok(response) => response,
        Err(error) => {
            return Err(Refused {
                code: "io".into(),
                message: error.to_string(),
                unauthorized: false,
            });
        }
    };
    let status = response.status();
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MOST_BYTES)
        .read_to_vec()
        .map_err(|error| Refused {
            code: "io".into(),
            message: error.to_string(),
            unauthorized: false,
        })?;
    if status.is_success() {
        return Ok(bytes);
    }
    let json: Option<Value> = serde_json::from_slice(&bytes).ok();
    let field = |name: &str| json.as_ref().and_then(|json| json[name].as_str()).map(String::from);
    let code = field("code").unwrap_or_else(|| "io".into());
    let message = field("message")
        .unwrap_or_else(|| format!("{} {}", status.as_u16(), status.canonical_reason().unwrap_or_default()));
    let unauthorized = status.as_u16() == 401 && (code == "signin" || code == "profile");
    Err(Refused {
        code,
        message,
        unauthorized,
    })
}

/// A file of this device sent to `{server}/api/{path}` as its body, streamed with its length (the
/// service's quota reads it), with the session's token if one is given; `sent` hears how many of
/// its bytes have gone as they go. The answer's bytes.
pub(crate) fn upload(
    server: &str,
    path: &str,
    file: &Path,
    token: Option<&str>,
    sent: &mut dyn FnMut(u64),
) -> Result<Vec<u8>, Refused> {
    let io = |error: std::io::Error| Refused {
        code: "io".into(),
        message: error.to_string(),
        unauthorized: false,
    };
    let opened = std::fs::File::open(file).map_err(io)?;
    let length = opened.metadata().map_err(io)?.len();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(20)))
        .build()
        .into();
    let server = clean(server);
    let mut asked = agent
        .post(format!("{server}/api/{path}"))
        .header("origin", origin_of(server))
        .header("content-type", "application/octet-stream")
        .header("content-length", length.to_string())
        // Its answer awaited before the bytes go: a refusal (the quota) is heard whole, not cut
        // by the server closing on a song it did not read.
        .header("expect", "100-continue");
    if let Some(token) = token {
        asked = asked.header("authorization", format!("Bearer {token}"));
    }
    let mut reading = Counted {
        inner: opened,
        count: 0,
        sent,
    };
    answered(asked.send(ureq::SendBody::from_reader(&mut reading)))
}

/// A reader telling how many bytes it has given.
struct Counted<'a, R> {
    inner: R,
    count: u64,
    sent: &'a mut dyn FnMut(u64),
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(into)?;
        self.count += read as u64;
        (self.sent)(self.count);
        Ok(read)
    }
}

/// How large an answer may be (a song, downloaded to be played).
const MOST_BYTES: u64 = 1 << 31;

/// One request; the outcome, and whether the server asks to sign in first.
fn request(server: &str, path: &str, body: Option<Value>, token: Option<String>) -> (Outcome, bool) {
    let send = body.map_or(Send::Get, Send::Json);
    match call(server, path, send, token.as_deref()) {
        // No content (204), or not JSON: answered with nothing.
        Ok(bytes) => (
            Outcome::Answered {
                json: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            },
            false,
        ),
        Err(refused) => {
            let unauthorized = refused.unauthorized;
            (refused.outcome(), unauthorized)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{Receiver, channel};

    /// A server answering each request with the next `(status, body)`; what it was asked, heard.
    fn server(answers: Vec<(u16, &'static str)>) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (heard, hear) = channel();
        thread::spawn(move || {
            for (status, body) in answers {
                let (stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream);
                let mut asked = String::new();
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    if line == "\r\n" {
                        break;
                    }
                    asked.push_str(&line);
                }
                if asked.to_ascii_lowercase().contains("expect: 100-continue") {
                    reader.get_mut().write_all(b"HTTP/1.1 100 Continue\r\n\r\n").unwrap();
                }
                let mut sent = vec![0; length];
                reader.read_exact(&mut sent).unwrap();
                asked.push_str(&String::from_utf8(sent).unwrap());
                heard.send(asked.to_ascii_lowercase()).unwrap();
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                reader.get_mut().write_all(reply.as_bytes()).unwrap();
            }
        });
        (address, hear)
    }

    #[test]
    fn a_session_is_asked_for_kept_sent_and_forgotten() {
        let (address, hear) = server(vec![
            (200, r#"{"token":"t1","me":{"id":1}}"#),
            (200, r#"{"id":1}"#),
            (401, r#"{"code":"signin","message":"Sign in"}"#),
            (204, ""),
        ]);
        let sessions = Sessions::default();
        let body = Some(serde_json::json!({ "code": "123" }));
        let asked = sessions.ask(&format!("{address}/"), "auth/check", body, TokenUse::Ask, 0.0);
        let heard = hear.recv().unwrap();
        assert!(heard.starts_with("post /api/auth/check "), "{heard}");
        assert!(
            heard.contains(&format!("origin: {address}")) && heard.contains(r#""token":true"#),
            "{heard}"
        );
        assert!(matches!(asked.outcome, Outcome::Answered { .. }));
        let kept = KeptToken {
            server: address.clone(),
            token: Some("t1".into()),
        };
        assert_eq!(asked.kept, Some(kept));

        let asked = sessions.ask(&address, "me", None, TokenUse::Send, 0.0);
        let heard = hear.recv().unwrap();
        assert!(heard.starts_with("get /api/me ") && heard.contains("authorization: bearer t1"));
        assert_eq!(
            asked.outcome,
            Outcome::Answered {
                json: serde_json::json!({ "id": 1 })
            }
        );
        assert!(asked.kept.is_none());

        let asked = sessions.ask(&address, "me", None, TokenUse::Send, 0.0);
        hear.recv().unwrap();
        assert!(asked.unauthorized);
        assert_eq!(asked.outcome, failed("signin", "Sign in"));

        let asked = sessions.ask(
            &address,
            "auth/signout",
            Some(serde_json::json!({})),
            TokenUse::Forget,
            0.0,
        );
        hear.recv().unwrap();
        assert_eq!(asked.outcome, Outcome::Answered { json: Value::Null });
        assert_eq!(asked.kept.and_then(|kept| kept.token), None);
        assert_eq!(sessions.get(&address), None);
    }

    #[test]
    fn a_song_is_uploaded_streamed_with_its_length_and_how_much_has_gone_heard() {
        let (address, hear) = server(vec![(200, r#"{"result":"added","path":"A/one.mp3"}"#)]);
        let file = std::env::temp_dir().join(format!("jackbird-upload-{}.mp3", std::process::id()));
        std::fs::write(&file, b"ID3 the song's bytes").unwrap();
        let mut heard = Vec::new();
        let answer = upload(
            &address,
            "library/upload?path=A%2Fone.mp3",
            &file,
            Some("t1"),
            &mut |sent| heard.push(sent),
        );
        let asked = hear.recv().unwrap();
        assert!(
            asked.starts_with("post /api/library/upload?path=a%2fone.mp3 "),
            "{asked}"
        );
        assert!(
            asked.contains("content-length: 20\r\n"),
            "its length, not chunked: {asked}"
        );
        assert!(asked.contains("expect: 100-continue"), "{asked}");
        assert!(asked.contains("content-type: application/octet-stream"), "{asked}");
        assert!(asked.contains("authorization: bearer t1") && asked.contains(&format!("origin: {address}")));
        assert!(asked.ends_with("id3 the song's bytes"), "{asked}");
        assert_eq!(heard.last(), Some(&20));
        let answer: Value = serde_json::from_slice(&answer.ok().unwrap()).unwrap();
        assert_eq!(answer["result"], "added");
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn an_upload_refused_before_its_bytes_are_taken_is_heard_as_refused() {
        // The quota: the service answers before it reads the song (one larger than a socket holds).
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
            }
            let body = r#"{"code":"quota","message":"Over the quota"}"#;
            let reply = format!(
                "HTTP/1.1 403 Forbidden\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            reader.get_mut().write_all(reply.as_bytes()).unwrap();
            // Closed with the song unread: it was never sent, the answer awaited first.
        });
        let file = std::env::temp_dir().join(format!("jackbird-upload-large-{}.flac", std::process::id()));
        std::fs::write(&file, vec![7u8; 8 << 20]).unwrap();
        let refused = upload(&address, "library/upload?path=x.flac", &file, None, &mut |_| {})
            .err()
            .unwrap();
        assert_eq!(
            (refused.code.as_str(), refused.message.as_str()),
            ("quota", "Over the quota")
        );
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn a_server_not_there_fails_as_io() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let asked = Sessions::default().ask(&address, "info", None, TokenUse::Send, 0.0);
        assert!(matches!(asked.outcome, Outcome::Failed { code, .. } if code == "io"));
    }

    #[test]
    fn an_origin_is_its_address_without_a_path() {
        assert_eq!(origin_of("https://music.example.org"), "https://music.example.org");
        assert_eq!(origin_of("http://127.0.0.1:4646/x"), "http://127.0.0.1:4646");
        assert!(served_here("http://127.0.0.1:4646") && !served_here(""));
    }
}
