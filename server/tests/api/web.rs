use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use budget::web;
use tower::ServiceExt;

use crate::support::App;

#[tokio::test]
async fn files_app_paths_and_unknown_api_paths() {
    let app = App::new().await;
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("assets")).unwrap();
    std::fs::write(dir.path().join("index.html"), "<p>app</p>").unwrap();
    std::fs::write(dir.path().join("assets/a-1f.js"), "run()").unwrap();
    let router = app.router.clone().merge(web::router(dir.path()));

    let get = async |path: &str| {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let header = |name| {
            let value = response.headers().get(name);
            value.map_or("", |v| v.to_str().unwrap()).to_owned()
        };
        let (kind, cache) = (header(header::CONTENT_TYPE), header(header::CACHE_CONTROL));
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            kind,
            cache,
            String::from_utf8(body.to_vec()).unwrap(),
        )
    };

    let (status, kind, cache, body) = get("/assets/a-1f.js").await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "run()"));
    assert!(kind.contains("javascript") && cache.contains("immutable"));

    for path in ["/", "/accounts", "/entries/5"] {
        let (status, kind, cache, body) = get(path).await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, "<p>app</p>"));
        assert!(kind.contains("text/html") && cache == "no-cache");
    }

    for path in ["/api", "/api/v1/unknown", "/api/v2/accounts"] {
        let (status, kind, _, body) = get(path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert!(kind.contains("json") && body.contains("not_found"));
    }
    assert_eq!(get("/assets/old.js").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn unsupported_methods_are_reported_as_json() {
    let app = App::new().await;
    let refused = app.refused("PUT", "/accounts", serde_json::json!({})).await;
    assert_eq!((refused.0, refused.1.as_str()), (405, "method_not_allowed"));
}
