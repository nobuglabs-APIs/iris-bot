-- Project knowledge, taxonomy, chat rate limits, and MCP grants/approvals.

ALTER TABLE gateway_projects
    ADD COLUMN IF NOT EXISTS instructions TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS taxonomy JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS chat_rate_limit_per_minute INTEGER NOT NULL DEFAULT 60,
    ADD COLUMN IF NOT EXISTS visitor_rate_limit_per_minute INTEGER NOT NULL DEFAULT 20;

CREATE TABLE IF NOT EXISTS gateway_knowledge (
    id UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES gateway_projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS gateway_knowledge_project_idx
    ON gateway_knowledge (project_id, created_at);

CREATE TABLE IF NOT EXISTS gateway_rate_limits (
    project_id UUID NOT NULL REFERENCES gateway_projects(id) ON DELETE CASCADE,
    scope TEXT NOT NULL,
    window_started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project_id, scope)
);

CREATE TABLE IF NOT EXISTS gateway_mcp_servers (
    id UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES gateway_projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    url TEXT NOT NULL,
    headers_enc TEXT NOT NULL DEFAULT '',
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    session_id TEXT NOT NULL DEFAULT '',
    protocol_version TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (project_id, name)
);

CREATE TABLE IF NOT EXISTS gateway_mcp_tools (
    id UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES gateway_projects(id) ON DELETE CASCADE,
    server_id UUID NOT NULL REFERENCES gateway_mcp_servers(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    qualified_name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    parameters JSONB NOT NULL DEFAULT '{"type":"object","properties":{}}'::jsonb,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    requires_approval BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (project_id, qualified_name),
    UNIQUE (server_id, name)
);

CREATE INDEX IF NOT EXISTS gateway_mcp_tools_project_idx
    ON gateway_mcp_tools (project_id, qualified_name);

CREATE TABLE IF NOT EXISTS gateway_tool_approvals (
    id UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES gateway_projects(id) ON DELETE CASCADE,
    conversation_id UUID NOT NULL REFERENCES gateway_conversations(id) ON DELETE CASCADE,
    tool_name TEXT NOT NULL,
    arguments JSONB NOT NULL DEFAULT '{}'::jsonb,
    arguments_hash TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'denied', 'consumed')),
    detail JSONB NOT NULL DEFAULT '{}'::jsonb,
    requested_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_at TIMESTAMPTZ,
    consumed_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS gateway_tool_approvals_project_idx
    ON gateway_tool_approvals (project_id, status, requested_at DESC);

CREATE INDEX IF NOT EXISTS gateway_tool_approvals_match_idx
    ON gateway_tool_approvals (conversation_id, tool_name, arguments_hash, status);
