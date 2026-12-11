CREATE TABLE IF NOT EXISTS gateway_projects (
    id UUID PRIMARY KEY,
    engine_project_id UUID NOT NULL UNIQUE,
    name TEXT NOT NULL,
    allowed_origins JSONB NOT NULL DEFAULT '[]'::jsonb,
    widget_key TEXT NOT NULL,
    widget_key_hash BYTEA NOT NULL UNIQUE,
    engine_service_key_enc TEXT NOT NULL,
    assistant_name TEXT NOT NULL DEFAULT 'Iris',
    system_prompt TEXT NOT NULL,
    greeting TEXT NOT NULL DEFAULT 'Olá! Sou a Iris. Em que posso ajudar?',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS gateway_conversations (
    id UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES gateway_projects(id) ON DELETE CASCADE,
    visitor_id TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS gateway_conversations_project_idx
    ON gateway_conversations (project_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS gateway_messages (
    id BIGSERIAL PRIMARY KEY,
    conversation_id UUID NOT NULL REFERENCES gateway_conversations(id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK (role IN ('system', 'user', 'assistant', 'tool')),
    content TEXT NOT NULL DEFAULT '',
    tool_calls JSONB,
    tool_call_id TEXT,
    name TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS gateway_messages_conversation_idx
    ON gateway_messages (conversation_id, id);

CREATE TABLE IF NOT EXISTS gateway_turns (
    id BIGSERIAL PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES gateway_projects(id) ON DELETE CASCADE,
    conversation_id UUID NOT NULL REFERENCES gateway_conversations(id) ON DELETE CASCADE,
    usage JSONB NOT NULL DEFAULT '{}'::jsonb,
    latency_ms BIGINT NOT NULL DEFAULT 0,
    rounds INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS gateway_turns_project_idx
    ON gateway_turns (project_id, created_at DESC);
