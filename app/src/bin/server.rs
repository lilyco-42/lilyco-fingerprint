use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::StatusCode,
    routing::{get, post},
};
use fingerprint_core::*;
use std::sync::Arc;
use utoipa::OpenApi;
type Pool = Arc<std::sync::Mutex<Engine>>;
#[utoipa::path(get,path="/challenge",responses((status=200,body=Task)))]
async fn task() -> Result<Json<Task>, StatusCode> {
    challenge()
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
#[utoipa::path(post,path="/score",request_body=Sample,responses((status=200,body=Report),(status=422,description="Invalid sample"),(status=429,description="Busy")))]
async fn score(
    State(pool): State<Pool>,
    Json(sample): Json<Sample>,
) -> Result<Json<Report>, StatusCode> {
    tokio::task::spawn_blocking(move || {
        let engine = pool.try_lock().map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
        engine.score(sample).map(Json).map_err(|e| match e {
            Error::Sample => StatusCode::UNPROCESSABLE_ENTITY,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}
#[derive(OpenApi)]
#[openapi(paths(task, score), components(schemas(Sample, Task, Report, Match)))]
struct Api;
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = fingerprint_app::settings()?;
    let socket = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, cfg.port)).await?;
    let app = Router::new()
        .route("/challenge", get(task))
        .route("/score", post(score))
        .route("/openapi.json", get(async || Json(Api::openapi())))
        .layer(DefaultBodyLimit::max(cfg.max_bytes.saturating_mul(2)))
        .with_state(Arc::new(std::sync::Mutex::new(Engine::load(cfg)?)));
    axum::serve(socket, app)
        .with_graceful_shutdown(async {
            if let Err(e) = tokio::signal::ctrl_c().await {
                eprintln!("{e}")
            }
        })
        .await?;
    Ok(())
}
