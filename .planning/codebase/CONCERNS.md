# Codebase Concerns

**Analysis Date:** 2026-12-10

Scope: Full repository, static review only. No tests or benchmarks were run; capacity figures below describe fixtures, not production limits.

## Tech Debt

**Atomicity is not a workspace filesystem contract**
- Issue: `crates/codegen/xai-grok-workspace/src/file_system/fs.rs` leaves atomic writes as a TODO; `crates/codegen/xai-grok-workspace/src/file_system/local_fs.rs` writes directly to the destination.
- Why: The shared trait exposes a generic write operation without a durability guarantee. The separate upload path in `crates/codegen/xai-grok-workspace/src/file_system/client_fs.rs` stages and atomically finalizes uploads.
- Impact: Callers cannot assume that an interrupted local overwrite preserves the previous file, or infer local behavior from upload tests.
- Fix approach: Define which writes need atomic replacement versus crash durability. Implement and test the chosen guarantees per backend before callers rely on them.

**Error classification depends partly on display text**
- Issue: `crates/codegen/xai-grok-pager/src/app/error_display.rs` still parses untyped error strings as a compatibility fallback.
- Why: Older peers omit typed error fields, and the exhausted-retry path has no typed truncation signal.
- Impact: Seemingly cosmetic error wording changes can silently change the TUI's classification and recovery guidance.
- Fix approach: Carry typed errors through retry exhaustion first; preserve mixed-version fixtures while the legacy fallback remains required.

## Known Bugs

**Multiline zsh entries appear as separate suggestions**
- Symptoms: A multiline history entry may appear as fragments instead of one complete suggestion.
- Trigger: A zsh history record contains backslash-newline continuations; the limitation is documented in `crates/codegen/xai-grok-shell/src/extensions/suggest/history_provider.rs`.
- Workaround: Use the shell's native history for multiline entries.
- Root cause: The zsh loader iterates physical lines without assembling continued records.
- Blocked by: No blocker identified in `crates/codegen/xai-grok-shell/src/extensions/suggest/history_provider.rs`.

## Security Considerations

**Tool approvals and OS isolation are distinct controls**
- Risk: Treating approval settings and OS isolation as interchangeable can create incorrect deployment assumptions, especially across hosts.
- Current mitigation: `crates/codegen/xai-grok-pager/docs/user-guide/22-permissions-and-safety.md` documents approval modes and allow/ask/deny rules. `crates/codegen/xai-grok-pager/docs/user-guide/18-sandbox.md` documents OS-backed filesystem restrictions and platform differences in child-network enforcement.
- Recommendations: Keep automation on least-privilege profiles, verify required isolation on each supported host, and use separate host-level controls where the selected platform does not provide the required confinement. Follow the private disclosure process in `SECURITY.md`.

## Performance Bottlenecks

**Shell-history loading does more work than the result size suggests**
- Problem: A cap on returned suggestions does not cap parsing work or peak memory.
- Measurement: `crates/codegen/xai-grok-shell/src/extensions/suggest/history_provider.rs` keeps at most 200 commands; no timing or memory measurement was taken.
- Cause: The zsh loader reads the whole file, collects parsed records, then trims. Running the read on a blocking worker keeps it off the async executor but does not eliminate the work.
- Improvement path: Benchmark large synthetic histories; evaluate bounded tail reads or a streaming rolling buffer. Preserve complete records and newest-first ordering.

**Warm-frame benchmarks do not capture first-render costs**
- Problem: Regressions in parsing, highlighting, or wrapping may leave warm-frame results unchanged.
- Measurement: `crates/codegen/xai-grok-pager/benches/render.rs` defines a 120×50 viewport and a 3,000-entry reveal workload; no latency measurement was taken.
- Cause: The frame benchmark constructs entries and primes wrapping outside the timed loop.
- Improvement path: Keep the isolated frame benchmark and add a cold-content or first-visible-frame benchmark alongside the PTY workloads in `crates/codegen/xai-grok-pager-pty-harness/benches/pty_bench.rs`.

## Fragile Areas

