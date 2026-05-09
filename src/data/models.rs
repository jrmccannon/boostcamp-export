use std::collections::HashMap;
use chrono::NaiveDate;
use uuid::Uuid;
use rusqlite::{params, Connection, Result as SqlResult, Transaction};

// Data models representing SQLite tables
// Minimal fields per requirements

#[derive(Debug, Clone)]
pub struct WorkoutPerformed {
    pub id: Uuid,
    pub boostcamp_id: String,
    pub performed_on: NaiveDate,
    pub program_day: i32,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct ExercisePerformed {
    pub id: Uuid,
    pub workout_id: Uuid,
    pub boostcamp_id: String,
    pub name: String,
    pub exercise_type: Option<String>,
    pub muscles: Vec<String>,
    pub muscles_map: HashMap<String, f32>,
}

#[derive(Debug, Clone)]
pub struct SetPerformed {
    pub id: Uuid,
    pub exercise_id: Uuid,
    pub weight: f32,
    pub reps: i32,
    pub rpe: Option<f32>,
}

// Schema creation (seeding) and inserts
// Generic executor so we can pass either &Connection or &Transaction
pub trait Exec {
    fn execute<P: rusqlite::Params>(&self, sql: &str, params: P) -> SqlResult<usize>;
    fn query_row<T, P, F>(&self, sql: &str, params: P, f: F) -> SqlResult<T>
    where
        P: rusqlite::Params,
        F: FnOnce(&rusqlite::Row<'_>) -> SqlResult<T>;
}

impl Exec for Connection {
    fn execute<P: rusqlite::Params>(&self, sql: &str, params: P) -> SqlResult<usize> {
        Connection::execute(self, sql, params)
    }
    fn query_row<T, P, F>(&self, sql: &str, params: P, f: F) -> SqlResult<T>
    where
        P: rusqlite::Params,
        F: FnOnce(&rusqlite::Row<'_>) -> SqlResult<T>,
    {
        Connection::query_row(self, sql, params, f)
    }
}

impl<'a> Exec for Transaction<'a> {
    fn execute<P: rusqlite::Params>(&self, sql: &str, params: P) -> SqlResult<usize> {
        Transaction::execute(self, sql, params)
    }
    fn query_row<T, P, F>(&self, sql: &str, params: P, f: F) -> SqlResult<T>
    where
        P: rusqlite::Params,
        F: FnOnce(&rusqlite::Row<'_>) -> SqlResult<T>,
    {
        Transaction::query_row(self, sql, params, f)
    }
}

impl Exec for &Connection {
    fn execute<P: rusqlite::Params>(&self, sql: &str, params: P) -> SqlResult<usize> { (*self).execute(sql, params) }
    fn query_row<T, P, F>(&self, sql: &str, params: P, f: F) -> SqlResult<T>
    where
        P: rusqlite::Params,
        F: FnOnce(&rusqlite::Row<'_>) -> SqlResult<T>,
    {
        (*self).query_row(sql, params, f)
    }
}

impl<'a> Exec for &Transaction<'a> {
    fn execute<P: rusqlite::Params>(&self, sql: &str, params: P) -> SqlResult<usize> { (*self).execute(sql, params) }
    fn query_row<T, P, F>(&self, sql: &str, params: P, f: F) -> SqlResult<T>
    where
        P: rusqlite::Params,
        F: FnOnce(&rusqlite::Row<'_>) -> SqlResult<T>,
    {
        (*self).query_row(sql, params, f)
    }
}

pub fn seed_db(conn: &Connection) -> SqlResult<()> {
    conn.execute_batch(
        r#"
        PRAGMA foreign_keys = ON;
        CREATE TABLE IF NOT EXISTS workouts (
            id TEXT PRIMARY KEY,
            boostcamp_id TEXT UNIQUE,
            performed_on TEXT NOT NULL,
            program_day INTEGER NOT NULL,
            title TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS exercises (
            id TEXT PRIMARY KEY,
            workout_id TEXT NOT NULL,
            boostcamp_id TEXT,
            name TEXT NOT NULL,
            exercise_type TEXT,
            muscles_json TEXT NOT NULL,
            muscles_map_json TEXT NOT NULL,
            FOREIGN KEY(workout_id) REFERENCES workouts(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS sets (
            id TEXT PRIMARY KEY,
            exercise_id TEXT NOT NULL,
            weight REAL NOT NULL,
            reps INTEGER NOT NULL,
            rpe REAL,
            FOREIGN KEY(exercise_id) REFERENCES exercises(id) ON DELETE CASCADE
        );

        -- Deduplicate existing data that would violate the unique index
        -- Keep the first row (smallest rowid) per (workout_id, boostcamp_id)
        -- 1) Build mapping of duplicate exercise ids -> kept id
        CREATE TEMP TABLE IF NOT EXISTS ex_dups (old_id TEXT PRIMARY KEY, new_id TEXT NOT NULL);
        DELETE FROM ex_dups;

        INSERT INTO ex_dups(old_id, new_id)
        SELECT e.id AS old_id,
               (
                   SELECT e2.id
                   FROM exercises e2
                   WHERE e2.workout_id = e.workout_id
                     AND ( (e.boostcamp_id IS NULL AND e2.boostcamp_id IS NULL) OR (e.boostcamp_id = e2.boostcamp_id) )
                   ORDER BY e2.rowid ASC
                   LIMIT 1
               ) AS new_id
        FROM exercises e
        WHERE EXISTS (
            SELECT 1
            FROM exercises x
            WHERE x.workout_id = e.workout_id
              AND ( (e.boostcamp_id IS NULL AND x.boostcamp_id IS NULL) OR (e.boostcamp_id = x.boostcamp_id) )
              AND x.rowid != e.rowid
        )
        AND e.id != (
            SELECT e2.id
            FROM exercises e2
            WHERE e2.workout_id = e.workout_id
              AND ( (e.boostcamp_id IS NULL AND e2.boostcamp_id IS NULL) OR (e.boostcamp_id = e2.boostcamp_id) )
            ORDER BY e2.rowid ASC
            LIMIT 1
        );

        -- 2) Reassign sets to the kept exercise id
        UPDATE sets
        SET exercise_id = (
            SELECT d.new_id FROM ex_dups d WHERE d.old_id = sets.exercise_id
        )
        WHERE exercise_id IN (SELECT old_id FROM ex_dups);

        -- 3) Delete duplicate exercises
        DELETE FROM exercises WHERE id IN (SELECT old_id FROM ex_dups);

        -- Ensure uniqueness and indexes (work across existing schemas)
        CREATE UNIQUE INDEX IF NOT EXISTS ux_exercises_workout_boostcamp
            ON exercises(workout_id, boostcamp_id);
        CREATE INDEX IF NOT EXISTS idx_exercises_workout_id
            ON exercises(workout_id);
        CREATE INDEX IF NOT EXISTS idx_sets_exercise_id
            ON sets(exercise_id);
        "#,
    )?;
    Ok(())
}

pub fn insert_workout(conn: &impl Exec, w: &WorkoutPerformed) -> SqlResult<Uuid> {
    // Upsert by boostcamp_id, updating all mutable fields; preserve existing id
    conn.query_row(
        "INSERT INTO workouts (id, boostcamp_id, performed_on, program_day, title)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(boostcamp_id) DO UPDATE SET
            performed_on=excluded.performed_on,
            program_day=excluded.program_day,
            title=excluded.title
         RETURNING id",
        params![
            w.id.to_string(),
            w.boostcamp_id,
            w.performed_on.to_string(),
            w.program_day,
            w.title
        ],
        |row| {
            let s: String = row.get(0)?;
            Uuid::try_parse(&s).map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))
        }
    )
}

pub fn insert_exercise(conn: &impl Exec, e: &ExercisePerformed) -> SqlResult<Uuid> {
    let muscles_json = serde_json::to_string(&e.muscles).unwrap_or("[]".to_string());
    let muscles_map_json = serde_json::to_string(&e.muscles_map).unwrap_or("{}".to_string());
    // Upsert by (workout_id, boostcamp_id) to overwrite on reruns
    conn.query_row(
        "INSERT INTO exercises (id, workout_id, boostcamp_id, name, exercise_type, muscles_json, muscles_map_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(workout_id, boostcamp_id) DO UPDATE SET
            name=excluded.name,
            exercise_type=excluded.exercise_type,
            muscles_json=excluded.muscles_json,
            muscles_map_json=excluded.muscles_map_json
         RETURNING id",
        params![
            e.id.to_string(),
            e.workout_id.to_string(),
            e.boostcamp_id,
            e.name,
            e.exercise_type,
            muscles_json,
            muscles_map_json
        ],
        |row| {
            let s: String = row.get(0)?;
            Uuid::try_parse(&s).map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))
        }
    )
}

pub fn insert_set(conn: &impl Exec, s: &SetPerformed) -> SqlResult<()> {
    conn.execute(
        "INSERT OR IGNORE INTO sets (id, exercise_id, weight, reps, rpe) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            s.id.to_string(),
            s.exercise_id.to_string(),
            s.weight,
            s.reps,
            s.rpe
        ],
    )?;
    Ok(())
}