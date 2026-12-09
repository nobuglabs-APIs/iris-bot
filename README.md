# Iris-Bot

Open-source Iris-Bot: a standalone Rust signal-processing engine, HTTP API, and
embeddable widget for any website. It captures friction signals, turns them into
cases, insights, recommendations, and decisions about what to build next, and it
is designed to host the Iris assistant without requiring a QuickBit account.

QuickBit Cloud is the first managed host and the private control plane for
users, organizations, workspaces, billing, and provisioning. Those APIs remain
in the private `quickbitlive-api` repository. The OSS core must not depend on
them.

The repository is licensed under MIT. The widget package is published as
`@iris-bot/widget` on npm.

The target architecture, ownership boundaries, and the two product loops
(intelligence and assistant) are documented in
[docs/PLATFORM_ARCHITECTURE.md](docs/PLATFORM_ARCHITECTURE.md).

## Quick start (standalone stack)

Requires Docker with Compose v2. The defaults are development-only; the stack is
fully local, including an offline mock model, so no API key is needed for the
first run.

```sh
cp .env.example .env        # optional for the demo; replace secrets for anything shared
docker compose up --build
```

Open <http://localhost:8080>, connect with the Gateway URL
`http://localhost:8088` and the `GATEWAY_ADMIN_TOKEN` from `.env` (the compose
default is `dev-gateway-admin-token-change-me`), create a project, and open the
demo storefront from the Widget tab. Ask Iris a question, then ask **“what
should I build next?”**. The answer comes from the Engine's ranked decisions,
not from the model's imagination.

Validate the same flow without a browser:

```sh
python3 scripts/smoke.py
```

See [docs/STANDALONE_QUICKSTART.md](docs/STANDALONE_QUICKSTART.md) for the full
walkthrough, provider configuration, and troubleshooting.

## Repository contents

- `src/`: standalone Rust Engine API: engine-project provisioning, signal
  ingestion/read endpoints, a persistent processing queue, and health routes.
- `crates/iris-bot-engine/`: standalone Rust engine crate. It ports signal
  normalization, validation, the legacy rule enrichment, and the deterministic
  half of the active Brain stage: category, intent, technical failure detection,
  severity, quality, confidence, keywords, entities, and impact estimates.
- `crates/iris-bot-internal/`: shared HMAC turn-token signing and
  AES-256-GCM secret encryption for the Gateway and LLM Gateway.
- `services/iris-gateway/`: Rust conversation gateway. It owns conversations,
  SSE chat, origin policy, the read-only Engine tool catalogue, per-project HTTP
  tools, project knowledge and taxonomy, MCP servers with tool grants and
  approvals, chat rate limits, tool-call audit, signal submission, white-label
  branding (brand name, primary color, logo, custom CSS per project), scoped
  gateway grants for control-plane adapters, and the admin API used by the
  console.
- `services/iris-runtime/`: stateless Python turn runtime. It verifies a
  short-lived token, calls the LLM Gateway, and holds no provider or database
  credentials.
- `services/llm-gateway/`: OpenAI-compatible Rust LLM gateway with BYO keys,
  local providers, encrypted key storage, token metering, optional daily quotas,
  **managed LLM plans** (fair-use limits: daily/monthly tokens, request rate,
  max tokens per request, model allowlists, internal cost metering),
  operator-owned managed provider credentials, plan assignment per project.
- `apps/console/`: self-hosted console for projects, provider setup, snippets,
  custom tools, knowledge and taxonomy, MCP servers and approvals, signals,
  conversations, audit, and ranked decisions. It also serves the demo storefront
  at `/demo/`.
- `apps/mcp-demo/`: tiny Model Context Protocol server used by the demo stack
  to exercise MCP discovery, execution, and approvals.
- `static/`: readable widget and Iris mascot sources served by the Gateway and
  the Engine API.
- `packages/widget/`: universal browser loader and React/NPM package
  (`@iris-bot/widget`).
- `docker-compose.yml` and `docker/`: the complete standalone topology
  (Postgres, Engine, Gateway, Runtime, LLM Gateway, console, demo MCP server).

See [ARCHITECTURE.md](ARCHITECTURE.md) for the ownership boundary, Engine API
contract, and migration sequence.

## Engine migration status

