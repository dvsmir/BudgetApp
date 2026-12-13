//! The built web app as static files.

use std::path::Path;

use axum::Router;
use axum::http::{HeaderValue, header};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

/// Serves the files. Unknown paths open the app, which has its own navigation.
pub fn router(web_dir: &Path) -> Router {
    let cache = |value| {
        SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static(value))
    };
    // File names in assets/ contain a hash of the content, so they never change.
    let assets = Router::new()
        .fallback_service(ServeDir::new(web_dir.join("assets")))
        .layer(cache("public, max-age=31536000, immutable"));
    let app = Router::new()
        .fallback_service(
            ServeDir::new(web_dir).fallback(ServeFile::new(web_dir.join("index.html"))),
        )
        .layer(cache("no-cache"));
    Router::new()
        .nest_service("/assets", assets)
        .fallback_service(app)
}
