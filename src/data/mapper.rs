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
    // Transform the nested input structure into parallel, flat collections
    // using iterator combinators to avoid mutable accumulation.
    let per_workout = history
        .data
        .into_iter()
        .flat_map(|(date_str, workouts)| {
            let performed_on = NaiveDate
                ::parse_from_str(&date_str, "%Y-%m-%d")
                .unwrap_or_else(|_| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap());

            workouts.into_iter().enumerate().map(move |(idx, wj)| {
                let workout_id = Uuid::new_v4();
                let title_base = wj.name.clone().unwrap_or_else(|| "Untitled Workout".to_string());
                let title = if idx > 0 { format!("{}-{}", title_base, idx) } else { title_base };

                let workout = WorkoutPerformed {
                    id: workout_id,
                    boostcamp_id: wj.id.clone(),
                    performed_on,
                    program_day: wj.day.unwrap_or(0),
                    title,
                };

                let per_exercise: Vec<(ExercisePerformed, Vec<SetPerformed>)> = wj
                    .records
                    .into_iter()
                    .map(|r| {
                        let exercise_id = Uuid::new_v4();
                        let exercise = ExercisePerformed {
                            id: exercise_id,
                            workout_id,
                            boostcamp_id: r.id,
                            name: r.name.unwrap_or_else(|| "Unknown Exercise".to_string()),
                            exercise_type: r.exercise_type,
                            muscles: r.muscles,
                            muscles_map: r.muscles_list.to_map(),
                        };

                        let sets = r
                            .sets
                            .into_iter()
                            .map(|s| SetPerformed {
                                id: Uuid::new_v4(),
                                exercise_id,
                                weight: s.archived_weight,
                                reps: s.archived_reps.round() as i32,
                                rpe: (s.archived_rpe != 0.0).then_some(s.archived_rpe),
                            })
                            .collect();

                        (exercise, sets)
                    })
                    .collect();

                (workout, per_exercise)
            })
        })
        .collect::<Vec<_>>();

    let workouts: Vec<WorkoutPerformed> = per_workout.iter().map(|(w, _)| w.clone()).collect();
    let exercises: Vec<ExercisePerformed> = per_workout
        .iter()
        .flat_map(|(_, es)| es.iter().map(|(e, _)| e.clone()))
        .collect();
    let sets: Vec<SetPerformed> = per_workout
        .into_iter()
        .flat_map(|(_, es)| es.into_iter().flat_map(|(_, ss)| ss.into_iter()))
        .collect();

    MappedData { workouts, exercises, sets }
}
