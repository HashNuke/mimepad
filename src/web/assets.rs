use axum::{
    Router,
    extract::OriginalUri,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};

static ASSETS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/assets.rs"));

pub(super) fn routes() -> Router {
    Router::new()
        .route("/", get(page))
        .route("/notes/{id}", get(page))
        .route("/drawings/{id}", get(page))
        .route("/assets/{*path}", get(asset))
        .route("/fonts/{*path}", get(asset))
}
async fn page() -> Response {
    let mut response = serve("index.html");
    response.headers_mut().insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'; form-action 'self'; img-src 'self' blob: data:; font-src 'self' data:; style-src 'self' 'unsafe-inline'; worker-src 'self' blob:; connect-src 'self' blob: data:".parse().unwrap());
    response
        .headers_mut()
        .insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    response
}
async fn asset(OriginalUri(uri): OriginalUri) -> Response {
    serve(uri.path().trim_start_matches('/'))
}
fn serve(name: &str) -> Response {
    let Some((_, bytes)) = ASSETS.iter().find(|(path, _)| *path == name) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = match name.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "json" => "application/json",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    };
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (
                header::CACHE_CONTROL,
                if name.starts_with("assets/") {
                    "public,max-age=31536000,immutable"
                } else {
                    "no-cache"
                },
            ),
        ],
        *bytes,
    )
        .into_response()
}
