-- Per-project HTTP tools and the assistant audit trail.

CREATE TABLE IF NOT EXISTS gateway_tools (
    id UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES gateway_projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    parameters JSONB NOT NULL DEFAULT '{"type":"object","properties":{}}'::jsonb,
    method TEXT NOT NULL DEFAULT 'POST' CHECK (method IN ('GET', 'POST')),
    url TEXT NOT NULL,
    headers_enc TEXT NOT NULL DEFAULT '',
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    timeout_ms INTEGER NOT NULL DEFAULT 10000,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (project_id, name)
);

CREATE INDEX IF NOT EXISTS gateway_tools_project_idx
    ON gateway_tools (project_id, created_at);

CREATE TABLE IF NOT EXISTS gateway_audit_events (
    id BIGSERIAL PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES gateway_projects(id) ON DELETE CASCADE,
    conversation_id UUID REFERENCES gateway_conversations(id) ON DELETE SET NULL,
    kind TEXT NOT NULL,
    tool_name TEXT,
    ok BOOLEAN,
    latency_ms BIGINT,
    detail JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS gateway_audit_project_idx
    ON gateway_audit_events (project_id, created_at DESC);
