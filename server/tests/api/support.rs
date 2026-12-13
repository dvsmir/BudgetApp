use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, Response, StatusCode, header};
use budget::db::Db;
use budget::{api, auth, ledger};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

pub const PASSWORD: &str = "correct horse";

/// The service with an empty database and one logged-in user, Anna.
pub struct App {
    pub router: Router,
    pub db: Db,
    pub dir: TempDir,
    pub cookie: String,
}

#[derive(Debug)]
pub struct Reply {
    pub status: StatusCode,
    pub body: Value,
}

impl App {
    pub async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(dir.path()).await.unwrap();
        auth::add_user(&db, "Anna", PASSWORD).await.unwrap();
        let router = api::router(db.clone());
        let cookie = login(&router, "Anna", PASSWORD).await.unwrap();
        Self {
            router,
            db,
            dir,
            cookie,
        }
    }

    pub async fn call(&self, method: &str, path: &str, body: Value) -> Reply {
        let request = request(method, path, Some(&self.cookie), body);
        reply(self.router.clone().oneshot(request).await.unwrap()).await
    }

    /// Sends a request that must succeed.
    pub async fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        let reply = self.call(method, path, body).await;
        assert!(
            reply.status.is_success(),
            "{method} {path}: {} {}",
            reply.status,
            reply.body
        );
        reply.body
    }

    pub async fn get(&self, path: &str) -> Value {
        self.ok("GET", path, Value::Null).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Value {
        self.ok("POST", path, body).await
    }

    /// Sends a request that must be refused, and returns its status, code and field.
    pub async fn refused(&self, method: &str, path: &str, body: Value) -> (u16, String, String) {
        let reply = self.call(method, path, body).await;
        assert!(
            reply.status.is_client_error(),
            "{method} {path}: {} {}",
            reply.status,
            reply.body
        );
        let text = |name: &str| reply.body[name].as_str().unwrap_or("").to_owned();
        assert!(!text("message").is_empty());
        (reply.status.as_u16(), text("code"), text("field"))
    }

    /// Adds an account that was opened on 2026-01-01.
    pub async fn account(&self, name: &str, currency: &str, kind: &str, opening: &str) -> i64 {
        let body = json!({
            "name": name, "currency": currency, "type": kind,
            "openingBalance": opening, "openingDate": "2026-01-01",
        });
        id(&self.post("/accounts", body).await)
    }

    pub async fn category(&self, kind: &str, name: &str) -> i64 {
        id(&self
            .post("/categories", json!({ "type": kind, "name": name }))
            .await)
    }

    pub async fn tag(&self, name: &str) -> i64 {
        id(&self.post("/tags", json!({ "name": name })).await)
    }

    /// Adds a transaction with one line.
    pub async fn simple(
        &self,
        kind: &str,
        account: i64,
        date: &str,
        amount: &str,
        category: i64,
    ) -> Value {
        self.post(
            "/transactions",
            simple(kind, account, date, amount, category),
        )
        .await
    }

    /// The account as listed.
    pub async fn find_account(&self, id: i64) -> Value {
        find(&self.get("/accounts").await, id)
    }

    pub async fn balance(&self, account: i64) -> String {
        let account = self.find_account(account).await;
        account["balance"].as_str().unwrap().to_owned()
    }

    /// Income and spending per currency, such as `EUR +3000.00 -750.00`.
    pub async fn totals(&self, query: &str) -> Vec<String> {
        let totals = self.get(&format!("/summary{query}")).await;
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        totals
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                let (income, spending) = (text(&t["income"]), text(&t["spending"]));
                format!("{} +{income} -{spending}", text(&t["currency"]))
            })
            .collect()
    }

    /// Ids of the listed entries.
    pub async fn listed(&self, query: &str) -> Vec<i64> {
        let page = self.get(&format!("/transactions{query}")).await;
        page["entries"].as_array().unwrap().iter().map(id).collect()
    }

    /// Checks the rules of the ledger. Called at the end of each test.
    pub async fn check(&self) {
        let violations = ledger::check(&self.db).await.unwrap();
        assert!(violations.is_empty(), "{violations:#?}");
    }
}

pub fn simple(kind: &str, account: i64, date: &str, amount: &str, category: i64) -> Value {
    let sign = if kind == "expense" { "-" } else { "" };
    json!({
        "accountId": account, "date": date, "amount": format!("{sign}{amount}"),
        "lines": [{ "type": kind, "amount": amount, "categoryId": category }],
    })
}

pub fn id(value: &Value) -> i64 {
    value["id"].as_i64().unwrap()
}

pub fn find(list: &Value, wanted: i64) -> Value {
    let found = list.as_array().unwrap().iter().find(|v| id(v) == wanted);
    found.expect("the record is listed").clone()
}

pub fn request(method: &str, path: &str, cookie: Option<&str>, body: Value) -> Request<Body> {
    let mut request = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"));
    if method != "GET" {
        request = request.header(header::CONTENT_TYPE, "application/json");
    }
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let body = match body {
        Value::Null => Body::empty(),
        body => Body::from(body.to_string()),
    };
    request.body(body).unwrap()
}

pub async fn reply(response: Response<Body>) -> Reply {
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("the body is JSON")
    };
    Reply { status, body }
}

/// Logs in and returns the cookie, or the refused reply.
pub async fn login(router: &Router, name: &str, password: &str) -> Result<String, Reply> {
    let body = json!({ "name": name, "password": password });
    let request = request("POST", "/login", None, body);
    let response = router.clone().oneshot(request).await.unwrap();
    if !response.status().is_success() {
        return Err(reply(response).await);
    }
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    for flag in ["HttpOnly", "Secure", "SameSite=Strict"] {
        assert!(cookie.contains(flag), "{cookie}");
    }
    Ok(cookie.split(';').next().unwrap().to_owned())
}
