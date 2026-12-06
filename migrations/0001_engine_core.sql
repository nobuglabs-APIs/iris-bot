CREATE TABLE engine_projects (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    allowed_origins JSONB NOT NULL DEFAULT '[]'::jsonb,
    rate_window_started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    rate_window_count INTEGER NOT NULL DEFAULT 0,
    rate_limit_per_minute INTEGER NOT NULL DEFAULT 60,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE engine_api_keys (
    id UUID PRIMARY KEY,
    engine_project_id UUID NOT NULL REFERENCES engine_projects(id) ON DELETE CASCADE,
    key_hash BYTEA NOT NULL UNIQUE,
    permissions TEXT[] NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at TIMESTAMPTZ
);

CREATE INDEX engine_api_keys_project_idx ON engine_api_keys(engine_project_id);

CREATE TABLE engine_signals (
    id UUID PRIMARY KEY,
    engine_project_id UUID NOT NULL REFERENCES engine_projects(id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('queued', 'processing', 'processed', 'invalid', 'failed')),
    payload JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    processed_at TIMESTAMPTZ,
    error TEXT
);

CREATE INDEX engine_signals_project_created_idx
    ON engine_signals(engine_project_id, created_at DESC);
CREATE INDEX engine_signals_queue_idx
    ON engine_signals(created_at) WHERE status = 'queued';
