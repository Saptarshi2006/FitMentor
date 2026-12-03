pub mod ai_plans;
pub mod coach_log;
pub mod coach_sessions;
pub mod health;
pub mod internal;
pub mod logs;
pub mod payments;
pub mod user;
pub mod workout_complete;

use axum::Router;

use crate::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        // Health
        .route("/v1/health", axum::routing::get(health::health))
        // User & Profile
        .route("/v1/user/me", axum::routing::get(user::get_me))
        .route(
            "/v1/user/exists",
            axum::routing::get(user::check_user_exists),
        )
        .route(
            "/v1/user/subscription",
            axum::routing::get(user::get_subscription),
        )
        .route("/v1/user/sync", axum::routing::post(user::sync_user))
        .route("/v1/user/profile", axum::routing::put(user::update_profile))
        .route(
            "/v1/user/profile/protein-target",
            axum::routing::put(user::update_protein_target),
        )
        // Daily Logs
        .route("/v1/logs/today", axum::routing::get(logs::get_today))
        .route("/v1/logs/today", axum::routing::put(logs::upsert_today))
        .route("/v1/logs", axum::routing::get(logs::get_range))
        .route("/v1/logs/streak", axum::routing::get(logs::get_streak))
        // Coach Sessions
        .route(
            "/v1/coach/sessions",
            axum::routing::get(coach_sessions::list).post(coach_sessions::create),
        )
        .route(
            "/v1/coach/sessions/{id}",
            axum::routing::get(coach_sessions::get).delete(coach_sessions::delete),
        )
        .route("/v1/coach/log", axum::routing::post(coach_log::log))
        // AI Plans (daily cached)
        .route(
            "/v1/meal/today",
            axum::routing::get(ai_plans::get_meal_plan).put(ai_plans::upsert_meal_plan),
        )
        .route(
            "/v1/workout/today",
            axum::routing::get(ai_plans::get_workout_plan).put(ai_plans::upsert_workout_plan),
        )
        .route(
            "/v1/plans/generate",
            axum::routing::post(ai_plans::generate),
        )
        // AI Tools advice (daily cached)
        .route(
            "/v1/tools/bmi-advice",
            axum::routing::get(ai_plans::get_bmi_advice).put(ai_plans::upsert_bmi_advice),
        )
        .route(
            "/v1/tools/sleep-advice",
            axum::routing::get(ai_plans::get_sleep_advice).put(ai_plans::upsert_sleep_advice),
        )
        .route(
            "/v1/tools/injury-advice",
            axum::routing::get(ai_plans::get_injury_advice).put(ai_plans::upsert_injury_advice),
        )
        .route(
            "/v1/tools/form-advice",
            axum::routing::get(ai_plans::get_form_advice).put(ai_plans::upsert_form_advice),
        )
        // Workout completions
        .route(
            "/v1/workout/complete",
            axum::routing::post(workout_complete::complete),
        )
        .route(
            "/v1/workout/completions",
            axum::routing::get(workout_complete::completions),
        )
        // Payments (Epic 7)
        .route(
            "/v1/subscriptions/checkout",
            axum::routing::post(payments::checkout),
        )
        .route(
            "/v1/webhooks/polar",
            axum::routing::post(payments::webhook_handler),
        )
        // Internal (server-to-server, behind API shared secret)
        .route(
            "/v1/internal/quota/check-and-consume",
            axum::routing::post(internal::check_and_consume),
        )
}
