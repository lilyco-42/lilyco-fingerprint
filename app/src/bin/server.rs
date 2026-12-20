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
#[utoipa::path(post,path="/score",request_body=Sample,responses((status=200,body=Report),(status=422,description="Invalid sample"),(status=503,description="Scorer busy")))]
async fn score(
    State(pool): State<Pool>,
    Json(sample): Json<Sample>,
) -> Result<Json<Report>, StatusCode> {
    tokio::task::spawn_blocking(move || {
        let engine = pool
            .try_lock()
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        engine.score(sample).map(Json).map_err(|e| match e {
            Error::Sample => StatusCode::UNPROCESSABLE_ENTITY,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}
use axum::{Extension, http::HeaderMap};
use fingerprint_app::{
    agents::*,
    journal::{self, Entry},
};
#[derive(Clone, Copy)]
struct Limits(Policy, usize);
fn local(h: &HeaderMap) -> Result<(), StatusCode> {
    let host = h
        .get("host")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<axum::http::uri::Authority>().ok())
        .ok_or(StatusCode::FORBIDDEN)?;
    if !matches!(host.host(), "localhost" | "127.0.0.1" | "[::1]")
        || h.get("x-lilyco").is_none_or(|v| v != "local")
    {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(())
}
#[utoipa::path(get,path="/agents",responses((status=200,body=Catalog)))]
async fn agents(
    Extension(Limits(p, _)): Extension<Limits>,
    h: HeaderMap,
) -> Result<Json<Catalog>, StatusCode> {
    local(&h)?;
    tokio::task::spawn_blocking(move || Json(discover(p)))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
#[utoipa::path(get,path="/history",responses((status=200,body=[Entry])))]
async fn history(h: HeaderMap) -> Result<Json<Vec<Entry>>, StatusCode> {
    local(&h)?;
    tokio::task::spawn_blocking(journal::list)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}
#[derive(serde::Serialize, utoipa::ToSchema)]
struct ResultRow {
    report: Report,
    ms: i64,
    saved: bool,
}
#[utoipa::path(get,path="/probe/status",responses((status=200,body=bool)))]
async fn occupied(h: HeaderMap) -> Result<Json<bool>, StatusCode> {
    local(&h)?;
    Ok(Json(GATE.available_permits() == 0))
}
static GATE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
#[utoipa::path(post,path="/probe",request_body=Target,responses((status=200,body=ResultRow),(status=429,description="Not started: probe in progress"),(status=503,description="Scorer busy after CLI call"),(status=422,description="Invalid target or sample"),(status=401,description="CLI authentication"),(status=403,description="Request rejected"),(status=404,description="Unknown model"),(status=502,description="CLI failed"),(status=504,description="Timeout")))]
async fn probe(
    state: State<Pool>,
    Extension(Limits(p, max)): Extension<Limits>,
    h: HeaderMap,
    Json(target): Json<Target>,
) -> Result<Json<ResultRow>, StatusCode> {
    local(&h)?;
    let _guard = GATE
        .try_acquire()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    let catalog = tokio::task::spawn_blocking(move || discover(p))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if !catalog
        .choices
        .iter()
        .any(|c| c.installed && c.target == target)
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let start = std::time::Instant::now();
    let task = challenge().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let result = match sample(&target, task, p, max).await {
        Ok(s) => score(state, Json(s)).await.map(|Json(v)| v),
        Err(Failure::Policy) => Err(StatusCode::FORBIDDEN),
        Err(Failure::Login) => Err(StatusCode::UNAUTHORIZED),
        Err(Failure::Model) => Err(StatusCode::NOT_FOUND),
        Err(Failure::Timeout) => Err(StatusCode::GATEWAY_TIMEOUT),
        Err(Failure::Output) => Err(StatusCode::UNPROCESSABLE_ENTITY),
        Err(_) => Err(StatusCode::BAD_GATEWAY),
    };
    let ms = start.elapsed().as_millis() as i64;
    let outcome = match &result {
        Ok(r) if r.insufficient => "?".to_owned(),
        Ok(r) => r
            .ranked
            .first()
            .map_or_else(|| "?".to_owned(), |m| m.name.clone()),
        Err(code) => format!("E{}", code.as_u16()),
    };
    let saved = matches!(
        tokio::task::spawn_blocking(move || journal::record(&target, ms, outcome, p.retention))
            .await,
        Ok(Ok(()))
    );
    result.map(|report| Json(ResultRow { report, ms, saved }))
}
#[derive(OpenApi)]
#[openapi(
    paths(task, score, agents, history, probe, occupied),
    components(schemas(
        Target, Agent, Choice, Catalog, Entry, ResultRow, Sample, Task, Report, Match
    ))
)]
struct Api;
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = fingerprint_app::settings()?;
    let p: Policy = toml::from_str(&std::fs::read_to_string("agents.toml")?)?;
    if p.timeout_secs == 0 || p.max_rounds == 0 {
        return Err("E_POLICY".into());
    }
    let socket = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, cfg.port)).await?;
    let app = Router::new()
        .route("/challenge", get(task))
        .route("/score", post(score))
        .route("/openapi.json", get(async || Json(Api::openapi())))
        .route("/agents", get(agents))
        .route("/probe/status", get(occupied))
        .route("/probe", post(probe))
        .route("/history", get(history))
        .layer(Extension(Limits(p, cfg.max_bytes)))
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
