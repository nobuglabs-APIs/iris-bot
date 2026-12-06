# QuickBit Live architecture boundary

This repository is the open-source **engine plane**: signal processing,
case/insight intelligence, the engine's small HTTP API, and the embeddable
widget. It must be usable without a QuickBit Live account or the private
QuickBit Live API.

The private `quickbitlive-api` repository is the **product control plane**. It
owns users, sessions, organizations, workspaces, memberships, billing,
product permissions, and the relationship between a customer's project and an
engine project. Those identities and authorization rules stay there.

## Ownership

| Concern | Owner |
| --- | --- |
| Users, login, OAuth, organizations, workspaces, membership and billing | Private QuickBit Live API |
| Product permissions and customer project settings | Private QuickBit Live API |
| Signal ingestion contract and processing lifecycle | QuickBit Live Engine |
| Normalized signals, clusters, cases, insights and recommendations | QuickBit Live Engine |
| Engine project namespace and engine-scoped credentials | QuickBit Live Engine |
| Browser feedback collection and transport | Public widget in this repository |

The engine may receive an opaque engine project ID and signal context. It must
not query or own QuickBit Live `users`, `organizations`, `workspaces`, sessions,
or product permissions. Engine project IDs are not user or workspace IDs.

## Connection and credentials

The private API provisions an engine project using a server-only engine
credential and stores the returned `engine_project_id` against its own project
record. It calls the engine with a server credential when reading protected
engine results. Customer JWTs and QuickBit Live API keys are never forwarded as
engine credentials.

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
- `POST /v1/signals`: project-key ingestion, returning `202` and an engine
  signal ID/status;
- `GET /v1/signals` and `GET /v1/signals/{id}`: server-credential reads;
- `GET /v1/cases` and `GET /v1/cases/{id}`: project-scoped intelligence reads;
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

1. Keep `crates/quickbit-engine` and `packages/quickbit-widget` as the public
   domain and client packages. Document the signal contract and project-key
   behavior.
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

The Rust service now provisions engine-project namespaces, issues separate
write/read keys, enforces project origins and an ingestion rate limit, and
accepts queued, PII-masked signals. Signal processing is backed by the
engine's own schema and workers. Case/insight read APIs, the independent widget
transport, and the private product API adapter are still in progress. The
internal worker bridge is temporary migration plumbing; it is not the final
Engine API contract.
