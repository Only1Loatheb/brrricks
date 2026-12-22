# WASM HTTP Example (`!Send` + WASI 0.2)

End-to-end example proving `type_process_builder` with `default-features = false` (no `send` feature) can handle incoming HTTP requests and make outgoing HTTP calls inside a WebAssembly component (`wasm32-wasip2`) running in Wasmtime.

## What it exercises
- **Guest** (`guest/`): compiled to `wasm32-wasip2` using `wstd` (`#[wstd::http_server]` + `wstd::http::Client`) and `type_process_builder` with `default-features = false`.
  - `!Send` / `!Sync` `Operation` holding `Rc<RefCell<u32>>` and awaiting `!Send` outgoing WASI HTTP calls.
  - `!Send` / `!Sync` `StepError` (`HttpCallError(Rc<str>)`) exhaustively handled via `match_error!`.
- **Host** (`host/`): embeds `wasmtime` + `wasmtime-wasi` + `wasmtime-wasi-http`, starts a local mock upstream HTTP server, invokes the guest's `wasi:http/incoming-handler`, and asserts both the `200 OK` happy path and the `502 Bad Gateway` `!Send` error propagation path.

## Run
```bash
rustup target add wasm32-wasip2
cargo build --manifest-path examples/wasm_http_example/guest/Cargo.toml --target wasm32-wasip2
cargo test --manifest-path examples/wasm_http_example/host/Cargo.toml -- --nocapture
```
