//! The routes of people and signing in (S3): the state the interface starts from, picking a
//! profile, codes by email, sessions, the people and their roles, SMTP, the instance's settings,
//! and turning sign-in on (by a code to the owner's address) and off.

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::access::{
    Client, MEDIA_SECONDS, MediaGrant, caller, cleared_cookie, enabled, from_console, session_cookie, session_token,
};
use crate::auth::{CODE_SECONDS, Checked, attempt_id, six_digits};
use crate::config::Smtp;
use crate::mail::{self, Kind, compose};
use crate::people::{Person, Refusal, Role, normalize_email};
use crate::{Answer, ApiError, Service};

type Shared = State<Arc<Service>>;

pub(crate) fn refused(refusal: Refusal) -> ApiError {
    match refusal {
        Refusal::Taken => ApiError::new(StatusCode::CONFLICT, "taken", "that address is already someone's"),
        Refusal::LastOwner => ApiError::new(StatusCode::CONFLICT, "last-owner", "there must always be an owner"),
        Refusal::NotFound => ApiError::new(StatusCode::NOT_FOUND, "not-found", "no such person"),
        Refusal::Store(why) => ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "io", why),
    }
}

fn lang_or_english(lang: &Option<String>) -> &str {
    lang.as_deref().unwrap_or("en")
}

/// A person as the interface sees them.
fn shown(service: &Service, person: &Person) -> Value {
    json!({
        "id": person.id,
        "name": person.name,
        "email": person.email,
        "confirmed": person.confirmed,
        "role": person.role,
        "enabled": enabled(service, person),
        "quota": person.quota,
    })
}

/// Where the instance is reached, for emails.
fn site(service: &Service) -> String {
    let settings = service.settings();
    if settings.address.is_empty() {
        format!("http://localhost:{}", settings.port)
    } else {
        settings.address
    }
}

/// An answer that also signs in: the session's cookie, and its token when asked for (the
/// desktop app, which keeps it and sends it as a bearer).
pub(crate) fn signed_in(
    service: &Service,
    person: &Person,
    client: &Client,
    headers: &HeaderMap,
    token: bool,
) -> Answer<Response> {
    let agent = headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let session = service.store.start_session(person.id, agent).map_err(refused)?;
    let body = json!({ "me": shown(service, person), "token": token.then_some(&session) });
    Ok((
        [(header::SET_COOKIE, session_cookie(&session, client.secure))],
        Json(body),
    )
        .into_response())
}

/// Sends an email through the instance's SMTP.
async fn send(service: &Service, to: &str, email: mail::Email) -> Answer<()> {
    let smtp = service
        .settings()
        .smtp
        .ok_or_else(|| ApiError::new(StatusCode::CONFLICT, "smtp", "email is not set up yet"))?;
    service.mailer.send(&smtp, to, &email).await.map_err(|why| {
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            "smtp",
            format!("the email could not be sent: {why}"),
        )
    })
}

// ---------------------------------------------------------------------------------------------
// Open to anyone who reaches it.

async fn state(State(service): Shared, headers: HeaderMap) -> Json<Value> {
    let settings = service.settings();
    let me = caller(&service, &headers, None).filter(|_| !from_console(&service, &headers));
    // Open, the profiles to pick from; with sign-in, nobody's name to someone signed out.
    let profiles = (!settings.signin)
        .then(|| service.store.people().unwrap_or_default())
        .map(|people| {
            people
                .iter()
                .map(|person| json!({ "id": person.id, "name": person.name, "role": person.role }))
                .collect::<Vec<_>>()
        });
    Json(json!({
        "signin": settings.signin,
        "me": me.as_ref().map(|person| shown(&service, person)),
        "profiles": profiles,
        "smtp": settings.smtp.is_some(),
        "address": site(&service),
    }))
}

#[derive(Deserialize)]
struct Pick {
    id: i64,
    #[serde(default)]
    token: bool,
}

async fn pick_profile(
    State(service): Shared,
    Extension(client): Extension<Client>,
    headers: HeaderMap,
    Json(body): Json<Pick>,
) -> Answer<Response> {
    if service.settings().signin {
        return Err(ApiError::new(StatusCode::CONFLICT, "signin", "sign in instead"));
    }
    let person = service
        .store
        .person(body.id)
        .ok_or_else(|| refused(Refusal::NotFound))?;
    signed_in(&service, &person, &client, &headers, body.token)
}

