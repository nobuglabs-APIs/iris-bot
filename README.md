# QuickBit Live Engine

Open-source QuickBit Live Engine: a standalone Rust signal-processing crate,
the Engine API, and the Iris/QuickBit website widget. QuickBit Live's user,
organization, workspace, and product authentication APIs remain in the private
`quickbitlive-api` repository.

The repository is licensed under MIT. The widget package is published as
`quickbit-widget` on npm.

## Repository contents

- `src/`: Rust API service, including health, utility, and project routes.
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

The Rust API also exposes `POST /internal/engine/process` for the private
Python worker. It requires the `x-engine-token` header, configured by
`ENGINE_INTERNAL_TOKEN`, and returns the enriched signal fields while leaving
ingestion IDs and project metadata to the caller. The Python worker delegates
to it only when `QUICKBIT_RUST_ENGINE_URL` and `QUICKBIT_RUST_ENGINE_TOKEN`
are configured; otherwise it follows the existing Python path. If the Rust
service is unreachable or returns an invalid response, the worker falls back
to the existing Python Brain enrichment. The existing Python pipeline and
semantic embedding provider still run in either mode during this migration
phase.

## Build the Rust API

Requires Rust 1.80 or later and PostgreSQL. The API uses the existing QuickBit
Live schema and does not run migrations itself.

```sh
cargo build --locked --release
```

Configure `DATABASE_URL`, `JWT_SECRET`, and optionally `JWT_ALGORITHM`,
`EMAIL_VERIFY_REQUIRED`, `CORS_ORIGINS`, `QUICKBITLIVE_HOST`, and
`QUICKBITLIVE_PORT`. Keep real credentials out of source control.
For the optional ingestion bridge, configure the same secret as
`ENGINE_INTERNAL_TOKEN` in Rust and `QUICKBIT_RUST_ENGINE_TOKEN` in the Python
worker, and set `QUICKBIT_RUST_ENGINE_URL` to the Rust API base URL.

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

The Rust API currently shares authentication tokens and the PostgreSQL schema
with the existing QuickBit Live service. It is designed to run alongside that
service during migration. Do not put production keys, database dumps, customer
data, or local `.env` files in this repository.

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) and
[SECURITY.md](SECURITY.md).
