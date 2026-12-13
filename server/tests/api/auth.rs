use axum::http::{Method, StatusCode, header};
use budget::{api, auth};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::support::{App, PASSWORD, login, reply, request};

async fn me(app: &App, cookie: &str) -> StatusCode {
    let request = request("GET", "/me", Some(cookie), Value::Null);
    let response = app.router.clone().oneshot(request).await.unwrap();
    response.status()
}

async fn set_last_used(app: &App, days_ago: i64) {
    let mut tx = app.db.write().await.unwrap();
    sqlx::query("UPDATE sessions SET last_used_at = unixepoch() - ?")
        .bind(days_ago * 24 * 60 * 60)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn a_created_user_can_log_in() {
    let app = App::new().await;
    auth::add_user(&app.db, "Борис", "secret").await.unwrap();
    let cookie = login(&app.router, "борис", "secret").await.ok().unwrap();
    assert_eq!(me(&app, &cookie).await, StatusCode::OK);
    assert_eq!(app.get("/me").await["name"], "Anna");
}

#[tokio::test]
async fn a_taken_name_leaves_the_user_unchanged() {
    let app = App::new().await;
    let error = auth::add_user(&app.db, "anna", "other").await.unwrap_err();
    assert!(error.to_string().contains("already exists"));
    assert!(login(&app.router, "Anna", "other").await.is_err());
    assert!(login(&app.router, "Anna", PASSWORD).await.is_ok());
}

#[tokio::test]
async fn a_new_password_ends_all_sessions_of_that_user() {
    let app = App::new().await;
    auth::add_user(&app.db, "Boris", "secret").await.unwrap();
    let boris = login(&app.router, "Boris", "secret").await.ok().unwrap();

    auth::set_password(&app.db, "Anna", "new one")
        .await
        .unwrap();

    assert_eq!(me(&app, &app.cookie).await, StatusCode::UNAUTHORIZED);
    assert_eq!(me(&app, &boris).await, StatusCode::OK);
    assert!(login(&app.router, "Anna", PASSWORD).await.is_err());
    assert!(login(&app.router, "Anna", "new one").await.is_ok());

    assert!(auth::set_password(&app.db, "Nobody", "x").await.is_err());
    assert!(auth::set_password(&app.db, "Anna", "").await.is_err());
}

#[tokio::test]
async fn failed_logins_look_the_same() {
    let app = App::new().await;
    let wrong_password = login(&app.router, "Anna", "guess").await.err().unwrap();
    let unknown_name = login(&app.router, "Nobody", PASSWORD).await.err().unwrap();
    assert_eq!(wrong_password.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong_password.status, unknown_name.status);
    assert_eq!(wrong_password.body, unknown_name.body);
}

#[tokio::test]
async fn logout_ends_only_this_session() {
    let app = App::new().await;
    let phone = login(&app.router, "Anna", PASSWORD).await.ok().unwrap();
    let request = request("POST", "/logout", Some(&phone), Value::Null);
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.contains("Max-Age=0"));

    assert_eq!(me(&app, &phone).await, StatusCode::UNAUTHORIZED);
    assert_eq!(me(&app, &app.cookie).await, StatusCode::OK);
}

#[tokio::test]
async fn sessions_survive_a_restart() {
    let mut app = App::new().await;
    app.db.close().await;
    app.db = budget::db::Db::open(app.dir.path()).await.unwrap();
    app.router = api::router(app.db.clone());
    assert_eq!(me(&app, &app.cookie).await, StatusCode::OK);
}

#[tokio::test]
async fn sessions_end_after_30_days_without_use() {
    let app = App::new().await;
    // Use after 29 days keeps the session for another 30.
    set_last_used(&app, 29).await;
    let used = request("GET", "/me", Some(&app.cookie), Value::Null);
    let response = app.router.clone().oneshot(used).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.headers().contains_key(header::SET_COOKIE));
    let age: i64 = sqlx::query_scalar("SELECT unixepoch() - last_used_at FROM sessions")
        .fetch_one(app.db.reader())
        .await
        .unwrap();
    assert!(age < 60);

    set_last_used(&app, 31).await;
    assert_eq!(me(&app, &app.cookie).await, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_database_has_no_usable_tokens() {
    let app = App::new().await;
    let token = app.cookie.split('=').nth(1).unwrap();
    let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM sessions")
        .fetch_one(app.db.reader())
        .await
        .unwrap();
    assert_ne!(stored, token.as_bytes());
    assert_eq!(token.len(), 64);
}

/// Every path in the API description, with the methods it supports.
fn operations() -> Vec<(String, String)> {
    let description = serde_json::to_value(api::openapi()).unwrap();
    let mut operations = vec![];
    for (path, methods) in description["paths"].as_object().unwrap() {
        let path = path
            .strip_prefix("/api/v1")
            .unwrap()
            .replace("{id}", "1")
            .replace("{entryId}", "1");
        for method in methods.as_object().unwrap().keys() {
            if let Ok(method) = Method::from_bytes(method.to_uppercase().as_bytes()) {
                operations.push((method.to_string(), path.clone()));
            }
        }
    }
    operations
}

#[tokio::test]
async fn everything_except_login_needs_a_session() {
    let app = App::new().await;
    let operations = operations();
    assert!(operations.len() > 20);
    for (method, path) in operations {
        if path == "/login" {
            continue;
        }
        for cookie in [None, Some("budget_session=made-up")] {
            let request = request(&method, &path, cookie, json!({}));
            let reply = reply(app.router.clone().oneshot(request).await.unwrap()).await;
            assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{method} {path}");
            assert_eq!(reply.body["code"], "unauthenticated");
        }
    }
}

#[tokio::test]
async fn changes_need_the_json_content_type() {
    let app = App::new().await;
    for (method, path) in operations() {
        if method == "GET" {
            continue;
        }
        let mut request = request(&method, &path, Some(&app.cookie), json!({}));
        request
            .headers_mut()
            .insert(header::CONTENT_TYPE, "text/plain".parse().unwrap());
        let reply = reply(app.router.clone().oneshot(request).await.unwrap()).await;
        assert_eq!(
            reply.status,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "{method} {path}"
        );
    }
}

#[tokio::test]
async fn users_share_all_data_and_entries_show_who_added_them() {
    let mut app = App::new().await;
    let account = app.account("Main", "EUR", "onBudget", "0").await;
    let food = app.category("expense", "Food").await;
    let entry = app
        .simple("expense", account, "2026-12-10", "5", food)
        .await;

    auth::add_user(&app.db, "Boris", "secret").await.unwrap();
    app.cookie = login(&app.router, "Boris", "secret").await.ok().unwrap();
    let seen = app.get(&format!("/transactions/{}", entry["id"])).await;
    assert_eq!(seen["createdBy"], "Anna");

    let path = format!("/transactions/{}?version=1", entry["id"]);
    let mut change = crate::support::simple("expense", account, "2026-12-10", "6", food);
    change["note"] = json!("by Boris");
    let changed = app.ok("PUT", &path, change).await;
    assert_eq!(changed["note"], "by Boris");
    assert_eq!(changed["createdBy"], "Anna");
    app.check().await;
}
