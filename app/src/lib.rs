use fingerprint_core::*;
pub fn settings() -> Result<Settings, Box<dyn std::error::Error>> {
    Ok(toml::from_str(&std::fs::read_to_string("settings.toml")?)?)
}
pub mod agents;
pub mod journal;