The Rust crate contains deterministic enrichment from both Python stages,
including `IntelligentEnrichmentStage` v3.1, plus the Python-compatible hashed
embedding fallback. The Rust Engine worker now processes queued signals, groups
valid signals using the strongest member-signal similarity, Python-compatible
category/failure-mode/type/intent bonuses, and a project-scoped centroid
fallback. The online score now follows `semantic.related`'s deterministic
rules; the local SentenceTransformer model and Python's periodic adaptive
reclustering are still not ported, so full output parity is not claimed.
Case intelligence classifies cases by technical layer and identifies
cross-layer failures. It also emits deterministic temporal/co-occurrence/
operational correlation, semantic/category/intent/sentiment agreement, ranked
failure-mode hypotheses, and the 50 strongest pairwise signal relationships.
The summary reports how many pairs were evaluated, whether the set is complete,
and whether the returned relationship list was truncated. Existing cases only
gain relationships involving signals processed after this capability was
introduced. The admin refresh job rebuilds relationships from every pair for
cases with up to 128 signals; larger cases use up to 128 evenly spaced signals
to bound refresh work, so `relationships_complete` remains false for them. Case
aggregates still include every signal and existing case IDs are retained.
Calibrated predictions and narrative generation remain migration work. The
insight, recommendation, and decision read endpoints expose deterministic
projections of stored case summaries. Decisions use a stable case ID, rank by
the Python score/priority rules, and derive their version from the case signal
count. Recommendations include deterministic evidence and heuristic prediction
projections. Decisions apply the legacy category/intent rules for probable root
causes. They do not generate LLM narratives or model-calibrated scores. The internal worker bridge is transitional and still exposes Rust
signal processing to the private Python service when enabled.

The Engine API provisions an engine namespace using `POST /v1/projects` and an
admin token. It returns a public, write-only widget key and a private read key.
`POST /v1/signals` accepts the widget key and queues a PII-masked signal;
`GET /v1/signals` and `GET /v1/signals/{id}` require that project's read key.
Signal read responses include the assigned `cluster_id` when the worker has
processed the signal, so trusted consumers can resolve signal-to-case state.
The API owns its `engine_*` tables and applies the migrations in `migrations/`.
Projects require at least one allowed HTTP(S) origin. Browser signal requests
must match an allowed `Origin`; origin-less requests remain available for
trusted server integrations. Ingestion also has a per-project rate limit.
Signal-to-cluster associations and case summaries are
persisted by the worker. `GET /v1/clusters`, `/v1/cases`, `/v1/insights`, and
`/v1/recommendations` return project-scoped data in a `data` envelope to keys
with `intelligence:read`; `GET /v1/cases/{id}` reads one scoped case. Insights
and recommendations are deterministic summaries of case fields. Their
confidence and priority are proxies, the narrative is null, and recommendations
include rule-based evidence and prediction fields.
`GET /v1/decisions` returns ranked decision projections derived from those same
cases; its decision ID is the stable case ID and `version` tracks the case's
signal count.

Provision a project from a trusted server:

```sh
curl -X POST http://localhost:8081/v1/projects \
  -H 'x-engine-admin-token: YOUR_ENGINE_ADMIN_TOKEN' \
  -H 'content-type: application/json' \
  -d '{"name":"My app","allowed_origins":["https://app.example.com"]}'
```

The response contains `engine_project_id`, `widget_key`, and `service_key`.
Trusted control planes that only need browser ingestion may send
`"create_service_key":false`; the Engine then creates no unused read key and
returns `service_key:null`. The field defaults to `true` for existing
integrations.
Trusted control planes may include an `external_reference` when provisioning a
namespace. Repeating a request with the same reference returns the existing
`engine_project_id` without rotating or returning its keys.
Trusted control planes can update project name/origins with
`PATCH /v1/projects/{engine_project_id}`, replace a lost/unissued widget key
idempotently with `POST /v1/projects/{engine_project_id}/widget-key` (body:
`{"widget_key":"qbe_live_<32hex>_<32hex>"}`), and delete a project with
`DELETE /v1/projects/{engine_project_id}`. A trusted control plane can atomically
delete up to 1000 projects with `POST /v1/projects/batch` and body
`{"engine_project_ids":["..."]}`. These lifecycle routes require the admin
token. To restore a lost service key, an admin can call
`POST /v1/projects/{engine_project_id}/service-key` with
`{"service_key":"qbe_live_<32hex>_<32hex>"}`. The control plane generates
and retains that candidate key, then submits it over the authenticated server
connection. Replacement is transactional and idempotent: it revokes prior
service keys, restores only `signals:read` and `intelligence:read`, leaves
widget keys untouched, and never returns the service key. Widget-key
replacement similarly revokes previous widget-write keys.
The admin-only `POST /v1/projects/{engine_project_id}/intelligence/refresh`
queues a deterministic rebuild of that project's case aggregates from their
existing signal-to-cluster associations. It keeps cluster and case IDs stable,
so private outcome records remain linked. Active refresh requests are
coalesced per project; failed jobs can be retried by submitting the request
again. This operation does not re-cluster signals or generate LLM narratives.
Configure the widget with the public `widget_key`; keep `service_key` on a
trusted server. Submit a signal with `x-engine-key: YOUR_WIDGET_KEY` and JSON
fields `content`, `source`, and optional `metadata` to `/v1/signals`.

