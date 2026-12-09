# Iris-Bot architecture boundary

This repository is the open-source **Iris-Bot core**: signal processing,
case/insight intelligence, the Engine HTTP API, the embeddable widget, and the
home of the Iris assistant gateway/runtime and self-hosted console. It must be
usable by any website without a QuickBit account or the private QuickBit Cloud
API.

The private `quickbitlive-api` repository is the optional **QuickBit Cloud
control plane**. It owns users, sessions, organizations, workspaces,
memberships, billing, product permissions, and provisioning. It consumes the
OSS contracts; the OSS core never depends on QuickBit-specific identity or
billing.

## Ownership

| Concern | Owner |
| --- | --- |
| Users, login, OAuth, organizations, workspaces, membership and billing | Private QuickBit Cloud API |
| Product permissions and customer project settings | Private QuickBit Cloud API |
| Signal ingestion contract and processing lifecycle | Iris-Bot Engine |
| Normalized signals, clusters, cases, insights and recommendations | Iris-Bot Engine |
| Engine project namespace and engine-scoped credentials | Iris-Bot Engine |
| Browser feedback collection and Iris UI transport | Iris-Bot widget |
| Conversations, turns, tool policy, MCP execution, approvals and audit | Iris-Bot Gateway (OSS) |
| LLM provider routing, credentials and usage metering | Iris-Bot LLM Gateway (OSS; managed by QuickBit Cloud in hosted mode) |

The engine may receive an opaque engine project ID and signal context. It must
not query or own QuickBit `users`, `organizations`, `workspaces`, sessions, or
product permissions. Engine project IDs are not user or workspace IDs.

## Iris and MCP boundary

The public browser widget owns the conversation UI, tool status events,
confirmation UI, and visual renderers. The browser displays the result of a
tool call; it never connects to platform MCP servers or receives their
credentials.

The **Iris-Bot Gateway** is the OSS tool host: it owns conversation state,
project tool policy, HTTP tool execution, MCP server registration, tool grants
and approvals, project knowledge and taxonomy, chat rate limits, credentials for
those tools, and audit. In
QuickBit Cloud, the private API authenticates users, resolves
workspace/plan entitlements, and proxies to the same gateway with a scoped
grant; it does not reimplement tool execution or conversation storage. The
Engine may expose an MCP server for capabilities over Engine-owned signals or
intelligence if that domain needs tools. Such a server uses only Engine project
IDs and Engine-scoped credentials; it must not accept private API JWTs or
workspace identity. Other platform integrations stay behind their own MCP
servers or trusted connectors.

See [docs/PLATFORM_ARCHITECTURE.md](docs/PLATFORM_ARCHITECTURE.md) and the
private API's [MCP architecture](../quickbitlive-api/docs/MCP_ARCHITECTURE.md).

## Connection and credentials

The private API provisions an engine project using a server-only engine
credential and stores the returned `engine_project_id` against its own project
record. It calls the engine with a server credential when reading protected
engine results. Customer JWTs and QuickBit Cloud API keys are never forwarded
as engine credentials.

Admin-only lifecycle operations update a project's name/origin allowlist,
replace a widget-write key supplied by the private control plane (so a lost
provisioning response can be recovered without returning a service key), and
delete one or a batch of projects with cascading engine-data cleanup. Replacing
a widget key revokes the previous write key atomically.

The widget sends feedback directly to the configured Engine API using a
project-scoped ingestion key. That key is public by design and can only submit
signals for its engine project; it cannot read cases or administer the engine.
Self-hosters can provision engine projects with their own server-side admin
credential. The engine has no user-registration or workspace-management API.

The widget's Engine API base URL and project key are explicit configuration.
The widget package remains independently distributable through npm/CDN and is
also kept in this repository alongside the Rust engine.

## Initial Engine API contract

All public endpoints are versioned beneath `/v1`. The first usable contract
should provide:

