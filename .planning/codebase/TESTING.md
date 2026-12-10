# Testing Patterns

**Analysis Date:** 2026-12-10

## Test Framework

**Runner:**
- Use Cargo's Rust test harness and built-in `#[test]`; async suites use `#[tokio::test]`. The workspace declares Tokio 1 in `Cargo.toml`, and `rust-toolchain.toml` pins Rust 1.94.0.
- Package manifests own test dependencies and explicit targets, e.g. `crates/codegen/xai-grok-config/Cargo.toml` and `crates/codegen/xai-grok-pager-pty-harness/Cargo.toml`.

**Assertion Library:**
- Use Rust's `assert!`, `assert_eq!`, `expect`, and `expect_err` for behavioral assertions; see `crates/codegen/xai-grok-config/src/fs_atomic_tests.rs`. Insta supplies selected render snapshots in `crates/codegen/xai-grok-pager/src/app/status_blocks.rs`.

**Run Commands:**
- From the repository root, `README.md` documents targeted testing. The PTY invocation is documented in `crates/codegen/xai-grok-pager-pty-harness/tests/prompt_history_durable_quit.rs`. Commands were checked against the documentation and package layout, not executed.

```bash
cargo test -p xai-grok-config
cargo test -p xai-grok-pager-pty-harness --test prompt_history_durable_quit \
  -- --ignored --nocapture
```

- The PTY suite needs a real pager executable; `README.md` documents `cargo build -p xai-grok-pager-bin --release` and the artifact name. Check the harness's binary resolution before running spawn tests. The root README lists the pinned toolchain, DotSlash/protoc, and macOS/Linux build-host support; Windows is best-effort.
- No watch-mode command is documented in `README.md`.

## Test File Organization

**Location:**
- Use inline `#[cfg(test)] mod tests` for compact private-unit coverage, as in `crates/codegen/xai-grok-config/src/loader.rs`, and a `#[path]` sibling for larger suites, as in `crates/codegen/xai-grok-config/src/fs_atomic.rs`.
- Put public API integration tests under crate-local `tests/`, e.g. `crates/codegen/xai-grok-active-sessions/tests/smoke.rs`. Spawn-only PTY tests belong in `crates/codegen/xai-grok-pager-pty-harness/tests/`, not in the pager implementation crate.

**Naming:**
- Name sibling tests `<module>_tests.rs` and integration/PTY files for the feature or scenario; e.g. `crates/codegen/xai-grok-config/src/fs_atomic_tests.rs` and `crates/codegen/xai-grok-pager-pty-harness/tests/prompt_history_durable_quit.rs`.

**Structure:**
```text
crates/codegen/
  xai-grok-config/src/{fs_atomic.rs,fs_atomic_tests.rs}
  xai-grok-active-sessions/tests/smoke.rs
  xai-grok-pager/src/app/{status_blocks.rs,snapshots/}
  xai-grok-pager-pty-harness/tests/{prompt_history_durable_quit.rs,pty_e2e_smoke.rs,pty_e2e/}
  xai-grok-test-support/src/
```

## Test Structure

**Suite Organization:**
- A small unit suite stays next to its implementation; a large sibling suite retains private access. The declaration in `crates/codegen/xai-grok-config/src/fs_atomic.rs` follows this pattern:

```rust
#[cfg(test)]
#[path = "fs_atomic_tests.rs"]
mod tests;
```

**Patterns:**
- Arrange a fresh fixture, drive the public operation, and assert the resulting state. `crates/codegen/xai-grok-active-sessions/tests/smoke.rs` creates one temporary directory, registers sessions, and checks the listing after unregistering and pruning.
- Let temporary directory and process owners handle teardown. Keep a `TestSandbox` alive for every child using it; `crates/codegen/xai-grok-test-support/README.md` documents the ownership contract.

## Mocking

**Framework:**
- Reuse Rust test doubles from `crates/codegen/xai-grok-test-support/README.md` instead of contacting remote inference, telemetry, or managed config services. `MockInferenceServer` uses a loopback address and shuts down on drop.

**Patterns:**
- Build scripted replies with `Conversation::nth(1).reply("done")`, pass them to `server.set_conversations(...)`, and check script completion and requests as appropriate. For concurrency assertions, use the expectation handles and barriers documented in `crates/codegen/xai-grok-test-support/README.md`.

