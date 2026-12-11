# Standalone quick start

This guide brings up the complete Iris-Bot vertical slice locally:

```
browser ── widget ──> Gateway :8088 ──> Runtime (internal :8083) ──> LLM Gateway (internal :8082)
                          │                                     │
                          │ Engine + host tools + MCP            │ BYO / local model
                          ▼                                     ▼
                      Engine :8081  <── signals ───────────  provider
                          │                    │
                          │                    └──► MCP server (host-owned)
                          ▼
                     PostgreSQL
```

The console is served at <http://localhost:8080> and the demo storefront at
<http://localhost:8080/demo/>. The Gateway also serves `/widget.js` and
`/iris.js`, so the widget needs no CDN. A demo MCP server is exposed at
<http://localhost:8091/mcp>.

## 1. Start the stack

```sh
cd iris-bot
cp .env.example .env     # optional for the first run
docker compose up --build
```

The first build compiles the Rust services and can take a few minutes. Compose
waits for Postgres, then starts the Engine, LLM Gateway, Runtime, Gateway,
console, and the demo MCP server. The Engine applies its migrations on startup;
each Gateway service uses
its own database (`iris_engine`, `iris_llm`, `iris_gateway`) inside the same
Postgres container.

Check status:

```sh
docker compose ps
curl -s http://localhost:8088/health
```

## 2. Connect the console

Open <http://localhost:8080> and use:

| Field | Value |
| --- | --- |
| Gateway URL | `http://localhost:8088` |
| Admin token | `GATEWAY_ADMIN_TOKEN` from `.env` (default `dev-gateway-admin-token-change-me`) |

The token is kept in browser local storage. It is only sent to the Gateway, not
to the widget or the runtime.

## 3. Create a project

Click **New**. The defaults are enough for the demo:

- **Allowed origins**: `http://localhost:8080` (the console and demo origin).
- **Assistant name**: `Iris`.
- Creating the project also configures the offline **mock** provider, so the
  first conversation works without an API key.

Open the **Widget** tab and click **Open demo storefront**. The demo URL carries
the widget key and Gateway URL as query parameters. Click the Iris bubble and
send a message such as:

> The password reset button does nothing on mobile and I cannot log in.

Then ask:

> What should I build next?

The assistant calls the read-only `get_decisions` tool. The reply lists ranked
product decisions produced by the Engine, not an invented roadmap. The
**Overview** tab shows the decision, its case, the signal, and the conversation.

## 4. Run the automated smoke test

```sh
python3 scripts/smoke.py
```

The script creates a project, configures the mock provider, sends a friction
signal, asks what to build next, and asserts that at least one ranked decision
exists. It also registers a custom HTTP tool, executes it, and checks the audit
trail; stores knowledge and a taxonomy; discovers and calls an MCP tool; pauses
a write tool for approval and approves it; and verifies that the chat rate
limit triggers. It prints the console and demo URLs for inspection.

## 5. Configure a real model

Open the project's **Assistant** tab. Provider keys are encrypted at rest by the
LLM Gateway with `LLM_ENCRYPTION_KEY` and are never sent to the Runtime.

| Provider | Model example | Base URL |
| --- | --- | --- |
| Mock | `mock-iris` | — |
| OpenAI | `gpt-4o-mini` | `https://api.openai.com/v1` |
| OpenRouter | `openai/gpt-4o-mini` | `https://openrouter.ai/api/v1` |
| Groq | `llama-3.1-8b-instant` | `https://api.groq.com/openai/v1` |
| Ollama (host) | `llama3.1` | `http://host.docker.internal:11434/v1` |
| Custom | any OpenAI-compatible model | your server's `/v1` URL |

Use **Test** after saving. The LLM Gateway records prompt/completion tokens,
latency, and status per project. **Usage** shows today's tokens, the total, and
the optional daily limit. `LLM_DAILY_TOKEN_LIMIT=0` means unlimited; a positive
value rejects turns after the daily budget is exhausted. Managed plans can use
this metering for fair use without charging per token.

