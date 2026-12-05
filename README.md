# QuickBit Live Engine

Open source components of QuickBit Live: the Rust API migration, a standalone
Rust signal-processing crate, and the Iris/QuickBit website widget.

The repository is licensed under MIT. The widget package is published as
`quickbit-widget` on npm.

## Repository contents

- `src/`: Rust API service, including health, utility, and project routes.
- `crates/quickbit-engine/`: standalone Rust engine crate. It ports signal
  normalization, validation, and deterministic enrichment (language, sentiment,
  category, intent, and summary) with a merge boundary for future LLM providers.
- `static/`: readable widget and Iris mascot sources served by the Rust API.
- `packages/quickbit-widget/`: universal browser loader and React/NPM package.

## Engine migration status

The Rust crate now contains the deterministic fallback half of enrichment. The
production ingestion route still queues signals to the Python worker. Provider
calls, embeddings, clustering, case intelligence, evidence, root cause
analysis, predictions, recommendations, and narrative generation remain in the
Python service and have not been cut over.

The Rust crate establishes an independently consumable domain boundary. The
migration proceeds stage by stage while preserving the existing signal
contract; the Python worker remains authoritative until each Rust stage is
integrated and ready to replace it.

## Build the Rust API

Requires Rust 1.80 or later and PostgreSQL. The API uses the existing QuickBit
Live schema and does not run migrations itself.

```sh
cargo build --locked --release
```

Configure `DATABASE_URL`, `JWT_SECRET`, and optionally `JWT_ALGORITHM`,
`EMAIL_VERIFY_REQUIRED`, `CORS_ORIGINS`, `QUICKBITLIVE_HOST`, and
`QUICKBITLIVE_PORT`. Keep real credentials out of source control.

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
