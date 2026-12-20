use crate::agents::Target;
use rusqlite::{Connection, params};
use serde::Serialize;
use utoipa::ToSchema;
#[derive(Serialize, ToSchema)]
pub struct Entry {
    pub target: Target,
    pub at: i64,
    pub ms: i64,
    pub outcome: String,
}
fn open() -> rusqlite::Result<Connection> {
    let db = Connection::open("data/agents.sqlite")?;
    db.execute_batch("PRAGMA journal_mode=WAL;CREATE TABLE IF NOT EXISTS results(id INTEGER PRIMARY KEY,target TEXT NOT NULL,at INTEGER NOT NULL,ms INTEGER NOT NULL,outcome TEXT NOT NULL)")?;
    Ok(db)
}
pub fn record(t: &Target, ms: i64, outcome: String, keep: u16) -> rusqlite::Result<()> {
    let mut db = open()?;
    let tx = db.transaction()?;
    let id = serde_json::to_string(t)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    tx.execute(
        "INSERT INTO results(target,at,ms,outcome) VALUES(?1,unixepoch(),?2,?3)",
        params![id, ms, outcome],
    )?;
    tx.execute(
        "DELETE FROM results WHERE id NOT IN (SELECT id FROM results ORDER BY id DESC LIMIT ?1)",
        [keep],
    )?;
    tx.commit()
}
pub fn list() -> rusqlite::Result<Vec<Entry>> {
    let db = open()?;
    let mut q = db.prepare("SELECT target,at,ms,outcome FROM results ORDER BY id DESC")?;
    q.query_map([], |r| {
        Ok(Entry {
            target: serde_json::from_str(&r.get::<_, String>(0)?).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?,
            at: r.get(1)?,
            ms: r.get(2)?,
            outcome: r.get(3)?,
        })
    })?
    .collect()
}
