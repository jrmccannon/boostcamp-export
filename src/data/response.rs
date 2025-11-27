use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

// Response module: structs to parse boostcamp_history.json

#[derive(Debug, Serialize, Deserialize)]
pub struct HistoryFile {
    pub data: HashMap<String, Vec<WorkoutJson>>, // top-level data only; ignore code
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WorkoutJson {
    pub id: String,
    #[serde(default)]
    pub day: Option<i32>,
    pub finished_at: String, // e.g., "2024-02-05 13:28:05"
    #[serde(default)]
    pub name: Option<String>,
    pub program_id: Option<String>,
    pub records: Vec<RecordJson>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecordJson {
    pub id: String,
    #[serde(default)]
    pub muscles: Vec<String>,
    #[serde(default)]
    pub muscles_list: MusclesList,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub exercise_type: Option<String>,
    #[serde(default)]
    pub sets: Vec<SetJson>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MusclesList(#[serde(default)] pub Value);

impl Default for MusclesList { fn default() -> Self { MusclesList(Value::Null) } }

impl MusclesList {
    pub fn to_map(self) -> HashMap<String, f32> {
        fn val_to_f32(v: &Value) -> Option<f32> {
            match v {
                Value::Number(n) => n.as_f64().map(|x| x as f32),
                Value::String(s) => s.parse::<f32>().ok(),
                _ => None,
            }
        }

        match self.0 {
            Value::Object(map) => {
                let mut out = HashMap::new();
                for (k, v) in map {
                    out.insert(k, val_to_f32(&v).unwrap_or(1.0));
                }
                out
            }
            Value::Array(arr) => {
                let mut out = HashMap::new();
                for item in arr {
                    match item {
                        Value::String(s) => { out.insert(s, 1.0); }
                        Value::Object(obj) => {
                            for (k, v) in obj { out.insert(k, val_to_f32(&v).unwrap_or(1.0)); }
                        }
                        _ => {}
                    }
                }
                out
            }
            _ => HashMap::new(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SetJson {
    #[serde(default)]
    pub archived_weight: f32,
    #[serde(default)]
    pub archived_reps: f32,
    #[serde(default)]
    pub archived_rpe: f32,
}