- `POST /v1/projects`: server-credential provisioning of an engine namespace;
- admin-only `POST /v1/projects/{id}/intelligence/refresh`: durable deterministic case-aggregate rebuild, retaining existing signal assignments and IDs;
- `POST /v1/signals`: project-key ingestion, returning `202` and an engine
  signal ID/status;
- `GET /v1/signals` and `GET /v1/signals/{id}`: server-credential reads,
  including the assigned `cluster_id` after processing;
- `GET /v1/cases` and `GET /v1/cases/{id}`: project-scoped intelligence reads;
- `GET /v1/decisions`: ranked decision projections over project-scoped cases;
- health/readiness endpoints that do not expose customer data.

Signal ingestion remains asynchronous. A signal keeps stable identifiers,
content, source, metadata, and timestamps; the Engine API owns its processing
status and enrichment fields. Cases, clusters, insights, and recommendations
are produced and persisted by the engine. Exact JSON schemas are versioned
separately before clients depend on them.

Every engine record is scoped by `engine_project_id`. The engine owns its
storage schema and migrations; it does not depend on the private API's product
tables. The private API stores only the mapping and credentials needed to call
the engine, not a second copy of engine intelligence.

## Migration sequence

1. Keep `crates/iris-bot-engine` and `packages/widget` (`@iris-bot/widget`) as
   the public domain and client packages. Document the signal contract and
   project-key behavior.
2. Replace the current Rust API migration scaffolding for customer auth and
   product project CRUD with the Engine API, engine-owned project namespace,
   and engine storage. Do not copy users, organizations, or workspaces here.
3. Move signal ingestion and processing behind the Engine API while preserving
   the existing signal fields and asynchronous behavior.
4. Add a private API adapter that provisions/addresses engine projects and
   translates existing product authorization into engine-scoped requests.
5. Point the widget at the Engine API with its project-scoped write key; retain
   its standalone npm/CDN distribution.
6. Move Python processing stages to Rust in contract-preserving slices. Keep
   the Python path available until output parity and persisted data are
   verified for each slice.

## Current repository state

The Rust service provisions engine-project namespaces, issues separate
write/read keys, enforces project origins and an ingestion rate limit, and
accepts queued, PII-masked signals. Its worker can request SentenceTransformer
vectors from the optional token-authenticated Python embedding service; when
unconfigured or unavailable, it uses the deterministic Rust hash fallback.
This temporary bridge is private-network only and must be removed when a Rust
embedding model replaces it. The worker serializes cluster assignment
per project, updates embedding centroids and persists deterministic case
summaries. `GET /v1/clusters`, `GET /v1/cases`, and `GET /v1/cases/{id}` require
a project key with `intelligence:read` and scope every query to that key's
project. Clustering compares a new signal with the associated project members
using the legacy category/failure-mode/type/intent score and configured cosine
threshold (`ENGINE_CLUSTER_SIMILARITY_THRESHOLD`, default `0.72`, valid range
`0` to `1`); it falls back to centroids when member data is absent. The local
SentenceTransformer model and periodic adaptive reclustering remain unported.
`GET /v1/insights` and `GET /v1/recommendations` provide
project-scoped deterministic projections of stored case summaries using the
legacy response field names. They provide rule-based evidence and prediction
projections, not LLM narratives or calibrated confidence. `GET /v1/decisions` applies the legacy
deterministic score and priority rules, ranks within the project, and uses the
case ID as the stable decision ID. It applies legacy rule-based root-cause
inference for login/export bugs and general bug/performance cases. LLM narrative
is not generated. Layer classification, temporal/operational correlation,
category/intent/sentiment agreement, and failure-mode hypotheses are
deterministic. The worker also calculates pairwise signal relationships and
keeps the strongest 50 examples per case. Refresh rebuilds all pairs for cases
with up to 128 signals and uses an evenly spaced sample of at most 128 signals
for larger cases; aggregate scores still include every signal, while
`relationships_complete` remains false for sampled cases.
Calibrated prediction, the full private product API adapter, and broader
Python pipeline replacement remain migration work. The internal worker bridge
is temporary migration plumbing; it is not the final Engine API contract.
