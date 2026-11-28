use axum::{
    extract::Request,
    http::header::{CONTENT_TYPE, HeaderValue},
    middleware::Next,
    response::Response,
};

/// Fuerza `charset=utf-8` en respuestas JSON para clientes que, como
/// Windows PowerShell 5.1, asumen Latin-1 cuando el servidor no lo declara.
pub async fn json_utf8(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let es_json = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|valor| valor.to_str().ok())
        .map(|valor| {
            valor.starts_with("application/json")
                || valor.starts_with("application/graphql-response+json")
        })
        .unwrap_or(false);

    if es_json {
        response.headers_mut().insert(
            CONTENT_TYPE,
            HeaderValue::from_static("application/json; charset=utf-8"),
        );
    }

    response
}
