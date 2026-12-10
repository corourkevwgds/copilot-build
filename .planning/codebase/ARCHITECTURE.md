<!-- refreshed: 2026-12-10 -->
# Architecture

**Analysis Date:** 2026-12-10

## Pattern Overview

**Overall:** A modular Rust CLI with a terminal front end and an asynchronous, session-oriented runtime. The front end and runtime communicate through the Agent Client Protocol (ACP); deployment does not require a separate local service for every invocation.

**Key Characteristics:**
- The `grok` executable is composed in `crates/codegen/xai-grok-pager-bin/src/main.rs`; its Cargo binary name is `xai-grok-pager` (`crates/codegen/xai-grok-pager-bin/Cargo.toml`).
- Interactive, one-shot, stdio, and leader modes select adapters around the shell runtime rather than maintaining independent implementations of a conversation (`crates/codegen/xai-grok-pager/src/agent_runtime.rs`, `crates/codegen/xai-grok-shell/src/agent/app.rs`).
- Keep terminal presentation, session orchestration, model I/O, and workspace access in their respective crates (`crates/codegen/xai-grok-pager/`, `crates/codegen/xai-grok-shell/`, `crates/codegen/xai-grok-sampler/`, `crates/codegen/xai-grok-workspace/`).

## Layers

**Composition and presentation:**
- Purpose: Parse commands, initialize the process, and translate terminal input and runtime events into application state and views.
- Contains: CLI types in `crates/codegen/xai-grok-pager/src/app/cli.rs`; the event loop and view state in `crates/codegen/xai-grok-pager/src/app/event_loop.rs` and `crates/codegen/xai-grok-pager/src/app/app_view.rs`.
- Depends on: ACP client adapters in `crates/codegen/xai-grok-pager/src/acp/`, and reusable terminal/rendering support in `crates/codegen/xai-grok-pager-render/`.
- Used by: `crates/codegen/xai-grok-pager-bin/src/main.rs`, which also installs the minimal presentation implementation from `crates/codegen/xai-grok-pager-minimal/`.

**Runtime and session orchestration:**
- Purpose: Bootstrap configuration and models, expose ACP endpoints, own the session lifecycle, and coordinate sampling and tool results.
- Contains: Endpoint startup in `crates/codegen/xai-grok-shell/src/agent/app.rs`, bootstrap in `crates/codegen/xai-grok-shell/src/agent/init.rs`, and session behavior in `crates/codegen/xai-grok-shell/src/session/acp_session_impl/`.
- Depends on: Agent construction in `crates/codegen/xai-grok-agent/src/builder.rs`, inference streaming in `crates/codegen/xai-grok-sampler/src/`, and chat history state in `crates/codegen/xai-chat-state/src/`.
- Used by: The pager's interactive and one-shot clients and editor clients using stdio (`crates/codegen/xai-grok-pager/src/acp/`, `crates/codegen/xai-grok-pager/src/headless.rs`, `crates/codegen/xai-grok-shell/src/agent/app.rs`).

**Tool and workspace boundary:**
- Purpose: Separate tool contracts and registration from host filesystem, version control, worktrees, and checkpoints.
- Contains: Shared interfaces in `crates/common/xai-tool-runtime/src/`, concrete tools and registry in `crates/codegen/xai-grok-tools/src/`, and workspace operations in `crates/codegen/xai-grok-workspace/src/`.
- Depends on: Typed workspace requests and events in `crates/codegen/xai-grok-workspace-types/src/`; workspace client/daemon support lives in `crates/codegen/xai-grok-workspace-client/` and `crates/codegen/xai-grok-workspace-daemon/`.
- Used by: The shell session's dispatch layer (`crates/codegen/xai-grok-shell/src/session/acp_session_impl/tool_dispatch.rs`).

## Data Flow

**Interactive turn:**
1. `main` parses `PagerArgs` and selects the terminal application when no one-shot or other command takes precedence (`crates/codegen/xai-grok-pager-bin/src/main.rs`, `crates/codegen/xai-grok-pager/src/app/cli.rs`).
2. `app::run` starts the UI. The event loop multiplexes input and other asynchronous events, delegating view state and rendering to `AppView` (`crates/codegen/xai-grok-pager/src/app/mod.rs`, `crates/codegen/xai-grok-pager/src/app/event_loop.rs`, `crates/codegen/xai-grok-pager/src/app/app_view.rs`).
3. The ACP adapter connects the UI to the runtime through a local agent connection or a leader bridge (`crates/codegen/xai-grok-pager/src/acp/spawn.rs`, `crates/codegen/xai-grok-pager/src/acp/leader_bridge.rs`). The shared gateway adapts protocol connections to typed channels (`crates/codegen/xai-acp-lib/src/gateway.rs`).
4. The shell session coordinates the turn. Sampling requests and stream handling cross the sampler boundary; tool calls pass through the session dispatch layer (`crates/codegen/xai-grok-shell/src/session/acp_session_impl/run_loop.rs`, `crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs`, `crates/codegen/xai-grok-shell/src/session/acp_session_impl/tool_dispatch.rs`).
5. Session updates return over ACP and are routed into presentation state by `crates/codegen/xai-grok-pager/src/app/acp_handler/`; the UI renders the resulting state rather than reading the sampler directly.