For Ollama on Linux, the compose file already maps
`host.docker.internal:host-gateway`. Make sure Ollama listens on an address
reachable from the container (`OLLAMA_HOST=0.0.0.0`).

## 6. Embed the widget on any site

The Widget tab provides a snippet like:

```html
<script src="http://localhost:8088/widget.js"
        data-api-key="qbe_live_..."
        data-api-url="http://localhost:8088"
        async></script>
```

The widget key can only submit signals and start chats. The Gateway enforces the
project's allowed origins server-side. Conversations and tool execution stay in
the Gateway; the browser history is no longer authoritative.

For production, put the Gateway behind HTTPS, set `GATEWAY_PUBLIC_URL` to its
public origin, and add every embedding origin to the project.

## 7. Add a project tool

The **Tools** tab registers HTTP tools that the assistant can call for this
project. A tool declares a JSON Schema; `GET` arguments are sent as query
parameters and `POST` arguments as a JSON body. Header values are encrypted with
`GATEWAY_ENCRYPTION_KEY` and never returned by the API.

The demo stack serves an example payload at `http://console/demo/tool.json`.
Register it with:

- **Name**: `lookup_order`
- **Description**: `Look up the demo order status and carrier.`
- **Method**: `GET`
- **URL**: `http://console/demo/tool.json`
- **Parameters**: `{"type":"object","properties":{},"required":[]}`

Click **Save tool**, then **Test**. The result and the audit entry appear below.
With the offline mock provider, name the tool explicitly in chat (for example
`Use lookup_order to check order A-1042.`) so the deterministic demo calls it;
real providers choose from the catalog on their own.
`GATEWAY_ALLOW_PRIVATE_TOOL_URLS=true` is a development default so the Gateway
can reach the console container; set it to `false` in production unless tools
intentionally live on private hosts. Redirects are not followed, and loopback,
private, and link-local destinations are blocked when the flag is off.

## 8. Add project knowledge and taxonomy

The **Knowledge** tab stores documents per project. The Gateway matches them
against the visitor message and injects the matching ones into the system prompt
as trusted reference material. Title matches weigh more than body matches, and
the injected text is bounded by a prompt budget. When nothing matches, only the
most recent document is used as general context, so a large knowledge base
cannot flood the prompt.

The same tab holds the project taxonomy: the categories your product speaks in.
Each entry has a `name`, an optional `description`, and optional `keywords`.

```json
[
  { "name": "checkout", "description": "Cart, payment, and order placement.", "keywords": ["cart", "payment"] },
  { "name": "delivery", "description": "Shipping, carriers, and delivery times.", "keywords": ["shipping"] }
]
```

Host-wide rules that must always apply go in **Settings → Host instructions**;
they are appended to the system prompt as trusted project-owner instructions.

## 9. Connect an MCP server

The **MCP** tab registers Model Context Protocol servers over Streamable HTTP.
The Gateway initializes the session, discovers the tools, and exposes them under
a namespaced identifier such as `mcp__demo__search_orders_1a2b3c4d`.

The demo stack ships an MCP server with two tools:

- **Name**: `demo`
- **URL**: `http://mcp-demo:8091/mcp`

Saving the server runs discovery automatically; **Refresh tools** repeats it.
Under **Tool grants** you can disable a tool or mark it as **Require approval**.
A tool that requires approval is not executed on the first call: the Gateway
records the request in the **Approval queue** and answers the assistant with
`approval_required`. Approve it in the console and the next call runs the tool
once; the approval is then consumed.

With the offline mock provider, name the tool explicitly in chat (for example
`Use search_orders to find order "A-1042".`) so the deterministic demo calls
it.

## 10. Limit chat traffic

**Settings** exposes two limits per project:

- **Chat rate limit** — turns per minute for the whole project.
- **Visitor rate limit** — turns per minute for a single visitor id.

Both are enforced by the Gateway with shared PostgreSQL counters, so multiple
Gateway instances see the same budget. An over-limit request gets `429` and a
`Retry-After` header.

## Contracts

### Public widget API

