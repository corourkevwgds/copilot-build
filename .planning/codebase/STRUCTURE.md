# Codebase Structure

**Analysis Date:** 2026-12-10

## Directory Layout

```text
copilot-build/
├── .cargo/                            # Cargo build configuration
├── .planning/codebase/                # Codebase maps, not runtime source
├── bin/                               # Build-tool launchers
├── crates/
│   ├── build/xai-proto-build/          # Protobuf build helpers
│   ├── codegen/                       # Product and supporting Rust crates
│   │   ├── xai-grok-pager-bin/        # Main executable and composition root
│   │   ├── xai-grok-pager/            # TUI, command clients, and user guide
│   │   ├── xai-grok-shell/            # Runtime, endpoints, sessions, leader
│   │   ├── xai-grok-agent/            # Agent assembly and prompt components
│   │   ├── xai-grok-sampler/          # Inference client and stream processing
│   │   ├── xai-chat-state/            # Conversation state actor
│   │   ├── xai-grok-tools/            # Tool registry and implementations
│   │   └── xai-grok-workspace/        # Workspace, worktrees, checkpoints
│   └── common/                        # Shared runtime and protocol crates
├── prod/mc/cli-chat-proxy-types/       # Shared proxy data types, not the proxy application
├── third_party/                       # Checked-in upstream Mermaid dependencies
├── Cargo.toml                         # Generated workspace manifest
├── Cargo.lock                         # Locked dependency resolution
└── SOURCE_REV                         # Monorepo snapshot revision
```

## Directory Purposes

**`crates/codegen/`:**
- Purpose: The main CLI dependency closure. This directory contains regular hand-maintained Rust crates, not just generated outputs.
- Contains: Product UI, runtime, tooling, configuration, platform support, and related tests.
- Key files: `crates/codegen/xai-grok-pager-bin/src/main.rs`, `crates/codegen/xai-grok-shell/src/lib.rs`, `crates/codegen/xai-grok-tools/src/lib.rs`.
- Subdirectories: Within the pager use `src/app/` for orchestration, `src/views/` for presentation, `src/scrollback/` for history display, and `src/slash/` for slash command handling. Within the shell use `src/agent/` for startup/endpoints, `src/leader/` for leader IPC, and `src/session/` for session logic (`crates/codegen/xai-grok-pager/`, `crates/codegen/xai-grok-shell/`).

**`crates/common/`:**
- Purpose: Shared contracts and subsystems used by the CLI dependency closure.
- Contains: `crates/common/xai-tool-runtime/`, `crates/common/xai-tool-protocol/`, `crates/common/xai-tool-types/`, and reusable facilities such as `crates/common/xai-test-utils/`.
- Key files: `crates/common/xai-tool-runtime/src/tool.rs`, `crates/common/xai-tool-runtime/src/dispatch.rs`.

**`crates/build/` and `bin/`:**
- Purpose: Build-time tooling, not installed CLI command implementations.
- Key files: `crates/build/xai-proto-build/src/lib.rs`, `crates/build/xai-proto-build/src/find_protoc.rs`, `bin/protoc`.
- Consumer example: `crates/codegen/xai-grok-tools-api/build.rs` compiles definitions under `crates/codegen/xai-grok-tools-api/proto/`.

**`prod/mc/` and `third_party/`:**
- `prod/mc/cli-chat-proxy-types/src/lib.rs` collects shared proxy data types; locate session and policy-related payload types beside it under `prod/mc/cli-chat-proxy-types/src/`.
- `third_party/mermaid-to-svg/`, `third_party/dagre_rust/`, `third_party/graphlib_rust/`, and `third_party/ordered_hashmap/` are vendored workspace members. Keep product integration in `crates/codegen/xai-grok-mermaid/`; consult `third_party/NOTICE` for attribution.

## Key File Locations

**Entry Points:**
- `crates/codegen/xai-grok-pager-bin/src/main.rs`: Process initialization, command routing, and binary composition.
- `crates/codegen/xai-grok-pager/src/app/mod.rs`: Interactive app startup; `crates/codegen/xai-grok-pager/src/headless.rs`: one-shot client.
- `crates/codegen/xai-grok-shell/src/agent/app.rs`: Runtime stdio, leader, and headless entry points.
- `crates/codegen/xai-grok-workspace/src/bin/workspace_server.rs`: Standalone workspace server.

**Configuration:**
- `Cargo.toml` and `Cargo.lock`: Workspace membership, dependency policy, and lockfile. Follow `README.md`: prefer edits to the owning crate's `Cargo.toml`, not the generated root manifest.
- `.cargo/config.toml`, `rust-toolchain.toml`, `rustfmt.toml`, and `clippy.toml`: Build, toolchain, formatting, and lint configuration.
- `crates/codegen/xai-grok-config/src/loader.rs`, `crates/codegen/xai-grok-config/src/config_layers.rs`, and `crates/codegen/xai-grok-config-types/`: Application config loading, layered config, and shared types.