**What to Mock:**
- Mock remote responses and isolate child environment and home paths with `TestSandbox`; apply test-specific settings to the child, not the host process. See `crates/codegen/xai-grok-test-support/README.md`.

**What NOT to Mock:**
- Use the real filesystem in a temp directory for filesystem semantics (`crates/codegen/xai-grok-active-sessions/tests/smoke.rs`) and the real pager process for terminal behavior (`crates/codegen/xai-grok-pager-pty-harness/tests/prompt_history_durable_quit.rs`).

## Fixtures and Factories

**Test Data:**
- Prefer small scenario-local helper constructors for typed data, e.g. `session(id, pid)` in `crates/codegen/xai-grok-active-sessions/tests/smoke.rs`. Use `tempfile::tempdir()` for isolated filesystem setup, as in `crates/codegen/xai-grok-config/src/fs_atomic_tests.rs`.

**Location:**
- Shared sandbox, process, and mock factories live in `crates/codegen/xai-grok-test-support/src/`; generic test utilities live in `crates/common/xai-test-utils/src/`.
- Check in reusable synthetic inputs with their owning suite, e.g. `crates/codegen/xai-grok-shell/tests/fixtures/synthetic_clean_completion.json` and `crates/build/xai-proto-build/test_data/debug_redact_plain.proto`.

## Coverage

**Requirements and Configuration:**
- No line-coverage threshold or report command is documented in `README.md`; the tracked tree has no detected coverage runner configuration. Renderer fuzzing is coverage-guided input generation, not a workspace coverage report.

**View Coverage:**
- Not documented. For renderer fuzzing, `crates/codegen/xai-grok-markdown/fuzz/README.md` documents this bounded command from `crates/codegen/xai-grok-markdown`, with `cargo-fuzz` and a nightly toolchain installed:

```bash
cargo +nightly fuzz run render_all fuzz/corpus/render_all fuzz/seeds/render_all -- -max_len=16384 -max_total_time=300
```

## Test Types

**Unit Tests:**
- Test parsing, formatters, and focused behavior near their implementation, e.g. `crates/codegen/xai-grok-pager/src/app/status_blocks.rs`. Assert both state and externally meaningful failures.

**Integration Tests:**
- Exercise public APIs and real local resources with isolated setup, such as the active-session lifecycle in `crates/codegen/xai-grok-active-sessions/tests/smoke.rs`. Shell integration helpers are at `crates/codegen/xai-grok-shell/tests/common/mod.rs`.

**E2E Tests:**
- PTY tests drive the real pager against local mocks using `ContentController` and `PtyHarness`. Spawn-only suites are separate from ordinary pager tests and commonly `#[ignore]`d; use the target's documented opt-in command and honor `#[cfg(unix)]` for signal-specific cases. See `crates/codegen/xai-grok-pager-pty-harness/Cargo.toml` and `crates/codegen/xai-grok-pager-pty-harness/tests/prompt_history_durable_quit.rs`.
- Fuzzing complements these suites: `crates/codegen/xai-grok-markdown/fuzz/fuzz_targets/render_all.rs` and `crates/codegen/xai-grok-markdown/fuzz/README.md` cover full and streaming rendering with checked-in seeds.

## Common Patterns

**Async Testing:**
- For spawned UI scenarios, use `#[tokio::test(flavor = "multi_thread", worker_threads = 2)]` and wait for a specific signal with a bounded timeout (e.g. `wait_for_turn_idle` or `wait_for_text`), following `crates/codegen/xai-grok-pager-pty-harness/tests/prompt_history_durable_quit.rs`.

**Error Testing:**
- Capture the expected `Err` with `expect_err`, assert its `ErrorKind`, and check observable state. The existing-file case in `crates/codegen/xai-grok-config/src/fs_atomic_tests.rs` checks `AlreadyExists` and that the prior file content remains intact.

**Snapshot Testing:**
- Use `insta::assert_snapshot!` for multiline terminal output and ordinary assertions for individual branches. See `crates/codegen/xai-grok-pager/src/app/status_blocks.rs` and its `crates/codegen/xai-grok-pager/src/app/snapshots/` directory.

---

*Testing analysis: 2026-12-10*
*Update when test patterns change*
