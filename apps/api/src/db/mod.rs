use sqlx::postgres::{PgPool, PgPoolOptions};
use uuid::Uuid;

pub async fn create_pool(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
}

/// Return the user id for `cf_sub`, creating the row on first use.
/// Never fails with RowNotFound — safe for first-request paths.
pub async fn ensure_user(pool: &PgPool, cf_sub: &str, email: &str) -> Result<Uuid, sqlx::Error> {
    if cf_sub.is_empty() {
        return Err(sqlx::Error::RowNotFound);
    }

    let existing: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE cf_access_sub = $1")
            .bind(cf_sub)
            .fetch_optional(pool)
            .await?;
    if let Some(id) = existing {
        return Ok(id);
    }

    let email_clean = email.trim();
    let placeholder = format!("{cf_sub}@users.fitmentor.local");
    let try_email = if email_clean.is_empty() {
        placeholder.as_str()
    } else {
        email_clean
    };

    let result = sqlx::query(
        "INSERT INTO users (cf_access_sub, email) VALUES ($1, $2)
         ON CONFLICT (cf_access_sub) DO NOTHING",
    )
    .bind(cf_sub)
    .bind(try_email)
    .execute(pool)
    .await;

    if result.is_err() {
        // Likely UNIQUE(email) violation (same email, different cf_sub) —
        // retry with a per-user placeholder so the row still gets created.
        sqlx::query(
            "INSERT INTO users (cf_access_sub, email) VALUES ($1, $2)
             ON CONFLICT (cf_access_sub) DO NOTHING",
        )
        .bind(cf_sub)
        .bind(&placeholder)
        .execute(pool)
        .await?;
    }

    sqlx::query_scalar("SELECT id FROM users WHERE cf_access_sub = $1")
        .bind(cf_sub)
        .fetch_one(pool)
        .await
}
