CREATE TABLE IF NOT EXISTS community_posts (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    TEXT NOT NULL,
    body       JSONB NOT NULL DEFAULT '{}',
    parent_id  UUID REFERENCES community_posts(id) ON DELETE CASCADE,
    reshare_id UUID REFERENCES community_posts(id) ON DELETE SET NULL,
    hidden     BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS community_likes (
    post_id UUID NOT NULL REFERENCES community_posts(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL,
    PRIMARY KEY (post_id, user_id)
);

CREATE TABLE IF NOT EXISTS community_notifications (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id    TEXT NOT NULL,
    actor_id   TEXT NOT NULL,
    post_id    UUID REFERENCES community_posts(id) ON DELETE CASCADE,
    type       TEXT NOT NULL,
    read       BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS community_reports (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    reporter_id TEXT NOT NULL,
    post_id     UUID NOT NULL REFERENCES community_posts(id) ON DELETE CASCADE,
    reason      TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS community_blocks (
    blocker_id  TEXT NOT NULL,
    blocked_id  TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker_id, blocked_id)
);

CREATE INDEX IF NOT EXISTS idx_community_posts_created ON community_posts(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_community_posts_parent ON community_posts(parent_id);
CREATE INDEX IF NOT EXISTS idx_community_posts_user ON community_posts(user_id);
CREATE INDEX IF NOT EXISTS idx_community_likes_post ON community_likes(post_id);
CREATE INDEX IF NOT EXISTS idx_community_notifications_user ON community_notifications(user_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_community_notifications_unread ON community_notifications(user_id) WHERE NOT read;
CREATE INDEX IF NOT EXISTS idx_community_reports_post ON community_reports(post_id);
CREATE INDEX IF NOT EXISTS idx_community_posts_text_gin ON community_posts USING GIN (to_tsvector('english', body->>'text'));
