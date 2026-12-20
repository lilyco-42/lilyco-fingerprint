use fingerprint_core::{Sample, Task};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command};
use utoipa::ToSchema;

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub timeout_secs: u64,
    pub cache_bytes: u64,
    pub retention: u16,
    pub max_rounds: u8,
}
#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
pub enum Agent {
    Codex,
    Claude,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub agent: Agent,
    pub model: Option<String>,
}
#[derive(Serialize, ToSchema)]
pub struct Choice {
    pub target: Target,
    pub installed: bool,
    pub cached: bool,
    pub historical: bool,
}
#[derive(Deserialize)]
struct Cache {
    models: Vec<Model>,
}
#[derive(Deserialize)]
struct Model {
    slug: String,
}
#[derive(Serialize, ToSchema)]
pub struct Catalog {
    pub choices: Vec<Choice>,
    pub warnings: Vec<String>,
    pub max_rounds: u8,
}
fn valid(id: &str) -> bool {
    id.len() <= 128
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-:/".contains(&c))
}
fn cached(dir: &Path, limit: u64) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    use std::io::Read;
    let file = std::fs::File::open(dir.join("models_cache.json"))?;
    let cache: Cache = serde_json::from_reader(file.take(limit))?;
    Ok(cache.models.into_iter().map(|m| m.slug).collect())
}
fn history(dir: &Path) -> rusqlite::Result<Vec<String>> {
    let db =
        Connection::open_with_flags(dir.join("state_5.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(Duration::ZERO)?;
    let mut q=db.prepare("SELECT DISTINCT model FROM threads WHERE typeof(model)='text' AND length(model) BETWEEN 1 AND 128")?;
    q.query_map([], |r| r.get(0))?.collect()
}
impl Agent {
    fn executable(self) -> Option<PathBuf> {
        which::which(match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
        })
        .ok()
        .filter(|p| p.is_absolute())
    }
}
fn scan(dir: &Path, p: Policy) -> Catalog {
    let mut warnings = vec![];
    let mut ids = BTreeMap::<String, (bool, bool)>::new();
    match cached(dir, p.cache_bytes) {
        Ok(list) => {
            for id in list.into_iter().filter(|s| valid(s)) {
                ids.entry(id).or_default().0 = true
            }
        }
        Err(_) => warnings.push("models_cache.json".into()),
    }
    match history(dir) {
        Ok(list) => {
            for id in list.into_iter().filter(|s| valid(s)) {
                ids.entry(id).or_default().1 = true
            }
        }
        Err(_) => warnings.push("state_5.sqlite".into()),
    }
    let mut choices: Vec<_> = [Agent::Codex, Agent::Claude]
        .into_iter()
        .map(|agent| Choice {
            target: Target { agent, model: None },
            installed: agent.executable().is_some(),
            cached: false,
            historical: false,
        })
        .collect();
    let installed = Agent::Codex.executable().is_some();
    choices.extend(ids.into_iter().map(|(model, (cached, historical))| Choice {
        target: Target {
            agent: Agent::Codex,
            model: Some(model),
        },
        installed,
        cached,
        historical,
    }));
    Catalog {
        choices,
        warnings,
        max_rounds: p.max_rounds,
    }
}
pub fn discover(p: Policy) -> Catalog {
    let home = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|h| h.join(".codex")));
    match home {
        Some(dir) => scan(&dir, p),
        None => Catalog {
            choices: vec![],
            warnings: vec!["HOME".into()],
            max_rounds: p.max_rounds,
        },
    }
}
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error("E_TARGET")]
    Target,
    #[error("E_POLICY")]
    Policy,
    #[error("E_LOGIN")]
    Login,
    #[error("E_MODEL")]
    Model,
    #[error("E_CLI")]
    Cli,
    #[error("E_TIMEOUT")]
    Timeout,
    #[error("E_OUTPUT")]
    Output,
}
fn classify(bytes: &[u8]) -> Failure {
    let text = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    if text.contains("flagged for possible cybersecurity risk")
        || text.contains("content_policy_violation")
    {
        Failure::Policy
    } else if text.contains("not logged in")
        || text.contains("invalid_api_key")
        || text.contains("401 unauthorized")
    {
        Failure::Login
    } else if text.contains("model_not_found") || text.contains("unknown model") {
        Failure::Model
    } else {
        Failure::Cli
    }
}
async fn diagnostic(mut pipe: tokio::process::ChildStderr, max: usize) -> Result<Failure, Failure> {
    let mut tail = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let n = pipe.read(&mut chunk).await.map_err(|_| Failure::Cli)?;
        if n == 0 {
            break;
        }
        tail.extend_from_slice(&chunk[..n]);
        tail.drain(..tail.len().saturating_sub(max));
    }
    Ok(classify(&tail))
}
async fn execute(
    mut cmd: Command,
    dir: &Path,
    agent: Agent,
    max: usize,
) -> Result<String, Failure> {
    let mut child = cmd
        .current_dir(dir)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .stdout(if agent == Agent::Codex {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .spawn()
        .map_err(|_| Failure::Cli)?;
    let mut buf = Vec::new();
    let limit = (max as u64).saturating_add(1);
    let stderr = child.stderr.take().ok_or(Failure::Cli)?;
    let completion = async {
        if let Some(pipe) = child.stdout.take() {
            pipe.take(limit)
                .read_to_end(&mut buf)
                .await
                .map_err(|_| Failure::Output)?;
            if buf.len() > max {
                return Err(Failure::Output);
            }
        }
        child.wait().await.map_err(|_| Failure::Cli)
    };
    let (status, reason) = tokio::try_join!(completion, diagnostic(stderr, max))?;
    if !status.success() {
        return Err(reason);
    }
    if agent == Agent::Codex {
        let f = tokio::fs::File::open(dir.join("answer"))
            .await
            .map_err(|_| Failure::Output)?;
        f.take(limit)
            .read_to_end(&mut buf)
            .await
            .map_err(|_| Failure::Output)?;
    }
    let answer = String::from_utf8(buf).map_err(|_| Failure::Output)?;
    if answer.trim().is_empty() || answer.len() > max {
        return Err(Failure::Output);
    }
    Ok(answer)
}
pub async fn sample(t: &Target, task: Task, p: Policy, max: usize) -> Result<Sample, Failure> {
    let dir = tempfile::tempdir().map_err(|_| Failure::Cli)?;
    let mut cmd = Command::new(t.agent.executable().ok_or(Failure::Target)?);
    match t.agent {
        Agent::Codex => {
            cmd.args([
                "exec",
                "--ephemeral",
                "--skip-git-repo-check",
                "--no-subagents",
                "--sandbox",
                "read-only",
                "-c",
                "approval_policy=\"never\"",
                "-c",
                "features.shell_tool=false",
                "-o",
                "answer",
            ]);
            if let Some(id) = &t.model {
                if !valid(id) {
                    return Err(Failure::Target);
                }
                cmd.args(["--model", id]);
            }
        }
        Agent::Claude => {
            if t.model.is_some() {
                return Err(Failure::Target);
            }
            cmd.args([
                "--print",
                "--tools",
                "",
                "--strict-mcp-config",
                "--no-session-persistence",
                "--output-format",
                "text",
            ]);
        }
    }
    cmd.args(["--", &task.prompt]);
    let text = tokio::time::timeout(
        Duration::from_secs(p.timeout_secs),
        execute(cmd, dir.path(), t.agent, max),
    )
    .await
    .map_err(|_| Failure::Timeout)??;
    Ok(Sample {
        text,
        expected: task.expected,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids() {
        for s in ["--help", "x y", "a;echo", "../x", ""] {
            assert!(!valid(s))
        }
        assert!(valid("gpt-6.2-sol"))
    }
    #[test]
    fn metadata() -> Result<(), Box<dyn std::error::Error>> {
        let d = tempfile::tempdir()?;
        let p = Policy {
            timeout_secs: 1,
            cache_bytes: 1024,
            retention: 1,
            max_rounds: 1,
        };
        assert_eq!(scan(d.path(), p).warnings.len(), 2);
        assert!(!d.path().join("state_5.sqlite").exists());
        std::fs::write(
            d.path().join("models_cache.json"),
            r#"{"models":[{"slug":"m"},{"slug":"--help"}]}"#,
        )?;
        let c = Connection::open(d.path().join("state_5.sqlite"))?;
        c.execute_batch(
            "create table threads(model text);insert into threads values ('m'),('m'),('y')",
        )?;
        let cat = scan(d.path(), p);
        assert_eq!(cat.choices.len(), 4);
        assert!(cat.choices[2].cached && cat.choices[2].historical);
        Ok(())
    }
}