#[derive(Deserialize)]
struct AskCode {
    email: String,
    lang: Option<String>,
}

/// What an attempt to sign in carries between asking for the code and typing it.
#[derive(Serialize, Deserialize)]
struct Attempt {
    id: String,
    person: i64,
    email: String,
}

fn limited(service: &Service, client: &Client, email: &str) -> Answer<()> {
    if !service.codes.by_ip.allow(&client.ip) || !service.codes.by_email.allow(email) {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "limit",
            "too many codes asked for: wait a few minutes",
        ));
    }
    Ok(())
}

async fn ask_code(
    State(service): Shared,
    Extension(client): Extension<Client>,
    Json(body): Json<AskCode>,
) -> Answer<Json<Value>> {
    if !service.settings().signin {
        return Err(ApiError::new(StatusCode::CONFLICT, "open", "sign-in is off"));
    }
    let email = normalize_email(&body.email);
    if !email.contains('@') {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "email",
            "not an email address",
        ));
    }
    limited(&service, &client, &email)?;
    let attempt = Attempt {
        id: attempt_id(),
        person: 0,
        email: email.clone(),
    };
    // Unknown addresses get the same answer, and no email: nobody learns who has an account.
    let person = service.store.person_by_email(&email);
    let attempt = Attempt {
        person: person.as_ref().map_or(0, |person| person.id),
        ..attempt
    };
    if person.is_some() {
        let code = six_digits();
        send(
            &service,
            &email,
            compose(Kind::SignIn, lang_or_english(&body.lang), &code, &site(&service), ""),
        )
        .await?;
        service.codes.add(&attempt.id, &code);
    }
    Ok(Json(
        json!({ "attempt": service.signer.sign("signin", &attempt, CODE_SECONDS) }),
    ))
}

#[derive(Deserialize)]
struct TypedCode {
    attempt: String,
    code: String,
    #[serde(default)]
    token: bool,
}

fn checked(service: &Service, attempt: &str, code: &str) -> Answer<()> {
    match service.codes.check(attempt, code) {
        Checked::Right => Ok(()),
        Checked::Wrong => Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "wrong",
            "that code is not right",
        )),
        Checked::Expired => Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "expired",
            "that code has expired or was tried too often: ask for a new one",
        )),
    }
}

async fn check_code(
    State(service): Shared,
    Extension(client): Extension<Client>,
    headers: HeaderMap,
    Json(body): Json<TypedCode>,
) -> Answer<Response> {
    let attempt: Attempt = service
        .signer
        .verify("signin", &body.attempt)
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "expired", "ask for a new code"))?;
    checked(&service, &attempt.id, &body.code)?;
    let person = service
        .store
        .person(attempt.person)
        .filter(|person| person.email.as_deref() == Some(attempt.email.as_str()))
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "expired", "ask for a new code"))?;
    // The first code is the sign-up: it confirms the address an owner or admin gave.
    service.store.confirm(person.id).map_err(refused)?;
    let person = service.store.person(person.id).unwrap_or(person);
    signed_in(&service, &person, &client, &headers, body.token)
}

async fn sign_out(State(service): Shared, Extension(client): Extension<Client>, headers: HeaderMap) -> Response {
    if let Some((session, _)) = session_token(&headers).and_then(|token| service.store.session(&token)) {
        service.store.end_session(session.id);
    }
    (
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, cleared_cookie(client.secure))],
    )
        .into_response()
}

/// Routes anyone who reaches the service may use.
pub fn open() -> Router<Arc<Service>> {
    Router::new()
        .route("/auth/state", get(state))
        .route("/auth/profile", post(pick_profile))
        .route("/auth/code", post(ask_code))
        .route("/auth/code/check", post(check_code))
        .route("/auth/signout", post(sign_out))
}

// ---------------------------------------------------------------------------------------------
// Everyone's own: their name, their sessions.

