use axum::{extract::State, http::HeaderMap, Json};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::auth::middleware::AuthUser;
use crate::error::AppError;
use crate::AppState;

type HmacSha256 = Hmac<Sha256>;

#[derive(Deserialize)]
pub struct CheckoutRequest {
    pub tier: String, // "premium" or "pro"
}

#[derive(Serialize)]
pub struct CheckoutResponse {
    pub checkout_url: String,
}

/// POST /v1/subscriptions/checkout — Create Polar.sh checkout session.
pub async fn checkout(
    State(state): State<AppState>,
    AuthUser { user_id, .. }: AuthUser,
    Json(req): Json<CheckoutRequest>,
) -> Result<Json<CheckoutResponse>, AppError> {
    if req.tier != "premium" && req.tier != "pro" {
        return Err(crate::error::AppError::BadRequest(
            "Invalid tier. Must be 'premium' or 'pro'.".into(),
        ));
    }

    let product_id = match req.tier.as_str() {
        "premium" => &state.polar_premium_product_id,
        "pro" => &state.polar_pro_product_id,
        _ => unreachable!(),
    };

    if state.polar_access_token.is_empty() || product_id.is_empty() {
        return Err(crate::error::AppError::BadRequest(
            "Polar.sh not configured. Set POLAR_ACCESS_TOKEN and product IDs.".into(),
        ));
    }

    // Call Polar API to create checkout session
    let client = reqwest::Client::new();
    let resp = client
        .post("https://api.polar.sh/v1/checkouts/")
        .bearer_auth(&state.polar_access_token)
        .json(&serde_json::json!({
            "products": [product_id],
            "success_url": format!("{}/profile?checkout=success", state.app_url.trim_end_matches('/')),
            "metadata": {
                "user_id": user_id,
                "tier": req.tier,
            }
        }))
        .send()
        .await
        .map_err(|e| crate::error::AppError::Internal(anyhow::anyhow!("Polar API error: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        tracing::error!("Polar checkout failed: {body}");
        return Err(crate::error::AppError::BadRequest(format!(
            "Polar checkout failed: {body}"
        )));
    }

    let data: serde_json::Value = resp.json().await.map_err(|e| {
        crate::error::AppError::Internal(anyhow::anyhow!("Failed to parse Polar response: {e}"))
    })?;

    let checkout_url = data["url"]
        .as_str()
        .or_else(|| data["checkout_url"].as_str())
        .ok_or_else(|| {
            crate::error::AppError::Internal(anyhow::anyhow!("No checkout URL in Polar response"))
        })?;

    Ok(Json(CheckoutResponse {
        checkout_url: checkout_url.to_string(),
    }))
}

// --- Webhook ---

/// POST /v1/webhooks/polar — Handle Polar.sh webhook events.
pub async fn webhook_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<serde_json::Value>, AppError> {
    let secret = &state.polar_webhook_secret;
    if secret.is_empty() {
        return Err(crate::error::AppError::Unauthorized);
    }
    let webhook_id = headers
        .get("webhook-id")
        .and_then(|v| v.to_str().ok())
        .ok_or(AppError::Unauthorized)?;
    let timestamp = headers
        .get("webhook-timestamp")
        .and_then(|v| v.to_str().ok())
        .ok_or(AppError::Unauthorized)?;
    let signature = headers
        .get("webhook-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or(AppError::Unauthorized)?;
    let timestamp_seconds = timestamp
        .parse::<i64>()
        .map_err(|_| AppError::Unauthorized)?;
    if chrono::Utc::now().timestamp().abs_diff(timestamp_seconds) > 300 {
        return Err(AppError::Unauthorized);
    }
    if !verify_polar_signature(secret, webhook_id, timestamp, &body, signature) {
        return Err(AppError::Unauthorized);
    }

    let already_received: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM polar_webhook_events WHERE webhook_id = $1)",
    )
    .bind(webhook_id)
    .fetch_one(&state.pool)
    .await?;
    if already_received {
        return Ok(Json(serde_json::json!({ "received": true })));
    }

    let payload: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|e| crate::error::AppError::BadRequest(e.to_string()))?;

    let event_type = payload
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");

    tracing::info!("Polar webhook received: {event_type}");

    match event_type {
        "subscription.created" | "subscription.active" => {
            process_subscription_event(&state, &payload).await?;
        }
        "order.paid" => {
            // Only subscription-backed orders create/update subscriptions;
            // one-time orders are logged and skipped (never 500).
            if payload["data"]["subscription"].is_object() {
                process_subscription_event(&state, &payload).await?;
            } else {
                tracing::warn!("order.paid without embedded subscription — skipping");
            }
        }
        "subscription.canceled" | "subscription.expired" => {
            update_subscription_status(&state, &payload, "canceled").await?;
        }
        "subscription.uncanceled" => {
            update_subscription_status(&state, &payload, "active").await?;
        }
        "subscription.revoked" => {
            update_subscription_status(&state, &payload, "revoked").await?;
        }
        "subscription.updated" => {
            update_subscription_period(&state, &payload).await?;
        }
        _ => {
            tracing::info!("Unhandled Polar event: {event_type}");
        }
    }

    sqlx::query("INSERT INTO polar_webhook_events (webhook_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(webhook_id)
        .execute(&state.pool)
        .await?;

    Ok(Json(serde_json::json!({ "received": true })))
}

fn verify_polar_signature(
    secret: &str,
    webhook_id: &str,
    timestamp: &str,
    body: &[u8],
    header: &str,
) -> bool {
    let mut keys = vec![secret.as_bytes().to_vec()];
    if let Some(encoded_key) = secret.strip_prefix("whsec_") {
        if let Ok(decoded_key) = BASE64.decode(encoded_key) {
            keys.push(decoded_key);
        }
    }
    let signed = [
        webhook_id.as_bytes(),
        b".",
        timestamp.as_bytes(),
        b".",
        body,
    ]
    .concat();
    header
        .split_whitespace()
        .filter_map(|part| part.strip_prefix("v1,"))
        .any(|provided| {
            let Ok(provided_bytes) = BASE64.decode(provided) else {
                return false;
            };
            keys.iter().any(|key| {
                let Ok(mut mac) = HmacSha256::new_from_slice(key) else {
                    return false;
                };
                mac.update(&signed);
                let expected = mac.finalize().into_bytes();
                constant_time_eq_bytes(&provided_bytes, expected.as_slice())
            })
        })
}

async fn process_subscription_event(
    state: &AppState,
    payload: &serde_json::Value,
) -> Result<(), AppError> {
    let data = &payload["data"];
    // order.paid wraps the subscription under data.subscription; subscription.* events
    // carry the fields directly on data. Normalize both shapes here.
    let embedded = data["subscription"]
        .as_object()
        .map(|_| &data["subscription"]);

    let polar_sub_id = embedded
        .and_then(|s| s["id"].as_str())
        .or_else(|| data["id"].as_str())
        .unwrap_or("");
    let status = data["status"]
        .as_str()
        .or_else(|| embedded.and_then(|s| s["status"].as_str()))
        .unwrap_or("active");
    let product_id = embedded
        .and_then(|s| s["product_id"].as_str())
        .or_else(|| data["product_id"].as_str())
        .unwrap_or("");
    let price_id = embedded
        .and_then(|s| s["price_id"].as_str())
        .or_else(|| data["price_id"].as_str())
        .unwrap_or("");
    let current_period_start = embedded
        .and_then(|s| s["current_period_start"].as_str())
        .or_else(|| data["current_period_start"].as_str())
        .unwrap_or("");
    let current_period_end = embedded
        .and_then(|s| s["current_period_end"].as_str())
        .or_else(|| data["current_period_end"].as_str())
        .unwrap_or("");
    let cancel_at_period_end = embedded
        .and_then(|s| s["cancel_at_period_end"].as_bool())
        .or_else(|| data["cancel_at_period_end"].as_bool())
        .unwrap_or(false);

    if polar_sub_id.is_empty() {
        tracing::warn!("Polar event missing subscription id — skipping");
        return Ok(());
    }

    // Determine tier from product ID
    let tier = if product_id == state.polar_premium_product_id
        || price_id == state.polar_premium_price_id
    {
        "premium"
    } else if product_id == state.polar_pro_product_id || price_id == state.polar_pro_price_id {
        "pro"
    } else {
        "free"
    };

    // User resolution: checkout metadata (on order or subscription) → email fallback
    let user_id_str = data["metadata"]["user_id"]
        .as_str()
        .or_else(|| embedded.and_then(|s| s["metadata"]["user_id"].as_str()))
        .unwrap_or("");
    let email = data["user_email"]
        .as_str()
        .or_else(|| data["customer"]["email"].as_str())
        .or_else(|| embedded.and_then(|s| s["user_email"].as_str()))
        .unwrap_or("");

    let mut resolved: Option<uuid::Uuid> = None;
    if !user_id_str.is_empty() {
        resolved = sqlx::query_scalar("SELECT id FROM users WHERE cf_access_sub = $1")
            .bind(user_id_str)
            .fetch_optional(&state.pool)
            .await?;
    }
    if resolved.is_none() && !email.is_empty() {
        resolved = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(email)
            .fetch_optional(&state.pool)
            .await?;
    }

    match resolved {
        Some(uuid) => {
            upsert_subscription(
                state,
                SubscriptionRecord {
                    user_id: uuid,
                    polar_sub_id,
                    product_id,
                    price_id,
                    tier,
                    status,
                    current_period_start,
                    current_period_end,
                    cancel_at_period_end,
                },
            )
            .await?;
        }
        None => {
            // Never silently drop a paid event — log loudly so it can be replayed.
            tracing::warn!(
                "Polar event {event} could not be matched to a user (sub={polar_sub_id}, email={email}, metadata_user={user_id_str})",
                event = payload["type"].as_str().unwrap_or("unknown"),
            );
        }
    }

    Ok(())
}

struct SubscriptionRecord<'a> {
    user_id: uuid::Uuid,
    polar_sub_id: &'a str,
    product_id: &'a str,
    price_id: &'a str,
    tier: &'a str,
    status: &'a str,
    current_period_start: &'a str,
    current_period_end: &'a str,
    cancel_at_period_end: bool,
}

