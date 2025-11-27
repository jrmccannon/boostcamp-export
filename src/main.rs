mod data;

use anyhow::{anyhow, Context, Result};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, AUTHORIZATION, CONTENT_TYPE, ORIGIN, REFERER};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::collections::HashMap;

use crate::data::mapper::map_history;
use crate::data::models::{insert_exercise, insert_set, insert_workout, seed_db};
use crate::data::response::HistoryFile;

#[derive(Serialize, Deserialize)]
struct HistoryRequest {
    timezone_offset: i32,
}

// Unused response aliases removed



#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    dotenvy::from_filename(".env.development").ok();

    let auth_token = env_var("AUTHORIZATION_TOKEN")?;
    let url = env_var("URL")?;

    let client = build_client(&auth_token)?;
    let body = HistoryRequest { timezone_offset: -6 };

    let json_path = history_path()?;

    // Try to fetch and write latest; on failure, fall back to existing file.
    if let Err(e) = fetch_history_json(&client, &url, &body).await
        .and_then(|pretty| write_string(&json_path, &pretty))
    {
        eprintln!("Warning: could not fetch latest history: {}. Falling back to existing file if present.", e);
    }

    let history = read_history_file(&json_path)?;
    let mapped = map_history(history);

    let mut conn = Connection::open(db_path()?).context("Failed to open sqlite database")?;
    seed_db(&conn).context("Failed to seed database")?;

    // Insert all records transactionally using iterator combinators.
    // If any insert fails, the transaction is rolled back.
    let tx = conn.transaction().context("Failed to start transaction")?;

    // Insert workouts and build a mapping from local UUID -> canonical DB UUID
    let mut workout_id_map: HashMap<uuid::Uuid, uuid::Uuid> = HashMap::new();
    for w in &mapped.workouts {
        insert_workout(&tx, w)
            .with_context(|| format!("insert workout {} failed", w.boostcamp_id))?;
        // Fetch canonical id (existing or newly inserted)
        let mut stmt = tx
            .prepare("SELECT id FROM workouts WHERE boostcamp_id = ?1")
            .context("prepare select workout id")?;
        let id_str: String = stmt
            .query_row([&w.boostcamp_id], |row| row.get(0))
            .context("select workout id")?;
        let canonical = uuid::Uuid::try_parse(&id_str).context("parse workout id uuid")?;
        workout_id_map.insert(w.id, canonical);
    }

    let mut exercise_id_map: HashMap<uuid::Uuid, uuid::Uuid> = HashMap::new();
    for e in &mapped.exercises {
        let mut e2 = e.clone();
        if let Some(&canonical) = workout_id_map.get(&e.workout_id) {
            e2.workout_id = canonical;
        }
        insert_exercise(&tx, &e2)
            .with_context(|| format!("insert exercise {} failed", e.boostcamp_id))?;
        // Get canonical exercise id by (workout_id, boostcamp_id)
        let mut stmt = tx
            .prepare("SELECT id FROM exercises WHERE workout_id = ?1 AND ( ( ?2 IS NULL AND boostcamp_id IS NULL ) OR boostcamp_id = ?2 )")
            .context("prepare select exercise id")?;
        let id_str: String = stmt
            .query_row([&e2.workout_id.to_string(), &e2.boostcamp_id], |row| row.get(0))
            .context("select exercise id")?;
        let canonical = uuid::Uuid::try_parse(&id_str).context("parse exercise id uuid")?;
        exercise_id_map.insert(e.id, canonical);
    }

    for s in &mapped.sets {
        let mut s2 = s.clone();
        if let Some(&canonical) = exercise_id_map.get(&s.exercise_id) {
            s2.exercise_id = canonical;
        }
        insert_set(&tx, &s2).context("insert set failed")?;
    }

    tx.commit().context("Failed to commit transaction")?;

    println!(
        "Inserted {} workouts, {} exercises, {} sets",
        mapped.workouts.len(),
        mapped.exercises.len(),
        mapped.sets.len()
    );

    Ok(())
}

fn env_var(key: &str) -> Result<String> {
    std::env::var(key).with_context(|| format!("{} not set in environment", key))
}

fn build_client(auth_token: &str) -> Result<reqwest::Client> {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
    headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("en-US,en;q=0.5"));
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json; charset=UTF-8"));
    headers.insert(ORIGIN, HeaderValue::from_static("https://www.boostcamp.app"));
    headers.insert(REFERER, HeaderValue::from_static("https://www.boostcamp.app/"));
    headers.insert(
        AUTHORIZATION,
        HeaderValue::from_str(auth_token).context("Invalid AUTHORIZATION_TOKEN value")?,
    );

    reqwest::Client::builder()
        .default_headers(headers)
        .timeout(Duration::from_secs(60))
        .build()
        .context("Failed to build HTTP client")
}

async fn fetch_history_json(client: &reqwest::Client, url: &str, body: &HistoryRequest) -> Result<String> {
    let resp = client
        .post(url)
        .json(body)
        .send()
        .await
        .context("HTTP request failed")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Request failed: {} - {}", status, text));
    }

    let bytes = resp.bytes().await.context("Failed reading response body")?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    // If JSON, pretty-print; otherwise wrap raw text
    let output = match serde_json::from_slice::<Value>(&bytes) {
        Ok(json) => serde_json::to_string_pretty(&json)?,
        Err(_) => serde_json::to_string_pretty(&serde_json::json!({ "raw": text }))?,
    };
    Ok(output)
}

fn write_string(path: &Path, content: &str) -> Result<()> {
    fs::write(path, content).with_context(|| format!("Failed to write {}", path.display()))
}

fn read_history_file(path: &Path) -> Result<HistoryFile> {
    fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))
        .and_then(|raw| serde_json::from_str(&raw).context("Failed to parse boostcamp_history.json"))
}

fn history_path() -> Result<PathBuf> {
    current_dir_file("boostcamp_history.json")
}

fn db_path() -> Result<PathBuf> {
    current_dir_file("boostcamp.db")
}

fn current_dir_file(name: &str) -> Result<PathBuf> {
    std::env::current_dir()
        .map(|mut p| { p.push(name); p })
        .context("Failed to resolve current working directory")
}