async fn me(State(service): Shared, Extension(person): Extension<Person>) -> Answer<Json<Value>> {
    let sessions = service.store.sessions_of(person.id).map_err(refused)?;
    let passkeys = service.store.passkeys_of(person.id).map_err(refused)?;
    Ok(Json(json!({
        "me": shown(&service, &person),
        "settings": person.settings,
        "sessions": sessions,
        "passkeys": passkeys,
    })))
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

pub(crate) fn valid_name(name: &str) -> Answer<String> {
    let name: String = name.trim().chars().take(64).collect();
    if name.is_empty() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "name",
            "a name is needed",
        ));
    }
    Ok(name)
}

async fn rename_me(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<Name>,
) -> Answer<StatusCode> {
    service
        .store
        .rename(person.id, &valid_name(&body.name)?)
        .map_err(refused)?;
    Ok(StatusCode::NO_CONTENT)
}

/// What changing one's address carries between asking for the code and typing it.
#[derive(Serialize, Deserialize)]
struct NewAddress {
    id: String,
    person: i64,
    email: String,
}

/// One's own address changed (2026-12-16). With sign-in off, at once; with it on, a code goes to
/// the new address first (`{ attempt }`), typed at `me/email/check`: the address one signs in
/// with is never one nobody confirmed. An address someone else has is refused.
async fn change_my_email(
    State(service): Shared,
    Extension(client): Extension<Client>,
    Extension(person): Extension<Person>,
    Json(body): Json<AskCode>,
) -> Answer<Response> {
    let email = normalize_email(&body.email);
    if !email.contains('@') {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "email",
            "not an email address",
        ));
    }
    if person.email.as_deref() == Some(email.as_str()) {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    if service
        .store
        .person_by_email(&email)
        .is_some_and(|other| other.id != person.id)
    {
        return Err(refused(Refusal::Taken));
    }
    if !service.settings().signin {
        service.store.set_email(person.id, Some(&email)).map_err(refused)?;
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    limited(&service, &client, &email)?;
    let attempt = NewAddress {
        id: attempt_id(),
        person: person.id,
        email: email.clone(),
    };
    let code = six_digits();
    send(
        &service,
        &email,
        compose(
            Kind::NewAddress,
            lang_or_english(&body.lang),
            &code,
            &site(&service),
            "",
        ),
    )
    .await?;
    service.codes.add(&attempt.id, &code);
    Ok(Json(json!({ "attempt": service.signer.sign("email", &attempt, CODE_SECONDS) })).into_response())
}

#[derive(Deserialize)]
struct AddressCode {
    attempt: String,
    code: String,
}

/// The code sent to one's new address, typed: it is one's address now, confirmed.
async fn check_my_email(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<AddressCode>,
) -> Answer<StatusCode> {
    let attempt: NewAddress = service
        .signer
        .verify("email", &body.attempt)
        .filter(|attempt: &NewAddress| attempt.person == person.id)
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "expired", "ask for a new code"))?;
    checked(&service, &attempt.id, &body.code)?;
    service
        .store
        .set_email(person.id, Some(&attempt.email))
        .map_err(refused)?;
    service.store.confirm(person.id).map_err(refused)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Id {
    id: i64,
}

async fn end_session(State(service): Shared, Extension(person): Extension<Person>, Json(body): Json<Id>) -> StatusCode {
    service.store.end_session_of(person.id, body.id);
    StatusCode::NO_CONTENT
}

// Keys for other apps (OpenSubsonic's `apiKey`, E6's spike): made, listed and removed by their
// person; the key itself is shown once.

async fn my_keys(State(service): Shared, Extension(person): Extension<Person>) -> Answer<Json<Value>> {
    let keys = service.store.keys_of(person.id).map_err(refused)?;
    Ok(Json(json!(keys)))
}

#[derive(Deserialize)]
struct NewKey {
    name: String,
}

async fn add_key(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<NewKey>,
) -> Answer<Json<Value>> {
    if body.name.trim().is_empty() {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "name", "a key needs a name"));
    }
    let (made, key) = service.store.add_key(person.id, &body.name).map_err(refused)?;
    Ok(Json(json!({ "key": made, "secret": key })))
}

async fn remove_key(State(service): Shared, Extension(person): Extension<Person>, Json(body): Json<Id>) -> StatusCode {
    service.store.remove_key(person.id, body.id);
    StatusCode::NO_CONTENT
}

async fn media_token(State(service): Shared, Extension(person): Extension<Person>) -> Json<Value> {
    let grant = MediaGrant { person: person.id };
    Json(json!({ "t": service.signer.sign("media", &grant, MEDIA_SECONDS) }))
}