**Core Logic:**
- `crates/codegen/xai-grok-pager/src/app/event_loop.rs`, `crates/codegen/xai-grok-pager/src/app/app_view.rs`: UI loop and view state.
- `crates/codegen/xai-grok-shell/src/session/acp_session.rs`, `crates/codegen/xai-grok-shell/src/session/acp_session_impl/`: Session state and turn orchestration.
- `crates/codegen/xai-grok-sampler/src/client.rs`, `crates/codegen/xai-grok-sampler/src/stream/`: Model client and stream processing.
- `crates/codegen/xai-grok-workspace/src/handle.rs`, `crates/codegen/xai-grok-workspace/src/session/`: Workspace access and checkpoint/file state.

**Testing:**
- `crates/codegen/xai-grok-pager/src/app/app_view_tests.rs`: Co-located view tests.
- `crates/codegen/xai-grok-pager/tests/settings_e2e.rs`, `crates/codegen/xai-grok-shell/tests/acp_harness/mod.rs`: Crate-root integration tests and ACP harness.
- `crates/codegen/xai-grok-pager/src/app/snapshots/`, `crates/codegen/xai-grok-shell/tests/fixtures/`: Put snapshots or fixture data beside the suites that own them.
- `crates/codegen/xai-grok-pager-pty-harness/src/bin/`: Standalone terminal probes and scenarios.

**Documentation:**
- `README.md`: Build, development, and repository orientation.
- `crates/codegen/xai-grok-pager/docs/user-guide/`: Numbered end-user guides for CLI and TUI features.
- `CONTRIBUTING.md`, `SECURITY.md`, and `THIRD-PARTY-NOTICES`: Project policies and attribution.

## Naming Conventions

**Files:**
- Use `snake_case.rs` for Rust modules (`crates/codegen/xai-grok-shell/src/session/prompt_queue.rs`).
- Follow co-located `*_tests.rs` where the production module already declares a sibling test module (`crates/codegen/xai-grok-pager/src/agent_runtime_tests.rs`).

**Directories:**
- Use kebab-case for first-party crates (`crates/codegen/xai-grok-workspace-types/`) and snake_case for nested Rust module directories (`crates/codegen/xai-grok-shell/src/session/acp_session_impl/`).

**Special Patterns:**
- Use `src/lib.rs` for crate exports and `src/main.rs` or `src/bin/` for executables. Directory modules can have `mod.rs` (`crates/codegen/xai-grok-pager/src/acp/mod.rs`); follow the owning crate's module layout.

## Where to Add New Code

**New Feature:**
- Put terminal state, actions, and effects under `crates/codegen/xai-grok-pager/src/app/` and feature rendering under `crates/codegen/xai-grok-pager/src/views/`. Keep session behavior in `crates/codegen/xai-grok-shell/src/session/`.
- Add focused sibling tests or cross-component integration tests in `crates/codegen/xai-grok-pager/tests/` or `crates/codegen/xai-grok-shell/tests/`. Put config changes in `crates/codegen/xai-grok-config/` and `crates/codegen/xai-grok-config-types/` as applicable.

**New Component/Module:**
- Put a concrete tool in `crates/codegen/xai-grok-tools/src/implementations/` and use the registry in `crates/codegen/xai-grok-tools/src/registry/`. Keep generic dispatch interfaces in `crates/common/xai-tool-runtime/` and workspace request types in `crates/codegen/xai-grok-workspace-types/`.
- Put reusable terminal primitives in `crates/codegen/xai-grok-pager-render/src/`, not in the executable crate. Add tests in the crate that owns the behavior.

**New Route/Command:**
- Define CLI commands in `crates/codegen/xai-grok-pager/src/app/cli.rs` and route them from `crates/codegen/xai-grok-pager-bin/src/main.rs` into the owning module. For slash commands, start at `crates/codegen/xai-grok-pager/src/slash/registry.rs` and consult shell-side handling in `crates/codegen/xai-grok-shell/src/session/slash_commands.rs`.
- Place parser tests next to CLI code and behavior tests in the owning crate's `tests/` or sibling test module (`crates/codegen/xai-grok-pager/tests/`, `crates/codegen/xai-grok-shell/tests/`).

**Utilities:**
- Prefer the owning crate's helpers for local reuse (`crates/codegen/xai-grok-shell/src/util/`). Use existing focused crates for shared filesystem and path utilities (`crates/codegen/xai-file-utils/`, `crates/codegen/xai-grok-paths/`).

## Special Directories

**`target/`:**
- Purpose: Generated Cargo build output, including the `xai-grok-pager` artifact.
- Source: Cargo builds driven by `Cargo.toml`; ignored by `.gitignore`.

**`third_party/`:**
- Purpose: Vendored source, not generated output or a cache of normal Cargo dependencies.
- Source: Upstream projects with local manifests and attribution (`third_party/README.md`, `third_party/NOTICE`); tracked.

**`.planning/codebase/`:**
- Purpose: Local planning reference; not a Cargo workspace member (`Cargo.toml`).
- Source: Repository mapping, including `.planning/codebase/ARCHITECTURE.md` and `.planning/codebase/STRUCTURE.md`.

---

*Structure analysis: 2026-12-10*
