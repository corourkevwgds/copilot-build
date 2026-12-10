# Technology Stack

**Analysis Date:** 2026-12-10

## Languages

**Primary:**
- Rust, edition 2024: the generated workspace manifest is `Cargo.toml`; the CLI composition root is `crates/codegen/xai-grok-pager-bin/src/main.rs`. The agent runtime lives in `crates/codegen/xai-grok-shell/`; shared support crates live under `crates/common/`.

**Secondary:**
- Protocol Buffers (proto3) define tool and callback RPCs in `crates/codegen/xai-grok-tools-api/proto/grok-tools.proto`.
- JavaScript handles npm installation and bootstrapping in `crates/codegen/xai-grok-pager/npm/grok/bin/`. Shell and PowerShell installers are in `crates/codegen/xai-grok-pager/scripts/`.
- Python is used for development helpers such as `crates/codegen/xai-grok-shell/tests/memory_integration/run_tests.py`, not for the CLI runtime.

## Runtime

**Environment:**
- Native terminal binary; Rust 1.94.0 is pinned in `rust-toolchain.toml`. The `xai-grok-pager-bin` package produces `xai-grok-pager`; official distribution calls it `grok` (`crates/codegen/xai-grok-pager-bin/Cargo.toml`, `README.md`).
- One CLI supports a full-screen TUI, a headless mode with plain or structured output, and an ACP stdio mode for editor clients (`crates/codegen/xai-grok-pager-bin/src/main.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/14-headless-mode.md`, `crates/codegen/xai-acp-lib/src/gateway.rs`).

**Package Manager:**
- Cargo from the pinned Rust toolchain; resolver 2, crates.io dependencies, workspace path dependencies, and a Git revision override for `async-openai` are declared in `Cargo.toml`. `Cargo.lock` records the resolved versions.
- npm is a binary-distribution wrapper, not the Rust build system. The wrapper requires Node.js 20+ and selects a platform binary via optional dependencies (`crates/codegen/xai-grok-pager/npm/grok/package.json`).

## Frameworks

**Core:**
- Tokio 1.52.3 runs async tasks and I/O; Clap 4.5.53 handles command-line parsing (`Cargo.lock`, `crates/codegen/xai-grok-pager-bin/Cargo.toml`, `crates/codegen/xai-grok-pager/Cargo.toml`).
- Ratatui 0.29.0 with Crossterm 0.28.1 renders the terminal UI and handles input (`Cargo.lock`, `crates/codegen/xai-grok-pager/Cargo.toml`).

**Testing:**
- Use Cargo’s test harness and target individual crates, for example `cargo test -p xai-grok-config` (`README.md`).
- Pager test dependencies include Insta 1.43.2 for snapshots, Wiremock 0.6.5 for HTTP mocks, and serial_test 3.2.0 for tests that require serialization (`Cargo.lock`, `crates/codegen/xai-grok-pager/Cargo.toml`; example integration suite: `crates/codegen/xai-grok-pager/tests/settings_e2e.rs`).

**Build/Dev:**
- Use `cargo check -p <crate>`, `cargo clippy -p <crate>`, and `cargo fmt --all`; Clippy and rustfmt are pinned toolchain components (`README.md`, `rust-toolchain.toml`, `clippy.toml`, `rustfmt.toml`).
- `crates/codegen/xai-grok-tools-api/build.rs` generates RPC bindings through `crates/build/xai-proto-build/`. The lookup order is `PROTOC`, the DotSlash-managed `bin/protoc` (protobuf 29.3), then `protoc` on `PATH` (`crates/build/xai-proto-build/src/find_protoc.rs`, `bin/protoc`).

## Key Dependencies

**Critical:**
- Patched `async-openai` 0.33.1 supplies OpenAI-compatible API types and client support; the sampler implements streaming across supported backends (`Cargo.toml`, `Cargo.lock`, `crates/codegen/xai-grok-sampler/src/client.rs`).
- `agent-client-protocol` 0.10.4 implements editor-facing ACP; `rmcp` 3.4.0 implements MCP client transports (`Cargo.lock`, `crates/codegen/xai-acp-lib/Cargo.toml`, `crates/codegen/xai-grok-mcp/Cargo.toml`).
- Serde 1.0.228 handles structured data; bundled `rusqlite` 0.37.0 provides embedded SQLite for session search and dashboard state (`Cargo.lock`, `crates/codegen/xai-grok-config/Cargo.toml`, `crates/codegen/xai-grok-session-search/Cargo.toml`, `crates/codegen/xai-grok-dashboard-store/Cargo.toml`).

**Infrastructure:**
- Reqwest 0.12.24 and rustls 0.23.37 support shared HTTPS clients; MCP uses a separate Reqwest 0.13.4 dependency for `rmcp` compatibility (`Cargo.lock`, `crates/codegen/xai-grok-http/src/lib.rs`, `crates/codegen/xai-grok-mcp/Cargo.toml`).
- Prost and Tonic 0.14.3 provide protobuf and gRPC support (`Cargo.lock`, `crates/codegen/xai-grok-tools-api/Cargo.toml`).
- Mermaid rendering uses vendored Rust crates (`crates/codegen/xai-grok-mermaid/Cargo.toml`, `third_party/mermaid-to-svg/Cargo.toml`, `third_party/dagre_rust/Cargo.toml`, `third_party/graphlib_rust/Cargo.toml`, `third_party/ordered_hashmap/Cargo.toml`).

## Configuration

**Environment:**
- Defaults work without a config file. User settings live in `~/.grok/config.toml` by default; `GROK_HOME` relocates application state. Use `GROK_CONFIG` for an inline JSON overlay or `GROK_CONFIG_PATH` for a JSON/TOML overlay. Organization requirements and MDM constrain file overlays; project `.grok/config.toml` contributes MCP, plugins, and permissions (`crates/codegen/xai-grok-config/src/loader.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/05-configuration.md`).
- CLI flags and direct environment settings are separate from file overlays. Inference can use browser sign-in or `XAI_API_KEY`; enterprise and custom-backend options are documented in `crates/codegen/xai-grok-pager/docs/user-guide/02-authentication.md` and `crates/codegen/xai-grok-pager/docs/user-guide/11-custom-models.md`.

**Build:**
- Treat root `Cargo.toml` as generated; put crate dependency and feature changes in the corresponding manifest. `.cargo/config.toml` supplies target-specific linker/compiler settings; `Cargo.toml` defines the separate `release-dist` profile (`README.md`, `.cargo/config.toml`, `Cargo.toml`).
- The binary manifest gates stock functionality, sandbox enforcement and the Unix jemalloc allocator through Cargo features (`crates/codegen/xai-grok-pager-bin/Cargo.toml`).

## Platform Requirements

**Development:**
- macOS and Linux are the documented source-build hosts; Windows source builds are best-effort. Have Rust and a working protoc setup; use `cargo build -p xai-grok-pager-bin --release` for a local release artifact (`README.md`, `bin/protoc`).

**Production:**
- Deployment is to user machines as a native binary, not a hosted application. Released builds target macOS, Linux and Windows; the npm wrapper lists arm64 and x64 artifacts on all three (`README.md`, `crates/codegen/xai-grok-pager/npm/grok/package.json`).

---

*Stack analysis: 2026-12-10*  
*Update after major dependency changes*