#[derive(Deserialize)]
struct MySettings {
    theme: Option<String>,
    language: Option<String>,
    mine: Option<bool>,
    /// The whole list, as the interface has it now.
    #[serde(rename = "smartLists")]
    smart_lists: Option<Vec<crate::people::SmartList>>,
}

/// Smart lists to keep: each named and with a search, not too long, one of each name, not too
/// many (the first ones).
fn kept_smart_lists(lists: Vec<crate::people::SmartList>) -> Vec<crate::people::SmartList> {
    use crate::people::{SMART_LISTS, SMART_TEXT, SmartList};
    let mut kept: Vec<SmartList> = Vec::new();
    for list in lists {
        let (name, query) = (list.name.trim(), list.query.trim());
        let fits = |text: &str| !text.is_empty() && text.chars().count() <= SMART_TEXT;
        if fits(name) && fits(query) && !kept.iter().any(|one| one.name == name) {
            kept.push(SmartList {
                name: name.to_owned(),
                query: query.to_owned(),
            });
        }
        if kept.len() == SMART_LISTS {
            break;
        }
    }
    kept
}

/// Changes one's settings (F3): what is not given stays.
async fn set_my_settings(
    State(service): Shared,
    Extension(person): Extension<Person>,
    Json(body): Json<MySettings>,
) -> Answer<Json<crate::people::Settings>> {
    let mut settings = person.settings.clone();
    if let Some(theme) = body.theme.filter(|theme| matches!(theme.as_str(), "light" | "dark")) {
        settings.theme = Some(theme);
    }
    if let Some(language) = body.language.filter(|language| language.len() <= 8) {
        settings.language = Some(language);
    }
    if let Some(mine) = body.mine {
        settings.mine = mine;
    }
    if let Some(lists) = body.smart_lists {
        settings.smart_lists = Some(kept_smart_lists(lists));
    }
    service.store.set_settings(person.id, &settings).map_err(refused)?;
    Ok(Json(settings))
}

/// Routes of everyone with a place in the instance (listeners and up).
pub fn own() -> Router<Arc<Service>> {
    Router::new()
        .route("/me/settings", post(set_my_settings))
        .route("/me", get(me).post(rename_me))
        .route("/me/email", post(change_my_email))
        .route("/me/email/check", post(check_my_email))
        .route("/me/sessions/end", post(end_session))
        .route("/media/token", get(media_token))
        .route("/me/keys", get(my_keys).post(add_key))
        .route("/me/keys/remove", post(remove_key))
}

// ---------------------------------------------------------------------------------------------
// Admins and owners: the people, the log, SMTP.

/// Whether `actor` may add, change or remove someone with `role` (admins up to editor).
fn may_manage(actor: &Person, role: Role) -> bool {
    actor.role == Role::Owner || (actor.role == Role::Admin && role <= Role::Editor)
}

fn not_allowed() -> ApiError {
    ApiError::new(StatusCode::FORBIDDEN, "role", "only an owner may do that")
}

async fn people(State(service): Shared) -> Answer<Json<Vec<Value>>> {
    let people = service.store.people().map_err(refused)?;
    Ok(Json(people.iter().map(|person| shown(&service, person)).collect()))
}

#[derive(Deserialize)]
struct NewPerson {
    name: String,
    email: Option<String>,
    role: String,
    lang: Option<String>,
}

fn role_of(name: &str) -> Answer<Role> {
    Role::parse(name).ok_or_else(|| ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "role", "no such role"))
}

/// Invites someone to an instance with sign-in on; whether the email left.
async fn invite(service: &Service, by: &Person, email: &str, lang: &str) -> bool {
    service.settings().signin
        && send(
            service,
            email,
            compose(Kind::Invitation, lang, "", &site(service), &by.name),
        )
        .await
        .is_ok()
}

