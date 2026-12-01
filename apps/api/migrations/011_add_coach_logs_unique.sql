CREATE UNIQUE INDEX IF NOT EXISTS idx_coach_logs_user_container
    ON coach_logs(user_id, container_tag);
