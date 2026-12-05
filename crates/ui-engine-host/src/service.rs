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
fn clean(server: &str) -> &str {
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

/// One request; the outcome, and whether the server asks to sign in first.
fn request(server: &str, path: &str, body: Option<Value>, token: Option<String>) -> (Outcome, bool) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let url = format!("{server}/api/{path}");
    let authorization = token.map(|token| format!("Bearer {token}"));
    let answer = match body {
        None => {
            let mut asked = agent.get(&url);
            if let Some(authorization) = &authorization {
                asked = asked.header("authorization", authorization);
            }
            asked.call()
        }
        Some(body) => {
            let mut asked = agent.post(&url).header("origin", origin_of(server));
            if let Some(authorization) = &authorization {
                asked = asked.header("authorization", authorization);
            }
            // Compact (ureq's `send_json` writes it pretty).
            asked
                .header("content-type", "application/json")
                .send(serde_json::to_vec(&body).unwrap_or_default())
        }
    };
    let mut response = match answer {
        Ok(response) => response,
        Err(error) => return (failed("io", error.to_string()), false),
    };
    let status = response.status();
    let text = response.body_mut().read_to_string().unwrap_or_default();
    let json: Option<Value> = serde_json::from_str(&text).ok();
    if !status.is_success() {
        let field = |name: &str| json.as_ref().and_then(|json| json[name].as_str()).map(String::from);
        let code = field("code").unwrap_or_else(|| "io".into());
        let message = field("message")
            .unwrap_or_else(|| format!("{} {}", status.as_u16(), status.canonical_reason().unwrap_or_default()));
        let unauthorized = status.as_u16() == 401 && (code == "signin" || code == "profile");
        return (failed(&code, message), unauthorized);
    }
    // No content (204), or not JSON: answered with nothing.
    (
        Outcome::Answered {
            json: json.unwrap_or(Value::Null),
        },
        false,
    )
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