async fn add_person(
    State(service): Shared,
    Extension(actor): Extension<Person>,
    Extension(client): Extension<Client>,
    headers: HeaderMap,
    Json(body): Json<NewPerson>,
) -> Answer<Response> {
    let role = role_of(&body.role)?;
    if !may_manage(&actor, role) {
        return Err(not_allowed());
    }
    let email = body
        .email
        .as_deref()
        .map(normalize_email)
        .filter(|email| !email.is_empty());
    if service.settings().signin && email.is_none() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "email",
            "with sign-in on, people are invited by email",
        ));
    }
    if email.as_deref().is_some_and(|email| !email.contains('@')) {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "email",
            "not an email address",
        ));
    }
    let person = service
        .store
        .add(&valid_name(&body.name)?, email.as_deref(), role)
        .map_err(refused)?;
    let invited = match &email {
        Some(email) => invite(&service, &actor, email, lang_or_english(&body.lang)).await,
        None => false,
    };
    let mut answer = json!({ "person": shown(&service, &person), "invited": invited });
    // The one person of an open instance had no session (they were everyone): with a second
    // person, they keep being themselves through one, made now (its token for the desktop app).
    if session_token(&headers).is_none() && !from_console(&service, &headers) {
        let agent = headers
            .get(header::USER_AGENT)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");
        let session = service.store.start_session(actor.id, agent).map_err(refused)?;
        answer["token"] = json!(session);
        return Ok((
            [(header::SET_COOKIE, session_cookie(&session, client.secure))],
            Json(answer),
        )
            .into_response());
    }
    Ok(Json(answer).into_response())
}

#[derive(Deserialize)]
struct Change {
    id: i64,
    name: Option<String>,
    /// An email to set; empty to take it away.
    email: Option<String>,
    role: Option<String>,
    lang: Option<String>,
    /// A quota in bytes; `null` takes it away; left out, it stays.
    #[serde(default, deserialize_with = "present")]
    quota: Option<Value>,
}

/// A field that is there, even as `null` (which serde would read as not there).
fn present<'de, D: serde::Deserializer<'de>>(field: D) -> Result<Option<Value>, D::Error> {
    <Value as Deserialize>::deserialize(field).map(Some)
}

async fn change_person(
    State(service): Shared,
    Extension(actor): Extension<Person>,
    Json(body): Json<Change>,
) -> Answer<Json<Value>> {
    let target = service
        .store
        .person(body.id)
        .ok_or_else(|| refused(Refusal::NotFound))?;
    if !may_manage(&actor, target.role) {
        return Err(not_allowed());
    }
    if let Some(name) = &body.name {
        service.store.rename(target.id, &valid_name(name)?).map_err(refused)?;
    }
    let mut invited = false;
    if let Some(email) = &body.email {
        let email = normalize_email(email);
        if !email.is_empty() && !email.contains('@') {
            return Err(ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "email",
                "not an email address",
            ));
        }
        if service.settings().signin && email.is_empty() {
            return Err(ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "email",
                "with sign-in on, an email is needed",
            ));
        }
        if target.email.as_deref() != Some(email.as_str()) {
            service
                .store
                .set_email(
                    target.id,
                    Some(&email).filter(|email| !email.is_empty()).map(String::as_str),
                )
                .map_err(refused)?;
            if service.settings().signin {
                // A new address is confirmed again; until then, its sessions end.
                service.store.end_sessions_of(target.id);
                invited = invite(&service, &actor, &email, lang_or_english(&body.lang)).await;
            }
        }
    }
    if let Some(role) = &body.role {
        let role = role_of(role)?;
        if !may_manage(&actor, role) {
            return Err(not_allowed());
        }
        service.store.set_role(target.id, role).map_err(refused)?;
    }
    if let Some(quota) = &body.quota {
        let bytes = match quota {
            Value::Null => None,
            other => Some(other.as_u64().filter(|bytes| *bytes > 0).ok_or_else(|| {
                ApiError::new(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "quota",
                    "a quota is a number of bytes",
                )
            })?),
        };
        service.store.set_quota(target.id, bytes).map_err(refused)?;
    }
    let person = service
        .store
        .person(target.id)
        .ok_or_else(|| refused(Refusal::NotFound))?;
    Ok(Json(json!({ "person": shown(&service, &person), "invited": invited })))
}