To use the standalone widget, initialize its public package with
`apiMode: "engine"`, `apiUrl: "https://your-engine-host"`, and the project's
`widget_key`. The widget submits browser events and feedback as signals. This
mode does not require an account, workspace, or private control-plane token.

`POST /internal/engine/process` remains a transitional bridge for the private
Python worker. It requires `x-engine-token` configured by
`ENGINE_INTERNAL_TOKEN`. The worker-side adapter is still local to the private
repository and is opt-in; it does not define the final public integration.

## Build the Rust API

Requires Rust 1.80 or later and PostgreSQL. The Engine API uses its own database
and applies its schema migrations at startup.

```sh
cargo build --locked --release
```

Configure `ENGINE_DATABASE_URL`, `ENGINE_ADMIN_TOKEN`, `CORS_ORIGINS`,
`IRIS_BOT_HOST`, `IRIS_BOT_PORT`, and optionally
`ENGINE_WORKER_CONCURRENCY` and `ENGINE_CLUSTER_SIMILARITY_THRESHOLD` (default
`0.72`, inclusive range `0` to `1`). `ENGINE_INTERNAL_TOKEN` is only needed for
the transitional private worker bridge. Keep real credentials out of source
control.

For Rust LLM enrichment, set `IRIS_CHAT_MODEL`, `LLM_PRIMARY_PROVIDER`,
`LLM_FALLBACK_PROVIDER`, and the provider key (`OPENROUTER_API_KEY`,
`GROQ_API_KEY`, or `OPENAI_API_KEY`). The Rust stage also reads
`IRIS_BOT_ENRICH_LLM` (`auto`, `off`, or `always`), `OPENAI_BASE_URL`,
`LLM_TIMEOUT_SECONDS`, `APP_URL`, and `APP_NAME`.

To temporarily use the private Python SentenceTransformer service, configure
`EMBEDDING_SERVICE_URL` and `ENGINE_EMBEDDING_TOKEN` together. The URL must be
reachable from the Engine and end in `/v1/embeddings`; the token must match the
isolated Python service. Rust validates the returned 384-dimensional finite
vector and falls back to its deterministic hash embedding if the service is
unavailable or returns invalid data. Keep this bridge on a trusted network and
remove it when the embedding implementation moves to Rust.

## Use the Rust engine crate

```toml
[dependencies]
iris-bot-engine = { git = "https://github.com/NobugLabs-APIs/iris-bot" }
```

```rust
use iris_bot_engine::{process, Signal};

let result = process(Signal::new("  The page freezes!!!  "));
assert_eq!(result.content, "the page freezes");
```

To include the conditional LLM interpretation asynchronously, create one
client at application startup and reuse it:

```rust
use iris_bot_engine::{process_with_llm, LlmClient, Signal};

let client = LlmClient::from_env()?;
let result = process_with_llm(Signal::new("Checkout is confusing"), "auto", &client).await;
```

Build it independently with:

```sh
cargo build --locked --manifest-path crates/iris-bot-engine/Cargo.toml --release
```

## Build the widget package

```sh
cd packages/widget
npm ci
npm run build
```

See [the widget guide](packages/widget/README.md) for script-tag,
JavaScript, and React integrations.

## Extend the assistant with project tools

Any host can add HTTP tools to a project without forking the core. Open the
console's **Tools** tab (or use the admin API) to register a tool with a name,
description, JSON Schema, method (`GET` or `POST`), URL, and optional headers.