**Terminal handoff and input scheduling share the same event loop**
- Why fragile: `crates/codegen/xai-grok-pager/src/app/event_loop.rs` coordinates typeahead replay, paste coalescing, terminal writer synchronization, child-process handoff, and incoming ACP events. Branch ordering affects which work can proceed under load.
- Common failures to guard against: Lost input around startup or suspend/resume, delayed redraw, and terminal state not restored after returning from an external editor.
- Safe modification: Keep input normalization separate from terminal side effects. Review event ordering and test both busy and idle handoffs.
- Test coverage: `crates/codegen/xai-grok-pager-pty-harness/tests/pty_e2e_smoke.rs` includes startup, input, and external-editor cases, but these cases are opt-in under Cargo.

## Scaling Limits

**Session-list page size does not bound candidate work**
- Current capacity: `crates/codegen/xai-grok-shell/benches/session_list.rs` defines a warm-process fixture with 3,000 workspaces and 9,864 summaries. This is not a capacity claim.
- Limit: No measured threshold. `crates/codegen/xai-grok-shell/src/session/unified_list/mod.rs` can load all local summaries for an unscoped list; `crates/codegen/xai-grok-shell/src/session/unified_list/cursor.rs` sorts eligible rows before page selection.
- Symptoms at limit: Larger stores can increase listing latency and temporary allocations even for small pages. The benchmark excludes ACP transport and pager processing.
- Scaling path: Measure cold and warm end-to-end listing before optimizing; push filtering and ordering closer to storage while preserving cursor ordering across sources.

## Dependencies at Risk

**Git-patched and locally modified dependencies**
- Risk: `Cargo.toml` patches `async-openai` to a specific Git revision recorded in `Cargo.lock`, so an uncached build needs access to that source. `third_party/mermaid-to-svg/Cargo.toml` records local changes and omitted upstream test fixtures.
- Impact: A routine lockfile update does not retire the Git fork or transfer fixes into the vendored layout stack. Re-vendoring can regress diagram output if local patches or test cases are overlooked.
- Migration plan: Record which behaviors require the fork and test them before evaluating a registry release. For Mermaid, follow `third_party/README.md`, reapply reviewed patches, and run `crates/codegen/xai-grok-mermaid/tests/pure_engine.rs` plus the pager subprocess tests in `crates/codegen/xai-grok-pager/tests/mermaid_render_subprocess.rs`.

## Missing Critical Features

**Reproducible source-build validation across hosts**
- Problem: `README.md` documents Windows source builds as best-effort. `bin/protoc` pins downloads for Apple Silicon and Linux x86-64/AArch64 only; the tracked tree has no `.github/workflows/` files or Bazel `BUILD` files to make the internal test matrix inspectable here.
- Current workaround: Provision a known `protoc` through the supported override or `PATH` fallback in `crates/build/xai-proto-build/src/find_protoc.rs`; run targeted Cargo checks as documented in `README.md`.
- Blocks: A single documented, repeatable validation path for every advertised source-build host, particularly Windows and hosts outside the DotSlash manifest.
- Implementation complexity: Moderate. Pin host prerequisites, add clean-host checks to the source export or its generator, and keep the generated workspace rules in `Cargo.toml` intact.

## Test Coverage Gaps

**Default Cargo checks miss process-level TUI coverage**
- What's not tested: Ordinary pager and pager-binary test runs do not include the separate `crates/codegen/xai-grok-pager-pty-harness/Cargo.toml` crate; spawn-only suites such as `crates/codegen/xai-grok-pager-pty-harness/tests/pty_e2e_smoke.rs` are ignored by default even when that harness is selected.
- Risk: Startup, interactive input, terminal handoff, and shutdown regressions can escape per-crate validation.
- Priority: High.
- Difficulty to test: The suite needs a built CLI and working PTY support. Document an explicit opt-in smoke run with bounded concurrency rather than making the full suite a default gate.

**Backend-specific write guarantees and multiline history**
- What's not tested: Atomic upload finalization is exercised in `crates/codegen/xai-grok-workspace/src/file_system/client_fs.rs`, but that test does not cover interrupted direct replacement in `crates/codegen/xai-grok-workspace/src/file_system/local_fs.rs`. The zsh parser tests in `crates/codegen/xai-grok-shell/src/extensions/suggest/history_provider.rs` cover plain and extended records but not continued records.
- Risk: Local-write recovery and the completeness of multiline suggestions are not protected by the adjacent happy-path tests.
- Priority: Medium.
- Difficulty to test: Use a small synthetic history fixture for continuations. For local writes, define the contract first and add deterministic failure injection before testing crash durability.

---

*Concerns audit: 2026-12-10*
*Update as issues are fixed or new ones discovered*
