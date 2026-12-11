# Iris-Bot platform architecture

Status: architecture with an implemented standalone vertical slice and managed
parity. The Engine plane and the assistant plane (Gateway, Runtime, LLM Gateway,
console) run together via `docker compose up`. The extensibility layer is
implemented in the OSS core: per-project HTTP tools, project knowledge and
taxonomy, MCP servers with tool grants and approvals, chat rate limits, and a
durable audit trail. Managed parity (control-plane adapter, managed LLM plans
with fair use and metering, white-label console, migration tooling) is
implemented. The shared product taxonomy template library remains a roadmap item.
This document is the source of truth for ownership and boundaries.

## What Iris-Bot is

Iris-Bot is an open-source platform that any website can install to:

1. **Understand friction** — collect signals from the page, the user journey,
   and conversations; turn them into clusters, cases, insights,
   recommendations, and ranked decisions about what to build or fix next.
2. **Help visitors now** — run a configurable assistant that answers questions,
   uses the host's knowledge and tools, and performs approved actions.

The core is host-neutral. It does not know what an ecommerce store, a SaaS
product, or a support portal is. The host supplies:

- project configuration and allowed origins;
- assistant persona, knowledge, and tool catalog;
- a signal taxonomy and recommendation templates suited to its domain;
- optionally, its own MCP servers or connectors for actions and context.

QuickBit Cloud is the first managed deployment and the private control plane
for identity, organizations, workspaces, billing, provisioning, and support. It
is a consumer of the OSS contracts, never a dependency of the OSS core.

## The two loops

Iris-Bot has two distinct loops that share infrastructure but not ownership.

```text
Intelligence loop

  browser / host app / conversation
        │  signal (single write path)
        ▼
  Iris-Bot Engine ──► clusters ──► cases ──► insights
        │                                      │
        └────────► recommendations ◄───────────┘
                        │
                        ▼
                ranked decisions ──► console / assistant tool

Assistant loop

  visitor
    │  chat
    ▼
  widget ──► Iris-Bot Gateway (Rust)
                │  conversation, prompt, read-only tools, SSE
                ▼
          Iris Runtime (Python, stateless, no credentials)
                │  OpenAI-compatible turn request
                ▼
          LLM Gateway ──► provider (BYO, local, or managed)
                │
                └──► tool proposal ──► Gateway executes ──► result
```

The loops meet in exactly two places:

- the assistant can **read decisions/cases** through an Engine-owned tool;
- the assistant can **submit a signal** through the Engine ingestion contract,
  using a scoped grant, when a conversation reveals friction.

They do not share tables, and neither loop reimplements the other's logic.

## Principles

1. **Signals are the only write path into intelligence.** Page events,
   feedback, and conversation-derived friction all become signals. Cases,
   clusters, insights, and recommendations are derived, never hand-edited.
2. **One owner per decision.** The Engine owns scoring and ranking of
   decisions. The gateway and control plane may filter or entitle results; they
   must not recompute the ranking.
3. **The OSS distribution is the complete product.** Engine, gateway, runtime,
   widget, console, and LLM gateway work together with `docker compose up`.
   QuickBit Cloud adds convenience, identity, billing, and managed LLMs.
4. **Hosts extend through contracts, not forks.** Persona, knowledge, tools,
   MCP servers, taxonomy, and recommendation templates are configuration and
   plugins. The core stays generic.
5. **Credentials never cross a boundary that does not need them.** The browser
   gets a public write key. The runtime gets short-lived turn tokens. Provider
   API keys live only in the LLM gateway. Control-plane JWTs never reach Engine
   or runtime.
6. **Server-authoritative conversations.** Conversation history and turn
   ordering live in the gateway. The browser is a renderer, not the source of
   truth.
7. **Deterministic first, LLM when it adds value.** Clustering, scoring, and
   ranking are deterministic and testable. LLMs interpret, narrate, and decide
   among tools; they do not become the only path to a result.

## Components

### Iris-Bot Engine (Rust, implemented)

Owns the intelligence plane:

- engine projects, origins, and engine-scoped credentials;
- signal validation, normalization, enrichment, and queue processing;
- clusters, case aggregates, insights, recommendations, and ranked decisions;
- project-scoped read APIs and deterministic refresh jobs.

Public contracts:

- `POST /v1/projects` — server-credential provisioning;
- `POST /v1/signals` — public widget key ingestion;
- `GET /v1/signals`, `/v1/clusters`, `/v1/cases`, `/v1/insights`,
  `/v1/recommendations`, `/v1/decisions` — service-key reads;
- health and readiness endpoints.

The Engine does not know users, workspaces, billing, or assistant
conversations. LLM narrative generation may be added as an Engine capability,
but ranking and storage stay deterministic.

### Iris-Bot Gateway (Rust, implemented)