async fn upsert_subscription(
    state: &AppState,
    subscription: SubscriptionRecord<'_>,
) -> Result<(), AppError> {
    let pool = &state.pool;
    // Empty period strings (e.g. order.paid payloads) must bind as NULL, not ''
    let period_start = nonempty(subscription.current_period_start);
    let period_end = nonempty(subscription.current_period_end);
    sqlx::query(
        "INSERT INTO subscriptions
            (user_id, polar_sub_id, polar_product_id, polar_price_id, tier, status,
             current_period_start, current_period_end, cancel_at_period_end)
         VALUES ($1, $2, $3, $4, $5, $6, $7::timestamptz, $8::timestamptz, $9)
         ON CONFLICT (polar_sub_id) DO UPDATE SET
            user_id = EXCLUDED.user_id,
            polar_product_id = EXCLUDED.polar_product_id,
            polar_price_id = EXCLUDED.polar_price_id,
            tier = EXCLUDED.tier,
            status = EXCLUDED.status,
            current_period_start = COALESCE(EXCLUDED.current_period_start, subscriptions.current_period_start),
            current_period_end = COALESCE(EXCLUDED.current_period_end, subscriptions.current_period_end),
            cancel_at_period_end = EXCLUDED.cancel_at_period_end,
            updated_at = now()",
    )
    .bind(subscription.user_id)
    .bind(subscription.polar_sub_id)
    .bind(subscription.product_id)
    .bind(subscription.price_id)
    .bind(subscription.tier)
    .bind(subscription.status)
    .bind(period_start)
    .bind(period_end)
    .bind(subscription.cancel_at_period_end)
    .execute(pool)
    .await?;

    Ok(())
}

