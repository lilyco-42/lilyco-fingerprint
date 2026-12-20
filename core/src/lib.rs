use lmfpd::{Detector, LoadOptions, Output};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub port: u16,
    pub bank: String,
    pub max_bytes: usize,
    pub top: usize,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub text: String,
    pub expected: u16,
}
#[derive(Serialize, ToSchema)]
pub struct Task {
    pub prompt: String,
    pub expected: u16,
}
#[derive(Serialize, ToSchema)]
pub struct Match {
    pub name: String,
    pub score: f64,
    pub probability: Option<f64>,
}
#[derive(Serialize, ToSchema)]
pub struct Report {
    pub ranked: Vec<Match>,
    pub numbers: usize,
    pub insufficient: bool,
    pub bank: String,
}
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("E_SAMPLE: check reply length and requested count")]
    Sample,
    #[error("E_BANK: run sh prepare.sh: {0}")]
    Bank(lmfpd::Error),
    #[error("E_ENGINE: retry challenge: {0}")]
    Engine(lmfpd::Error),
    #[error("E_CONFIG: check local bank and limits")]
    Config,
}
pub fn challenge() -> Result<Task, Error> {
    let t = lmfpd::generate_challenges(1)
        .map_err(Error::Engine)?
        .pop()
        .ok_or(Error::Sample)?;
    Ok(Task {
        prompt: t.prompt,
        expected: t.expected_count.try_into().map_err(|_| Error::Sample)?,
    })
}
pub struct Engine {
    detector: Detector,
    settings: Settings,
}
impl Sample {
    fn validate(&self, max: usize) -> Result<usize, Error> {
        if self.text.len() > max || !(1..=355).contains(&self.expected) {
            return Err(Error::Sample);
        }
        let n = lmfpd::parse_numbers(&self.text).len();
        if n == 0 {
            return Err(Error::Sample);
        }
        Ok(n)
    }
}
impl Engine {
    pub fn load(settings: Settings) -> Result<Self, Error> {
        if !std::path::Path::new(&settings.bank).is_dir()
            || settings.bank.contains("://")
            || settings.top == 0
            || settings.max_bytes == 0
        {
            return Err(Error::Config);
        }
        let detector = Detector::load(&LoadOptions {
            sources: vec![settings.bank.clone()],
            ..Default::default()
        })
        .map_err(Error::Bank)?;
        Ok(Self { detector, settings })
    }
    pub fn score(&self, s: Sample) -> Result<Report, Error> {
        let numbers = s.validate(self.settings.max_bytes)?;
        let a = self
            .detector
            .analyze(
                &[Output {
                    text: s.text,
                    expected_count: s.expected.into(),
                }],
                false,
            )
            .map_err(Error::Engine)?;
        let ranked = a
            .results
            .into_iter()
            .take(self.settings.top)
            .map(|r| Match {
                name: r.display_name,
                score: r.score,
                probability: r.probability,
            })
            .collect();
        Ok(Report {
            ranked,
            numbers,
            insufficient: a.evidence.insufficient || a.decision != lmfpd::Decision::Scored,
            bank: self.detector.built_at().into(),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        for (text, expected) in [("", 300), ("356", 300), ("1", 0), ("1", 356), ("1234", 300)] {
            assert!(
                Sample {
                    text: text.into(),
                    expected
                }
                .validate(3)
                .is_err()
            )
        }
        assert_eq!(
            Sample {
                text: "355".into(),
                expected: 300
            }
            .validate(3)
            .ok(),
            Some(1)
        );
    }
    #[test]
    fn prompts() -> Result<(), Error> {
        let c = challenge()?;
        assert!(c.prompt.contains(&c.expected.to_string()));
        Ok(())
    }
}
