use fingerprint_core::*;
use lilyco::prelude::*;
use std::{io::Read, path::PathBuf};
#[derive(App)]
#[app(run = "score")]
struct Fingerprint {
    #[arg(must_exist = true)]
    input: PathBuf,
    expected: u16,
}
// Lilyco's required serialization boundary.
fn score(a: &Fingerprint, _: &Context) -> Result<serde_json::Value, AppError> {
    let cfg = fingerprint_app::settings().map_err(|e| AppError::Runtime(e.to_string()))?;
    let mut text = String::new();
    std::fs::File::open(&a.input)?
        .take((cfg.max_bytes as u64).saturating_add(1))
        .read_to_string(&mut text)?;
    let result = Engine::load(cfg)
        .and_then(|e| {
            e.score(Sample {
                text,
                expected: a.expected,
            })
        })
        .map_err(|e| AppError::Runtime(e.to_string()))?;
    Ok(serde_json::to_value(result)?)
}
fn main() {
    lilyco::run::<Fingerprint>()
}