fn nonempty(s: &str) -> Option<&str> {
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

async fn update_subscription_status(
    state: &AppState,
    payload: &serde_json::Value,
    status: &str,
) -> Result<(), AppError> {
    let data = &payload["data"];
    let polar_sub_id = data["id"].as_str().unwrap_or("");

    if !polar_sub_id.is_empty() {
        let result = sqlx::query(
            "UPDATE subscriptions SET status = $2, updated_at = now() WHERE polar_sub_id = $1",
        )
        .bind(polar_sub_id)
        .bind(status)
        .execute(&state.pool)
        .await?;

        if result.rows_affected() > 0 {
            return Ok(());
        }
    }

    Ok(())
}

async fn update_subscription_period(
    state: &AppState,
    payload: &serde_json::Value,
) -> Result<(), AppError> {
    let data = &payload["data"];
    let polar_sub_id = data["id"].as_str().unwrap_or("");
    let current_period_start = data["current_period_start"].as_str().unwrap_or("");
    let current_period_end = data["current_period_end"].as_str().unwrap_or("");
    let cancel_at_period_end = data["cancel_at_period_end"].as_bool().unwrap_or(false);

    if !polar_sub_id.is_empty() {
        let result = sqlx::query(
            "UPDATE subscriptions SET
                current_period_start = COALESCE($2::timestamptz, current_period_start),
                current_period_end = COALESCE($3::timestamptz, current_period_end),
                cancel_at_period_end = $4, updated_at = now()
             WHERE polar_sub_id = $1",
        )
        .bind(polar_sub_id)
        .bind(nonempty(current_period_start))
        .bind(nonempty(current_period_end))
        .bind(cancel_at_period_end)
        .execute(&state.pool)
        .await?;

        if result.rows_affected() > 0 {
            return Ok(());
        }
    }

    Ok(())
}

fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b) {
        diff |= x ^ y;
    }
    diff == 0
}