Owns the assistant plane:

- conversation and turn lifecycle, persisted server-side;
- assistant/bot configuration resolution for a project;
- system prompt assembly and supplied context;
- a read-only Engine tool catalog plus per-project HTTP tools declared with a
  JSON schema;
- per-project knowledge documents and taxonomy injected into the prompt;
- MCP servers registered per project, with tool grants and operator approvals;
- SSE streaming to the widget;
- per-turn token usage and latency records;
- a durable tool-call audit trail;
- chat rate limits per project and per visitor;
- token issuance for runtime turns and Engine tool calls.

Extensibility gaps that remain: a shared, cross-host product taxonomy
template library, MCP transports other than Streamable HTTP (stdio and SSE
legacy), and multi-tenant approval delegation. Engine signal ingestion keeps
its own per-project rate limit.

The gateway is the only component that talks to both the runtime and the
Engine on behalf of a conversation. It never stores LLM provider keys; those
belong to the LLM gateway.

### Iris Runtime (Python, implemented)

Owns turn execution only:

- receives a turn envelope (conversation window, persona, selected context,
  tool catalog, short-lived token);
- builds provider-neutral prompts and calls the LLM gateway using an
  OpenAI-compatible API;
- returns tokens, tool proposals, and finish reasons;
- is stateless, horizontally scalable, and holds no database credentials, no
  provider keys, and no Engine keys.

The runtime does not call the Engine directly. If the model proposes an Engine
tool, the gateway executes it and appends the result to the conversation.

### LLM Gateway (Rust service, implemented)

One OpenAI-compatible endpoint in front of any provider:

- provider registry: OpenAI, OpenRouter, Groq, Ollama, and any
  OpenAI-compatible base URL (vLLM, LM Studio, custom gateways); the initial
  registry is deliberately small and extensible;
- encrypted BYO credentials per project, with write-only handling in the
  console;
- one configured provider and model per project, request timeouts, token and
  latency metering, and an optional global daily token ceiling.

Provider fallback, per-project quotas, cost metering, retention controls, and
managed QuickBit routing are not implemented in this standalone service yet.

Local models are first-class: a user can point the gateway at Ollama or vLLM
and never send data to a third party.

### Widget (`@iris-bot/widget`, implemented)

Owns the browser surface:

- signal collection and delivery with the public project key;
- chat UI and streaming response rendering;
- visual identity hooks (theme, mascot, texts) supplied by configuration.

The widget never receives service keys, provider keys, MCP credentials, or
control-plane JWTs. It renders tool outcomes; it does not execute them.

### Iris-Bot Console (implemented)

The self-hosted operator experience:

- first-run setup: create project, set origins, copy the widget snippet;
- assistant configuration: persona, welcome flow, knowledge sources, model;
- tools and MCP: register servers, inspect capabilities, grant/deny actions;
- intelligence: signals, clusters, cases, recommendations, decisions, and
  outcomes;
- LLM providers: BYO key, local endpoint, or managed plan;
- audit and usage.

The console is brand-neutral and white-labelable. QuickBit Cloud can embed or
reskin it, but the OSS console must stand alone.

## Ownership matrix

| Concern | Owner |
| --- | --- |
| Users, login, OAuth, organizations, workspaces, billing | Control plane (private QuickBit Cloud API in hosted mode; optional in OSS) |
| Engine project namespace and engine credentials | Iris-Bot Engine |
| Signals, clusters, cases, insights, recommendations, decisions | Iris-Bot Engine |
| Conversation and turn state | Iris-Bot Gateway |
| Assistant policy, tool catalog, grants, approvals, MCP execution, audit | Iris-Bot Gateway |
| Turn generation and model prompting | Iris Runtime |
| Provider credentials, routing, quotas, cost metering | LLM Gateway |
| Browser UI and public ingestion | Iris-Bot widget |
| Operator UI | Iris-Bot Console |
| Entitlements and plan enforcement in hosted mode | Control plane, enforced through gateway grants |

The control plane must not persist a second copy of conversations, cases, or
rankings. It stores mappings (`project_id` ↔ `engine_project_id` ↔ gateway
tenant), entitlements, and billing state.

## Deployment modes

### 1. Standalone (implemented)

`docker compose up` starts Postgres, Engine, Gateway, Runtime, LLM Gateway, and
Console. A ten-minute flow takes a new user from zero to:

1. create a project and copy the snippet;
2. open a demo page with the widget;
3. chat with the assistant using a BYO key or a local model;
4. generate a signal from the conversation;
5. see a case and a recommendation in the console;
6. ask the assistant "what should I build next?" and get the ranked decision.

### 2. Self-hosted production

The same images with external Postgres, TLS, object storage for knowledge, and
the operator's own identity proxy if needed. No QuickBit services required.