| Route | Purpose |
| --- | --- |
| `POST /widget/verify` | Validates a widget key and returns assistant settings. |
| `POST /widget/analyze` | Accepts meaningful widget events and turns them into signals. |
| `POST /widget/chat` | SSE stream (`token`, `done`, `error`) or JSON when `stream:false`. |
| `POST /v1/chat` | Non-streaming JSON chat for scripts and tests. |

All public routes use `Authorization: Bearer <widget_key>`. Each project must
configure at least one allowed HTTP(S) origin; browser requests must match it.
Requests without an `Origin` header remain available for trusted server-side
integrations.

### Admin API

All admin routes use `x-gateway-admin-token` (or a Bearer admin token).

| Route | Purpose |
| --- | --- |
| `GET/POST /v1/admin/projects` | List or create projects. |
| `GET/PATCH /v1/admin/projects/{id}` | Read or update a project. |
| `GET /v1/admin/projects/{id}/snippet` | Widget embed snippet. |
| `GET /v1/admin/projects/{id}/decisions` | Ranked decisions from the Engine. |
| `GET /v1/admin/projects/{id}/cases` | Cases from the Engine. |
| `GET /v1/admin/projects/{id}/signals` | Signals visible to the project. |
| `POST /v1/admin/projects/{id}/signals` | Queue a signal. |
| `GET /v1/admin/projects/{id}/conversations` | Gateway-owned conversations. |
| `GET /v1/admin/conversations/{id}` | Full conversation transcript. |
| `GET/POST /v1/admin/projects/{id}/tools` | List or register custom HTTP tools. |
| `PATCH/DELETE /v1/admin/projects/{id}/tools/{tool_id}` | Update or delete a tool. |
| `POST /v1/admin/projects/{id}/tools/{tool_id}/test` | Execute a tool with test arguments. |
| `GET/POST /v1/admin/projects/{id}/knowledge` | List or add knowledge documents. |
| `PATCH/DELETE /v1/admin/projects/{id}/knowledge/{knowledge_id}` | Update or delete a document. |
| `GET/POST /v1/admin/projects/{id}/mcp/servers` | List or register MCP servers. |
| `PATCH/DELETE /v1/admin/projects/{id}/mcp/servers/{server_id}` | Update or remove a server. |
| `POST /v1/admin/projects/{id}/mcp/servers/{server_id}/refresh` | Re-run tool discovery. |
| `PATCH /v1/admin/projects/{id}/mcp/tools/{tool_id}` | Enable a tool or require approval. |
| `GET /v1/admin/projects/{id}/approvals` | Approval requests for the project. |
| `POST /v1/admin/projects/{id}/approvals/{approval_id}/approve` | Approve a tool call. |
| `POST /v1/admin/projects/{id}/approvals/{approval_id}/deny` | Deny a tool call. |
| `GET /v1/admin/projects/{id}/audit` | Recent tool-call and test audit events. |
| `GET/PUT /v1/admin/projects/{id}/llm` | Read or configure the provider. |
| `POST /v1/admin/projects/{id}/llm/test` | Test the configured provider. |
| `GET /v1/admin/projects/{id}/usage` | Token metering and daily limit. |
| `POST /v1/admin/projects/{id}/refresh` | Rebuild Engine case aggregates. |

### Managed parity (optional, QuickBit Cloud or self-hosted operator)

The same OSS stack supports managed LLM plans, white-label branding, and
control-plane adapter contracts. They are completely optional — a standalone
install works without them.

| Route | Purpose |
| --- | --- |
| `GET /v1/admin/plans` | List managed LLM plans (fair-use budgets, model allowlists, cost rates). |
| `PUT /v1/admin/plans/{id}` | Create or update a plan. |
| `GET/PUT/DELETE /v1/admin/projects/{id}/plan` | Assign, view, or remove a plan from a project. |
| `GET /v1/admin/projects/{id}/plan` | View plan entitlements, remaining budgets, and usage. |
| `GET /v1/admin/grants` | Issue a scoped gateway grant (control-plane adapter). |
| `GET /widget/branding/{project_id}` | Public endpoint: brand name, primary color, logo, custom CSS. |
| `GET /v1/admin/projects/{id}/snippet` | Snippet now includes `data-brand-*` attributes for the widget. |

