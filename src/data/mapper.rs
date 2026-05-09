use chrono::NaiveDate;
use uuid::Uuid;

use crate::data::models::{ExercisePerformed, SetPerformed, WorkoutPerformed};
use crate::data::response::HistoryFile;

pub struct MappedData {
    pub workouts: Vec<WorkoutPerformed>,
    pub exercises: Vec<ExercisePerformed>,
    pub sets: Vec<SetPerformed>,
}

pub fn map_history(history: HistoryFile) -> MappedData {
    let mut workouts = Vec::new();
    let mut exercises = Vec::new();
    let mut sets = Vec::new();

    for (date_str, workout_jsons) in history.data {
        let performed_on = NaiveDate::parse_from_str(&date_str, "%Y-%m-%d")
            .unwrap_or_else(|_| NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid date"));

        for (idx, wj) in workout_jsons.into_iter().enumerate() {
            let workout_id = Uuid::new_v4();
            let title_base = wj.name.unwrap_or_else(|| "Untitled Workout".to_string());
            let title = if idx > 0 { format!("{}-{}", title_base, idx) } else { title_base };

            workouts.push(WorkoutPerformed {
                id: workout_id,
                boostcamp_id: wj.id,
                performed_on,
                program_day: wj.day.unwrap_or(0),
                title,
            });

            for r in wj.records {
                let exercise_id = Uuid::new_v4();
                exercises.push(ExercisePerformed {
                    id: exercise_id,
                    workout_id,
                    boostcamp_id: r.id,
                    name: r.name.unwrap_or_else(|| "Unknown Exercise".to_string()),
                    exercise_type: r.exercise_type,
                    muscles: r.muscles,
                    muscles_map: r.muscles_list.to_map(),
                });

                for s in r.sets {
                    sets.push(SetPerformed {
                        id: Uuid::new_v4(),
                        exercise_id,
                        weight: s.archived_weight,
                        reps: s.archived_reps.round() as i32,
                        rpe: (s.archived_rpe != 0.0).then_some(s.archived_rpe),
                    });
                }
            }
        }
    }

    MappedData { workouts, exercises, sets }
}