### 3. QuickBit Cloud (managed)

QuickBit runs the same OSS components. The private control plane adds login,
organizations, billing, provisioning, managed LLM plans, and support. It
authenticates users and issues scoped gateway grants; from there, behavior is
identical to self-hosted.

## Extension contracts

Hosts adapt Iris-Bot without forking the core:

- **Persona and knowledge** — configuration plus per-project knowledge
  documents matched against the visitor message and injected into the prompt.
- **Tools** — declared JSON-schema tools, implemented by the host over HTTP or
  MCP; execution stays in the gateway. HTTP tools, MCP tools, their grants, and
  their audit trail are implemented.
- **MCP servers** — registered per project with encrypted credentials; each
  discovered tool can be disabled or marked as requiring operator approval.
  Approved calls run once and are then consumed.
- **Taxonomy** — per-project assistant categories (name, description,
  keywords) used to classify issues and keep the host's vocabulary; the
  deterministic Engine core keeps its own stable coarse categories. Shared
  taxonomy templates for verticals remain future work.
- **Outcomes** — hosts report whether a recommendation was adopted or a case
  was resolved. Outcomes are stored by the control plane or console and
  referenced by stable Engine case/recommendation IDs; they feed evaluation,
  not Engine ranking internals.

## Security boundaries

| Credential | Holder | Never |
| --- | --- | --- |
| Widget write key | Browser, project-scoped, origin-restricted | Read cases, administer project |
| Engine service key | Gateway/control plane server side | Browser, runtime |
| Gateway project token | Widget session, short-lived, conversation-scoped | Provider calls, Engine admin |
| Runtime turn token | Gateway → runtime, single turn | Persisted, reused across turns |
| Provider API key | LLM Gateway only, encrypted at rest | Browser, runtime, logs |
| Control-plane JWT | Control plane and its adapter | Engine, runtime, MCP servers |

Additional rules:

- validate `Origin` and rate-limit ingestion per project;
- conversations and tool calls are audited with project and conversation IDs;
- MCP writes require explicit grants and, where configured, human approval;
- PII masking applies before signals are persisted;
- logs never contain provider keys, full prompts by default, or customer data.

## Contracts to stabilize

Version every public contract under `/v1` and document schemas before clients
depend on them.

- **Ingestion**: signal envelope, project key, origin, idempotency.
- **Intelligence reads**: case, insight, recommendation, decision.
- **Assistant**: turn request/response, SSE event types, tool status,
  confirmation, error taxonomy.
- **Tool definition**: name, description, JSON schema, risk class, approval
  requirement, execution target.
- **MCP registration**: transport, auth reference, capability allowlist.
- **Control-plane adapter**: provision project, rotate keys, issue grants,
  report usage, map stable IDs.
- **Managed LLM plan**: plan catalog, project assignment, fair-use budgets,
  model allowlists, cost metering, managed provider resolution.
- **White-label branding**: project brand name, primary color, logo URL, custom
  CSS, widget snippet attributes.
- **Scoped gateway grant**: issue/verify HMAC-signed grant with project-scoped
  scopes and TTL.

## Roadmap

1. **Foundation (done)** — rename and package the OSS core; preserve the
   Engine contract; document this architecture.
2. **Assistant skeleton (done)** — Gateway with persisted conversations, SSE,
   runtime turn execution, LLM Gateway with BYO key, Ollama, encrypted keys,
   metering and quotas; read-only Engine tools; signal submission from chat.
3. **Console vertical (done)** — project setup, widget snippet, provider
   config, signals/cases/decisions/conversations, demo storefront, and the
   "what to build next" flow.
4. **Hardening and extensibility (done in the OSS core)** — general HTTP tool
   registry, durable tool-call audit events, per-project knowledge and taxonomy,
   MCP servers with tool grants and operator approvals, and Gateway chat rate
   limits per project and per visitor. Next: shared taxonomy template library,
   additional MCP transports, and approval delegation for managed hosts.
5. **Managed parity (done)** — QuickBit Cloud control-plane adapter (scoped
   gateway grants), managed LLM plans with fair-use limits (daily/monthly
   tokens, request rate, max tokens per request), model allowlists, internal
   cost metering (prompt/completion micros per 1k), operator-owned managed
   provider credentials, white-label console (brand name, primary color, logo,
   custom CSS per project), migration tooling (plan assignment, branding
   config). Remaining: shared taxonomy template library, additional MCP
   transports, approval delegation for managed hosts.

## Non-goals

- A universal chatbot that ignores host configuration.
- Storing QuickBit identity or billing data in the Engine.
- Reimplementing ranking or case logic in the gateway, console, or control
  plane.
- Sending provider credentials to the browser or runtime.
- Promising unlimited managed LLM usage; plans have fair-use limits, model
  tiers, and measured cost.