Managed LLM plans add fair-use enforcement on top of the existing metering:
- Daily and monthly token budgets with UTC reset.
- Request rate (requests per minute) with `Retry-After` on 429.
- Max tokens per response (clamped by the plan).
- Model allowlist (case-insensitive, empty = no restriction).
- Internal cost accounting (prompt/completion micros per 1k tokens).
- Operator-owned managed provider credentials (`LLM_MANAGED_PROVIDER`, `LLM_MANAGED_API_KEY`,
  `LLM_MANAGED_MODEL`, `LLM_MANAGED_BASE_URL`). Projects on a managed plan with
  `managed: true` use these credentials instead of their own BYO key.

White-label branding is stored per project and surfaced in the widget snippet
and the `/widget/branding/{project_id}` endpoint:
- `brand_name` — overrides the project name in the widget UI.
- `brand_primary_color` — hex (`#RRGGBB`, `#RGB`) or CSS color name.
- `brand_logo_url` — HTTPS logo URL.
- `brand_custom_css` — raw CSS injected into the widget iframe.

The control-plane adapter contract lets QuickBit Cloud (or any operator) issue
short-lived **scoped gateway grants** that authorize narrow Engine operations
(e.g., submitting a signal from a conversation) without sharing the Engine
service key:
```
POST /v1/admin/grants
{
  "project_id": "...",
  "scopes": ["engine:signals:write"],
  "ttl_seconds": 3600
}
→ { "grant": "payload.signature", "scopes": [...], "expires_in": 3600 }
```
The grant is HMAC-SHA256 signed with `IRIS_INTERNAL_SIGNING_KEY` and verified
by the Gateway when executing the scoped operation.

### Internal boundaries

- The Gateway signs a turn token (HMAC-SHA256) scoped to one project and one
  conversation. The Runtime and LLM Gateway verify it with
  `IRIS_INTERNAL_SIGNING_KEY`.
- The Runtime holds no provider keys, no database credentials, and no Engine
  credentials. It only knows the LLM Gateway URL and the signing key.
- The LLM Gateway owns provider credentials and model selection. It exposes an
  OpenAI-compatible `/v1/chat/completions` endpoint for the Runtime.
- The Engine owns signals, clusters, cases, insights, recommendations, and
  ranking. It has no conversation or provider code.

## Operations

```sh
docker compose logs -f gateway
docker compose logs -f engine
docker compose down          # keep data
docker compose down -v       # delete Postgres data and start clean
```

The Engine, LLM Gateway, Runtime, and Gateway publish host ports for local
development and debugging. For a production deployment, expose only the Gateway
and console (plus the Engine if trusted servers need direct signal ingestion),
and keep the LLM Gateway, Runtime, and Postgres on a private network. The
Postgres port is never published.

The Postgres password and all secrets in `.env` are development defaults. Before
exposing the stack, replace them and terminate TLS in front of the published
Gateway, Engine, and console.

## Troubleshooting

**The console says it cannot connect.** Confirm `docker compose ps` shows the
Gateway as healthy and that `GATEWAY_PUBLIC_URL`/the port mapping is
`http://localhost:8088`.

**The widget does not render.** It only initializes after `/widget/verify`
succeeds. Check the browser console for CORS or 401 errors, and confirm the
embedding origin is in the project's allowed origins. Set every site origin
that embeds the widget when creating or editing the project.

**Decisions are empty.** Signals are processed asynchronously in about 300 ms.
Wait a moment and refresh. A signal must contain at least three characters and
pass the Engine's deterministic validation.

**The assistant replies with the offline demo text.** A real provider is not
configured, or the provider test failed. Open **Assistant**, save a provider,
and run **Test**.

**Ports are already in use.** Override `CONSOLE_PORT`, `ENGINE_PORT`,
`LLM_GATEWAY_PORT`, `RUNTIME_PORT`, or `GATEWAY_PORT` in `.env`. If you change
the Gateway port, update `GATEWAY_PUBLIC_URL` and reconnect the console.