- `GET` arguments become query parameters; `POST` arguments become the JSON body.
- Header values are encrypted with `GATEWAY_ENCRYPTION_KEY` and never returned by
  the API.
- The Gateway blocks loopback, private, and link-local destinations unless
  `GATEWAY_ALLOW_PRIVATE_TOOL_URLS=true`, does not follow redirects, and caps
  execution time and response size.
- Every tool call and manual test is recorded in the project audit trail
  (`GET /v1/admin/projects/{id}/audit`).

```sh
curl -X POST http://localhost:8088/v1/admin/projects/$PROJECT_ID/tools \
  -H "x-gateway-admin-token: $GATEWAY_ADMIN_TOKEN" \
  -H 'content-type: application/json' \
  -d '{"name":"lookup_order","description":"Look up an order.","method":"GET","url":"https://api.example.com/orders","parameters":{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}}'
```

The assistant sees enabled tools next to the built-in Engine tools. Built-in
names are reserved.

## Add project knowledge and taxonomy

Hosts also own the vocabulary and the facts of their product. The console's
**Knowledge** tab stores documents per project; the Gateway matches them
against the visitor message and injects the matching ones into the system
prompt as trusted reference material, bounded by a prompt budget. The same tab
holds the project taxonomy: the categories the assistant uses when classifying
issues.

```sh
curl -X POST http://localhost:8088/v1/admin/projects/$PROJECT_ID/knowledge \
  -H "x-gateway-admin-token: $GATEWAY_ADMIN_TOKEN" \
  -H 'content-type: application/json' \
  -d '{"title":"Shipping policy","content":"Orders ship in two business days."}'

curl -X PATCH http://localhost:8088/v1/admin/projects/$PROJECT_ID \
  -H "x-gateway-admin-token: $GATEWAY_ADMIN_TOKEN" \
  -H 'content-type: application/json' \
  -d '{"taxonomy":[{"name":"checkout","description":"Cart and payment.","keywords":["cart"]}]}'
```

## Connect an MCP server

The console's **MCP** tab registers Model Context Protocol servers over
Streamable HTTP. The Gateway initializes the session, discovers the tools, and
exposes them under a namespaced identifier (`mcp__<server>__<tool>`).

- Headers are encrypted with `GATEWAY_ENCRYPTION_KEY` and never returned.
- Each discovered tool can be disabled or marked as **requires approval**.
- A tool that requires approval is parked in the approval queue; an operator
  approves or denies it in the console. An approved call runs once and is then
  consumed.
- The demo stack ships a small MCP server at `http://mcp-demo:8091/mcp`.

## Limit chat traffic

Each project has a chat rate limit and a per-visitor rate limit, both enforced
by the Gateway with shared PostgreSQL counters. Exceeding a limit returns
`429` with a `Retry-After` header.

```sh
curl -X PATCH http://localhost:8088/v1/admin/projects/$PROJECT_ID \
  -H "x-gateway-admin-token: $GATEWAY_ADMIN_TOKEN" \
  -H 'content-type: application/json' \
  -d '{"chat_rate_limit_per_minute":60,"visitor_rate_limit_per_minute":20}'
```

## Compatibility during the Iris-Bot rename

The code and packages are now Iris-Bot, but existing integrations keep working
for one compatibility window:

- `QUICKBITLIVE_HOST`, `QUICKBITLIVE_PORT`, and `QUICKBIT_ENRICH_LLM` are
  accepted when the `IRIS_BOT_*` name is absent. New deployments should use the
  `IRIS_BOT_*` names only.
- The browser global is `window.IrisBot`; `window.QuickBit` and `window.QBWidget`
  remain aliases.
- `apiMode: 'hosted'` is the current name; `apiMode: 'quickbit'` is treated as a
  legacy alias.
- The npm package is `@iris-bot/widget`. The old `quickbit-widget` package name
  may be published as a deprecated compatibility package that re-exports the
  Iris-Bot widget.
- Engine project keys keep the `qbe_live_...` wire format so existing projects
  and widget snippets continue to work.

## Compatibility and security

The Engine API uses engine-scoped credentials and an independent PostgreSQL
schema. It does not require QuickBit Cloud user, organization, or workspace
tables. Do not put production keys, database dumps, customer data, or local
`.env` files in this repository.

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) and
[SECURITY.md](SECURITY.md).
