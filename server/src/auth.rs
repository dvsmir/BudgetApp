//! Users, login and sessions.

use std::sync::LazyLock;

use anyhow::{Result, bail};
use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use axum::Extension;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{AppendHeaders, IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::db::Db;
use crate::error::{ApiError, ApiResult, ErrorBody};
use crate::extract::Json;
use crate::text;

const COOKIE: &str = "budget_session";
/// A session ends after this many seconds without use.
const IDLE_LIMIT: i64 = 30 * 24 * 60 * 60;
/// Use is recorded at most this often, in seconds.
const RECORD_EVERY: i64 = 60 * 60;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct User {
    pub id: i64,
    pub name: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Login {
    name: String,
    password: String,
}

/// Log in and start a session.
#[utoipa::path(
    post, path = "/login", tag = "users", request_body = Login,
    responses((status = 200, body = User), (status = "default", body = ErrorBody))
)]
pub async fn login(State(db): State<Db>, Json(input): Json<Login>) -> ApiResult<Response> {
    let user: Option<(i64, String, String)> =
        sqlx::query_as("SELECT id, name, password_hash FROM users WHERE name_key = ?")
            .bind(text::name(&input.name).map(|n| n.key).unwrap_or_default())
            .fetch_optional(db.reader())
            .await?;

    // An unknown name takes as long as a wrong password, so timing does not tell them apart.
    let hash = user.as_ref().map(|(_, _, hash)| hash.clone());
    let correct = tokio::task::spawn_blocking(move || {
        let known = hash.is_some();
        verify(&input.password, hash.as_deref().unwrap_or(&UNKNOWN_USER)) && known
    })
    .await
    .map_err(|e| ApiError::Internal(e.into()))?;

    let Some((id, name, _)) = user.filter(|_| correct) else {
        return Err(ApiError::WrongLogin);
    };

    let token = hex(&rand::random::<[u8; 32]>());
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let mut tx = db.write().await?;
    sqlx::query("DELETE FROM sessions WHERE last_used_at < ?")
        .bind(now - IDLE_LIMIT)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO sessions (token_hash, user_id, last_used_at) VALUES (?, ?, ?)")
        .bind(token_hash(&token))
        .bind(id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok((
        AppendHeaders([(header::SET_COOKIE, cookie(&token, IDLE_LIMIT))]),
        axum::Json(User { id, name }),
    )
        .into_response())
}

/// End the session on this device.
#[utoipa::path(
    post, path = "/logout", tag = "users",
    responses((status = 204), (status = "default", body = ErrorBody))
)]
pub async fn logout(State(db): State<Db>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(token) = session_token(&headers) {
        let mut tx = db.write().await?;
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
            .bind(token_hash(token))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([(header::SET_COOKIE, cookie("", 0))]),
    )
        .into_response())
}

/// The user of this session.
#[utoipa::path(
    get, path = "/me", tag = "users",
    responses((status = 200, body = User), (status = "default", body = ErrorBody))
)]
pub async fn me(Extension(user): Extension<User>) -> axum::Json<User> {
    axum::Json(user)
}

/// Lets a request through only with a valid session, and makes the user available.
pub async fn require_session(
    State(db): State<Db>,
    mut request: Request,
    next: Next,
) -> ApiResult<Response> {
    let token = session_token(request.headers())
        .ok_or(ApiError::Unauthenticated)?
        .to_owned();
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let (id, name, last_used_at): (i64, String, i64) = sqlx::query_as(
        "SELECT u.id, u.name, s.last_used_at FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ? AND s.last_used_at >= ?",
    )
    .bind(token_hash(&token))
    .bind(now - IDLE_LIMIT)
    .fetch_optional(db.reader())
    .await?
    .ok_or(ApiError::Unauthenticated)?;

    // Other sites cannot send this content type without permission from the browser.
    if ![Method::GET, Method::HEAD].contains(request.method()) && !is_json(request.headers()) {
        return Err(ApiError::NotJson);
    }

    request.extensions_mut().insert(User { id, name });
    let mut response;
    if now - last_used_at >= RECORD_EVERY {
        let mut tx = db.write().await?;
        sqlx::query("UPDATE sessions SET last_used_at = ? WHERE token_hash = ?")
            .bind(now)
            .bind(token_hash(&token))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        response = next.run(request).await;
        // Keeps the cookie alive too, except when the request was a logout.
        response
            .headers_mut()
            .entry(header::SET_COOKIE)
            .or_insert(cookie(&token, IDLE_LIMIT));
    } else {
        response = next.run(request).await;
    }
    Ok(response)
}

fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("application/json"))
}

fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

fn cookie(token: &str, max_age: i64) -> HeaderValue {
    HeaderValue::from_str(&format!(
        "{COOKIE}={token}; Path=/; Max-Age={max_age}; HttpOnly; Secure; SameSite=Strict"
    ))
    .expect("the token has only letters and digits")
}

/// Only this hash is stored, so a copy of the database does not contain usable sessions.
fn token_hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

static UNKNOWN_USER: LazyLock<String> =
    LazyLock::new(|| hash("no user has this password").expect("hashing works"));

fn hash(password: &str) -> Result<String> {
    Ok(Argon2::default()
        .hash_password(password.as_bytes())?
        .to_string())
}

fn verify(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok()
    })
}

/// Creates a user. Used by the operator's command.
pub async fn add_user(db: &Db, name: &str, password: &str) -> Result<()> {
    let name = operator_name(name)?;
    let hash = checked_hash(password)?;
    let mut tx = db.write().await?;
    let added = sqlx::query(
        "INSERT INTO users (name, name_key, password_hash) VALUES (?, ?, ?)
         ON CONFLICT DO NOTHING",
    )
    .bind(&name.shown)
    .bind(&name.key)
    .bind(hash)
    .execute(&mut *tx)
    .await?;
    if added.rows_affected() == 0 {
        bail!("the user {} already exists", name.shown);
    }
    tx.commit().await?;
    Ok(())
}

/// Sets a new password and ends all sessions of the user. Used by the operator's command.
pub async fn set_password(db: &Db, name: &str, password: &str) -> Result<()> {
    let name = operator_name(name)?;
    let hash = checked_hash(password)?;
    let mut tx = db.write().await?;
    let id: Option<i64> =
        sqlx::query_scalar("UPDATE users SET password_hash = ? WHERE name_key = ? RETURNING id")
            .bind(hash)
            .bind(&name.key)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(id) = id else {
        bail!("there is no user {}", name.shown);
    };
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

fn operator_name(name: &str) -> Result<text::Name> {
    text::name(name).map_err(|_| anyhow::anyhow!("the user name is empty or too long"))
}

fn checked_hash(password: &str) -> Result<String> {
    if password.is_empty() {
        bail!("the password is empty");
    }
    hash(password)
}