async fn remove_person(
    State(service): Shared,
    Extension(actor): Extension<Person>,
    Json(body): Json<Id>,
) -> Answer<StatusCode> {
    let target = service
        .store
        .person(body.id)
        .ok_or_else(|| refused(Refusal::NotFound))?;
    if !may_manage(&actor, target.role) {
        return Err(not_allowed());
    }
    service.store.remove(target.id).map_err(refused)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Limit {
    limit: Option<u32>,
}

async fn log(State(service): Shared, Query(limit): Query<Limit>) -> Answer<Json<Value>> {
    let changes = service
        .store
        .changes(limit.limit.unwrap_or(200).min(1000))
        .map_err(refused)?;
    Ok(Json(json!(changes)))
}

/// SMTP as the interface sees it: everything but the password, which it can only replace.
fn smtp_shown(smtp: Option<&Smtp>) -> Value {
    smtp.map_or(Value::Null, |smtp| {
        json!({
            "host": smtp.host,
            "port": smtp.port,
            "security": smtp.security,
            "username": smtp.username,
            "from": smtp.from,
            "password": !smtp.password.is_empty(),
        })
    })
}

async fn smtp(State(service): Shared) -> Json<Value> {
    Json(smtp_shown(service.settings().smtp.as_ref()))
}

#[derive(Deserialize)]
struct SmtpChange {
    host: String,
    port: u16,
    security: String,
    #[serde(default)]
    username: String,
    /// A new password; absent keeps the one there is.
    password: Option<String>,
    #[serde(default)]
    from: String,
}

async fn set_smtp(State(service): Shared, Json(body): Json<SmtpChange>) -> Answer<Json<Value>> {
    if body.host.trim().is_empty() || !matches!(body.security.as_str(), "tls" | "starttls" | "none") {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "smtp",
            "a host, a port and a security (tls, starttls or none) are needed",
        ));
    }
    service.change_settings(|settings| {
        let password = body
            .password
            .clone()
            .or_else(|| settings.smtp.as_ref().map(|smtp| smtp.password.clone()))
            .unwrap_or_default();
        settings.smtp = Some(Smtp {
            host: body.host.trim().to_owned(),
            port: body.port,
            security: body.security.clone(),
            username: body.username.trim().to_owned(),
            password,
            from: body.from.trim().to_owned(),
        });
    });
    Ok(Json(smtp_shown(service.settings().smtp.as_ref())))
}

#[derive(Deserialize)]
struct TestEmail {
    to: String,
}

async fn test_smtp(State(service): Shared, Json(body): Json<TestEmail>) -> Answer<StatusCode> {
    send(
        &service,
        &normalize_email(&body.to),
        mail::note(
            "jackbird: a test email",
            &format!("Email from jackbird at {} works.", site(&service)),
        ),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Routes of admins and owners.
pub fn admins() -> Router<Arc<Service>> {
    Router::new()
        .route("/people", get(people).post(add_person))
        .route("/people/update", post(change_person))
        .route("/people/remove", post(remove_person))
        .route("/log", get(log))
        .route("/smtp", get(smtp).post(set_smtp))
        .route("/smtp/test", post(test_smtp))
}

// ---------------------------------------------------------------------------------------------
// Owners: the instance's settings, and turning sign-in on and off.

async fn settings(State(service): Shared) -> Json<Value> {
    let settings = service.settings();
    Json(json!({
        "signin": settings.signin,
        "address": settings.address,
        "network": settings.network,
        "proxies": settings.proxies,
    }))
}

#[derive(Deserialize)]
struct SettingsChange {
    address: Option<String>,
    network: Option<bool>,
    proxies: Option<Vec<String>>,
}

async fn set_settings(State(service): Shared, Json(body): Json<SettingsChange>) -> Answer<Json<Value>> {
    if let Some(address) = &body.address {
        let address = address.trim().trim_end_matches('/');
        let host = address
            .strip_prefix("https://")
            .or_else(|| address.strip_prefix("http://"))
            .unwrap_or("");
        if !address.is_empty() && (host.is_empty() || host.contains('/')) {
            return Err(ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "address",
                "the address is an origin, such as https://music.example.com",
            ));
        }
    }
    if let Some(proxies) = &body.proxies
        && proxies.iter().any(|proxy| proxy.parse::<std::net::IpAddr>().is_err())
    {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "proxies",
            "the proxies are IP addresses",
        ));
    }
    service.change_settings(|settings| {
        if let Some(address) = &body.address {
            settings.address = address.trim().trim_end_matches('/').to_owned();
        }
        if let Some(network) = body.network {
            settings.network = network;
        }
        if let Some(proxies) = &body.proxies {
            settings.proxies.clone_from(proxies);
        }
    });
    Ok(settings(State(service)).await)
}