**Non-interactive output:**
1. The one-shot CLI selects `headless::run_single_turn` for prompt input, and the headless path handles output formatting instead of terminal rendering (`crates/codegen/xai-grok-pager-bin/src/main.rs`, `crates/codegen/xai-grok-pager/src/headless.rs`).
2. Embedded clients invoke the stdio agent; `AgentRuntime::run_stdio` delegates to the shell endpoint, which reads stdin and serves ACP (`crates/codegen/xai-grok-pager/src/agent_runtime.rs`, `crates/codegen/xai-grok-shell/src/agent/app.rs`).

**State Management:**
- Keep UI state in `AppView` (`crates/codegen/xai-grok-pager/src/app/app_view.rs`). Use the `ChatStateHandle` mailbox for conversation history and usage updates instead of mutating history from clients (`crates/codegen/xai-chat-state/src/handle.rs`, `crates/codegen/xai-chat-state/src/actor/`).
- The shell adapts the chat persistence trait to session storage and replay (`crates/codegen/xai-grok-shell/src/session/chat_persistence.rs`, `crates/codegen/xai-grok-shell/src/session/storage/`). Workspace file state and checkpoints belong to a different boundary (`crates/codegen/xai-grok-workspace/src/session/`).

## Key Abstractions

**ACP connection and gateway:**
- Purpose: Give UI and embedded clients a protocol boundary for requests and session updates.
- Examples: `AcpConnection` in `crates/codegen/xai-grok-pager/src/acp/mod.rs`; sender/receiver pair in `crates/codegen/xai-acp-lib/src/gateway.rs`.
- Pattern: Transport adapter with typed channels. Respect the `LocalSet` required by the leader client bridge rather than assuming its tasks are `Send` (`crates/codegen/xai-grok-pager/src/acp/leader_bridge.rs`).

**Agent and session:**
- Purpose: Separate assembly of the agent from state and orchestration for a live conversation.
- Examples: `AgentBuilder` in `crates/codegen/xai-grok-agent/src/builder.rs`; session state in `crates/codegen/xai-grok-shell/src/session/acp_session.rs`.
- Pattern: Builder at construction; session-owned orchestration plus mailbox-backed chat state at runtime (`crates/codegen/xai-chat-state/src/handle.rs`).

**Tool and workspace contracts:**
- Purpose: Keep tool implementations and workspace topology behind interfaces consumed by session code.
- Examples: `Tool`, `ToolDyn`, and `ToolDispatch` in `crates/common/xai-tool-runtime/src/tool.rs` and `crates/common/xai-tool-runtime/src/dispatch.rs`; `WorkspaceHandle` in `crates/codegen/xai-grok-workspace/src/handle.rs`.
- Pattern: Typed tools with a dynamic interface and streamed progress/results; workspace access through a handle.

## Entry Points

| Entry point | Trigger and responsibility | Location |
| --- | --- | --- |
| `grok` / `xai-grok-pager` | Primary process for CLI commands, TUI startup, or one-shot output | `crates/codegen/xai-grok-pager-bin/src/main.rs` |
| Agent subcommands | Select stdio, headless, serve, or leader mode | `crates/codegen/xai-grok-pager-bin/src/main.rs`, `crates/codegen/xai-grok-shell/src/agent/app.rs`, `crates/codegen/xai-grok-shell/src/agent/server.rs` |
| Leader IPC | Hosts the shared runtime for connecting clients | `crates/codegen/xai-grok-shell/src/leader/server.rs` |
| `xai-workspace-server` | Standalone workspace-side binary, distinct from the pager UI | `crates/codegen/xai-grok-workspace/src/bin/workspace_server.rs` |
| `ptyctl` | Auxiliary PTY CLI, not the primary launcher | `crates/codegen/ptyctl-cli/src/main.rs` |

## Error Handling

**Strategy:** Keep subsystem failures typed and translate them at the consumer boundary. CLI startup uses `Result` and reports failures to stderr at the process entry (`crates/codegen/xai-grok-pager-bin/src/main.rs`).

**Patterns:**
- Use runtime and workspace error types at their boundaries (`crates/common/xai-tool-runtime/src/error.rs`, `crates/codegen/xai-grok-workspace/src/error.rs`).
- Keep sampling recovery and ACP error conversion in the shell session, not the UI renderer (`crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs`).

## Cross-Cutting Concerns

**Logging:** Follow startup tracing in `crates/codegen/xai-grok-pager-bin/src/main.rs` and telemetry initialization in `crates/codegen/xai-grok-shell/src/agent/init.rs`; terminal output is a separate presentation concern.

**Validation:** Use `PagerArgs` for CLI shape and `crates/codegen/xai-grok-config/src/loader.rs` and `crates/codegen/xai-grok-config/src/validation.rs` for config parsing and checks. Keep permission and sandbox concerns behind `crates/codegen/xai-grok-workspace/src/permission/` and `crates/codegen/xai-grok-workspace/src/sandbox/`.

**Authentication:** Use the login/auth layer and shell bootstrap rather than handling identity in views (`crates/codegen/xai-grok-login/src/manager.rs`, `crates/codegen/xai-grok-shell/src/agent/init.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/02-authentication.md`).

---

*Architecture analysis: 2026-12-10*
