# Rod documentation and playground

The browser execution boundary is the standalone `crates/rodlang` library, not the native terminal CLI. The compatibility workflow checks and builds the actual library for wasm32-unknown-unknown. It deliberately does not hide compiler errors.

Generate the canonical function catalog:

```sh
cargo run --quiet --manifest-path crates/rodlang/Cargo.toml --example browser_catalog
```

The initial browser scope is pure RodLang parsing, diagnostics, evaluation and Rod JSON pipelines. Native terminal rendering, external commands, filesystem resources and subprocesses are outside the browser execution boundary. No public endpoint executes arbitrary user commands.