#[derive(Deserialize)]
struct SetupEmail {
    email: String,
    /// The owner whose address it is (the console, with several owners); the caller otherwise.
    person: Option<i64>,
    lang: Option<String>,
}

/// What an attempt to confirm an owner's address carries.
#[derive(Serialize, Deserialize)]
struct SetupAttempt {
    id: String,
    person: i64,
    email: String,
}

async fn setup_email(
    State(service): Shared,
    Extension(actor): Extension<Person>,
    Extension(client): Extension<Client>,
    headers: HeaderMap,
    Json(body): Json<SetupEmail>,
) -> Answer<Json<Value>> {
    let owner = match body.person {
        Some(id) if from_console(&service, &headers) => service
            .store
            .person(id)
            .filter(|person| person.role == Role::Owner)
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "not-found", "no such owner"))?,
        _ => actor,
    };
    let email = normalize_email(&body.email);
    if !email.contains('@') {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "email",
            "not an email address",
        ));
    }
    if service
        .store
        .person_by_email(&email)
        .is_some_and(|other| other.id != owner.id)
    {
        return Err(refused(Refusal::Taken));
    }
    limited(&service, &client, &email)?;
    let code = six_digits();
    send(
        &service,
        &email,
        compose(Kind::Setup, lang_or_english(&body.lang), &code, &site(&service), ""),
    )
    .await?;
    let attempt = SetupAttempt {
        id: attempt_id(),
        person: owner.id,
        email: email.clone(),
    };
    service.codes.add(&attempt.id, &code);
    Ok(Json(json!({
        "attempt": service.signer.sign("setup", &attempt, CODE_SECONDS),
        "owner": owner.name,
    })))
}

#[derive(Deserialize)]
struct SetupCode {
    attempt: String,
    code: String,
    lang: Option<String>,
    #[serde(default)]
    token: bool,
}

async fn setup_code(
    State(service): Shared,
    Extension(client): Extension<Client>,
    headers: HeaderMap,
    Json(body): Json<SetupCode>,
) -> Answer<Response> {
    let attempt: SetupAttempt = service
        .signer
        .verify("setup", &body.attempt)
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "expired", "ask for a new code"))?;
    checked(&service, &attempt.id, &body.code)?;
    service
        .store
        .set_email(attempt.person, Some(&attempt.email))
        .and_then(|()| service.store.confirm(attempt.person))
        .map_err(refused)?;
    let owner = service
        .store
        .person(attempt.person)
        .ok_or_else(|| refused(Refusal::NotFound))?;
    if !service.settings().signin {
        // Sign-in on: no role changes, every session ends, and those with an address waiting
        // for its confirmation are invited.
        service.change_settings(|settings| settings.signin = true);
        service.store.end_all_sessions();
        for person in service.store.people().unwrap_or_default() {
            if let (Some(email), false) = (&person.email, person.confirmed) {
                invite(&service, &owner, email, lang_or_english(&body.lang)).await;
            }
        }
    }
    if from_console(&service, &headers) {
        return Ok(Json(json!({ "me": shown(&service, &owner) })).into_response());
    }
    signed_in(&service, &owner, &client, &headers, body.token)
}

#[derive(Deserialize)]
struct SignIn {
    on: bool,
}

async fn set_signin(
    State(service): Shared,
    Extension(client): Extension<Client>,
    Json(body): Json<SignIn>,
) -> Answer<Response> {
    if body.on {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "setup",
            "sign-in is turned on by confirming an owner's address (setup)",
        ));
    }
    if service.settings().signin {
        // Sign-in off: people keep their addresses and passkeys and are profiles again; every
        // session ends; the instance answers on the machine only.
        service.change_settings(|settings| settings.signin = false);
        service.store.end_all_sessions();
    }
    Ok((
        [(header::SET_COOKIE, cleared_cookie(client.secure))],
        Json(json!({ "signin": false })),
    )
        .into_response())
}

/// Routes of owners.
pub fn owners() -> Router<Arc<Service>> {
    Router::new()
        .route("/settings", get(settings).post(set_settings))
        .route("/setup/email", post(setup_email))
        .route("/setup/code", post(setup_code))
        .route("/signin", post(set_signin))
}
