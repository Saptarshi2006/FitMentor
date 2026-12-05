use std::sync::Arc;
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const PING_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct CacheService {
    redis_url: String,
    conn: Arc<tokio::sync::RwLock<Option<redis::aio::ConnectionManager>>>,
}

impl CacheService {
    pub async fn new(redis_url: &str) -> Self {
        let svc = Self {
            redis_url: redis_url.to_string(),
            conn: Arc::new(tokio::sync::RwLock::new(None)),
        };
        let _ = svc.get_conn().await;
        svc
    }

    async fn connect(&self) -> Option<redis::aio::ConnectionManager> {
        let client = match redis::Client::open(self.redis_url.as_str()) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("Redis client creation failed: {e}");
                return None;
            }
        };
        match tokio::time::timeout(CONNECT_TIMEOUT, redis::aio::ConnectionManager::new(client))
            .await
        {
            Ok(Ok(cm)) => Some(cm),
            Ok(Err(e)) => {
                tracing::warn!("Redis unavailable: {e}");
                None
            }
            Err(_) => {
                tracing::warn!("Redis connect timed out");
                None
            }
        }
    }

    pub async fn get_conn(&self) -> Option<redis::aio::ConnectionManager> {
        let cached = self.conn.read().await.clone();
        if let Some(cm) = cached {
            let mut probe = cm.clone();
            let mut ping_cmd = redis::Cmd::new();
            ping_cmd.arg("PING");
            let ping =
                tokio::time::timeout(PING_TIMEOUT, ping_cmd.query_async::<String>(&mut probe));
            match ping.await {
                Ok(Ok(_)) => return Some(cm),
                _ => {
                    tracing::warn!("Redis connection stale, reconnecting");
                    *self.conn.write().await = None;
                }
            }
        }
        let cm = self.connect().await?;
        *self.conn.write().await = Some(cm.clone());
        Some(cm)
    }

    pub async fn get(&self, key: &str) -> Option<String> {
        let mut conn = self.get_conn().await?;
        tokio::time::timeout(
            Duration::from_secs(5),
            redis::cmd("GET")
                .arg(key)
                .query_async::<Option<String>>(&mut conn),
        )
        .await
        .ok()?
        .ok()
        .flatten()
    }

    pub async fn set(&self, key: &str, value: &str, ttl_secs: u64) {
        let Some(mut conn) = self.get_conn().await else {
            return;
        };
        let _ = tokio::time::timeout(
            Duration::from_secs(5),
            redis::cmd("SETEX")
                .arg(key)
                .arg(ttl_secs)
                .arg(value)
                .query_async::<()>(&mut conn),
        )
        .await;
    }

    pub async fn delete(&self, key: &str) {
        let Some(mut conn) = self.get_conn().await else {
            return;
        };
        let _ = tokio::time::timeout(
            Duration::from_secs(5),
            redis::cmd("DEL").arg(key).query_async::<()>(&mut conn),
        )
        .await;
    }

    pub async fn invalidate_user(&self, user_id: &str) {
        self.delete(&format!("cache:user:{user_id}")).await;
        self.delete(&format!("cache:profile:{user_id}")).await;
    }

    pub async fn invalidate_today(&self, user_id: &str) {
        self.delete(&format!("cache:today:{user_id}")).await;
    }
}
