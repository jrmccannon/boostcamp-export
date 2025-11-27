use std::collections::HashMap;
use anyhow::{anyhow, Context, Result};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_ENCODING, ACCEPT_LANGUAGE, AUTHORIZATION, CONNECTION, CONTENT_TYPE, COOKIE, ORIGIN, REFERER, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

const URL: &str = "https://newapi.boostcamp.app/api/www/programs/history?_=1763725941357";

#[derive(Serialize, Deserialize)]
struct HistoryRequest {
    timezone_offset: i32,
}

#[derive(Serialize, Deserialize)]
struct HistoryResponse {
    data: HashMap<String, Vec<WorkoutResponse>>,
}

#[derive(Serialize, Deserialize)]
struct WorkoutResponse {
    day: i32,
    finished_at: String,

}

#[tokio::main]
async fn main() -> Result<()> {
    let auth_token = std::env::var("AUTHORIZATION_HEADER")
        .context("AUTHORIZATION_HEADER not set in environment")?;


    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static("Mozilla/5.0 (X11; Linux x86_64; rv:145.0) Gecko/20100101 Firefox/145.0"));
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
    headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("en-US,en;q=0.5"));
    headers.insert(ACCEPT_ENCODING, HeaderValue::from_static("gzip, deflate, br"));
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json; charset=UTF-8"));
    headers.insert(ORIGIN, HeaderValue::from_static("https://www.boostcamp.app"));
    headers.insert(REFERER, HeaderValue::from_static("https://www.boostcamp.app/"));
    headers.insert(CONNECTION, HeaderValue::from_static("keep-alive"));
    headers.insert(AUTHORIZATION, HeaderValue::from_str(&auth_token)
        .context("Invalid AUTHORIZATION_HEADER value")?);

    let client = reqwest::Client::builder()
        .default_headers(headers)
        .build()
        .context("Failed to build HTTP client")?;

    let body = HistoryRequest { timezone_offset: -6 };

    let resp = client
        .post(URL)
        .json(&body)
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

    // Prepare output file path with a fixed name to overwrite on subsequent runs
    let file_name = "boostcamp_history.json".to_string();
    let mut out_path: PathBuf = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    out_path.push(file_name);

    // If JSON, pretty-print; otherwise wrap raw text to ensure valid JSON
    let output = match serde_json::from_slice::<Value>(&bytes) {
        Ok(json) => serde_json::to_string_pretty(&json)?,
        Err(_) => serde_json::to_string_pretty(&serde_json::json!({ "raw": text }))?,
    };

    fs::write(&out_path, output).context("Failed to write JSON output file")?;
    println!("Saved response to {}", out_path.display());

    Ok(())
}
