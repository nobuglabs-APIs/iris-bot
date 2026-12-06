# QuickBit Live Engine

Open-source QuickBit Live Engine: a standalone Rust signal-processing crate,
the Engine API, and the Iris/QuickBit website widget. QuickBit Live's user,
organization, workspace, and product authentication APIs remain in the private
`quickbitlive-api` repository.

The repository is licensed under MIT. The widget package is published as
`quickbit-widget` on npm.

## Repository contents

- `src/`: standalone Rust Engine API: engine-project provisioning, signal
  ingestion/read endpoints, a persistent processing queue, and health routes.
- `crates/quickbit-engine/`: standalone Rust engine crate. It ports signal
  normalization, validation, the legacy rule enrichment, and the deterministic
  half of the active Brain stage: category, intent, technical failure detection,
  severity, quality, confidence, keywords, entities, and impact estimates.
- `static/`: readable widget and Iris mascot sources served by the Rust API.
- `packages/quickbit-widget/`: universal browser loader and React/NPM package.

See [ARCHITECTURE.md](ARCHITECTURE.md) for the ownership boundary, Engine API
contract, and migration sequence.

## Engine migration status

The Rust crate now contains deterministic enrichment from both Python stages,
including `IntelligentEnrichmentStage` v3.1, plus the Python-compatible hashed
embedding fallback. The production ingestion route still queues signals to the
Python worker. When the optional bridge is enabled, Rust handles Brain
classification and conditional Brain LLM enrichment. The worker retains Python's
legacy enrichment, language detection, and SentenceTransformer embeddings; it
rebuilds the semantic embedding from Rust's Brain fields so existing clustering
continues to use the production model. Clustering, case intelligence, evidence,
root cause analysis, predictions, recommendations, and narrative generation
remain in Python. The Rust language fallback is intentionally lightweight;
Python's `langdetect` remains authoritative until parity is reviewed.

The Rust crate establishes an independently consumable domain boundary. The
migration proceeds stage by stage while preserving the existing signal
contract; the Python worker remains authoritative until each Rust stage is
integrated and ready to replace it.

The Engine API provisions an engine namespace using `POST /v1/projects` and an
admin token. It returns a public, write-only widget key and a private read key.
`POST /v1/signals` accepts the widget key and queues a PII-masked signal;
`GET /v1/signals` and `GET /v1/signals/{id}` require that project's read key.
The API owns its `engine_*` tables and applies the migrations in `migrations/`.
Browser signal requests require an allowed `Origin`; ingestion also has a
per-project rate limit. Case and insight read endpoints are the next API slice.

Provision a project from a trusted server:

```sh
curl -X POST http://localhost:8081/v1/projects \
  -H 'x-engine-admin-token: YOUR_ENGINE_ADMIN_TOKEN' \
  -H 'content-type: application/json' \
  -d '{"name":"My app","allowed_origins":["https://app.example.com"]}'
```

The response contains `engine_project_id`, `widget_key`, and `service_key`.
Trusted control planes may include an `external_reference` when provisioning a
namespace. Repeating a request with the same reference returns the existing
`engine_project_id` without rotating or returning its keys.
Configure the widget with the public `widget_key`; keep `service_key` on a
trusted server. Submit a signal with `x-engine-key: YOUR_WIDGET_KEY` and JSON
fields `content`, `source`, and optional `metadata` to `/v1/signals`.

To use the standalone widget, initialize its public package with
`apiMode: "engine"`, `apiUrl: "https://your-engine-host"`, and the project's
`widget_key`. The widget submits browser events and feedback as signals. This
mode does not require a QuickBit account, workspace, or private API token.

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
`QUICKBITLIVE_HOST`, `QUICKBITLIVE_PORT`, and optionally
`ENGINE_WORKER_CONCURRENCY`. `ENGINE_INTERNAL_TOKEN` is only needed for the
transitional private worker bridge. Keep real credentials out of source control.

For Rust LLM enrichment, set `IRIS_CHAT_MODEL`, `LLM_PRIMARY_PROVIDER`,
`LLM_FALLBACK_PROVIDER`, and the provider key (`OPENROUTER_API_KEY`,
`GROQ_API_KEY`, or `OPENAI_API_KEY`). The Rust stage also reads
`QUICKBIT_ENRICH_LLM` (`auto`, `off`, or `always`), `OPENAI_BASE_URL`,
`LLM_TIMEOUT_SECONDS`, `APP_URL`, and `APP_NAME`.

## Use the Rust engine crate

```toml
[dependencies]
quickbit-engine = { git = "https://github.com/NobugLabs-APIs/quickbitlive-engine" }
```

```rust
use quickbit_engine::{process, Signal};

let result = process(Signal::new("  The page freezes!!!  "));
assert_eq!(result.content, "the page freezes");
```

To include the conditional LLM interpretation asynchronously, create one
client at application startup and reuse it:

```rust
use quickbit_engine::{process_with_llm, LlmClient, Signal};

let client = LlmClient::from_env()?;
let result = process_with_llm(Signal::new("Checkout is confusing"), "auto", &client).await;
```

Build it independently with:

```sh
cargo build --locked --manifest-path crates/quickbit-engine/Cargo.toml --release
```

## Build the widget package

```sh
cd packages/quickbit-widget
npm ci
npm run build
```

See [the widget guide](packages/quickbit-widget/README.md) for script-tag,
JavaScript, and React integrations.

## Compatibility and security

The Engine API uses engine-scoped credentials and an independent PostgreSQL
schema. It does not require QuickBit Live user, organization, or workspace
tables. Do not put production keys, database dumps, customer data, or local
`.env` files in this repository.

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) and
[SECURITY.md](SECURITY.md).
