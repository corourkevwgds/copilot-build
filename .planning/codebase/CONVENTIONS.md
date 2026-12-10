# Coding Conventions

**Analysis Date:** 2026-12-10

## Naming Patterns

**Files:**
- Use `snake_case.rs` for Rust modules and `lib.rs` for a library crate root. Cargo package names can be hyphenated while Rust import paths use underscores, as in `crates/codegen/xai-grok-active-sessions/tests/smoke.rs`.
- For a large unit suite, use a sibling `<module>_tests.rs` wired from the implementation with `#[cfg(test)]` and `#[path = "..."]`; see `crates/codegen/xai-grok-config/src/fs_atomic.rs` and `crates/codegen/xai-grok-config/src/fs_atomic_tests.rs`.

**Functions:**
- Use verbs and `snake_case` for functions, including async functions. Name a test after the behavior it pins, as in `crates/codegen/xai-grok-active-sessions/tests/smoke.rs` and `crates/codegen/xai-grok-pager-pty-harness/tests/prompt_history_durable_quit.rs`.

**Variables:**
- Use `snake_case` for locals and fields and `UPPER_SNAKE_CASE` for constants and statics; see `crates/codegen/xai-grok-config/src/fs_atomic.rs`.

**Types:**
- Use `PascalCase` for structs, enums, and enum variants, e.g. `FuzzyMatchResult`, `MatcherMode`, and `BrowseOnly` in `crates/codegen/xai-fuzzy-file-search/src/lib.rs`.

## Code Style

**Formatting:**
- Use the pinned Rust 1.94.0 toolchain from `rust-toolchain.toml`; first-party manifests such as `crates/codegen/xai-grok-config/Cargo.toml` inherit edition 2024 from `Cargo.toml`.
- Run `cargo fmt --all` as documented in `README.md`. `rustfmt.toml` enables field-init shorthand; use standard rustfmt defaults for widths and indentation.

**Linting:**
- Run `cargo clippy -p <crate>` and `cargo check -p <crate>` as documented in `README.md`; substitute the package name and prefer targeted builds.
- Inherit workspace lints with `[lints] workspace = true`, as in `crates/codegen/xai-grok-config/Cargo.toml`. Treat the generated root `Cargo.toml` as read-only; prefer package manifests per `README.md`.
- Respect API restrictions in `clippy.toml`: use the shared TLS client builders, home resolution helpers, and process lifecycle owners instead of ad hoc equivalents. Crates such as `crates/codegen/xai-fuzzy-file-search/src/lib.rs` also explicitly deny unchecked indexing/slicing; the Cargo Clippy configuration allows indexing in tests.

## Import Organization

**Order:**
1. Start with `std` where the module follows grouped imports; then external dependencies and crate-local imports. See `crates/codegen/xai-fuzzy-file-search/src/lib.rs` and `crates/codegen/xai-grok-config/src/loader.rs`.
2. Match the surrounding module when imports are interleaved or use single-line groups; `crates/build/xai-proto-build/src/lib.rs` is a first-party example with a different layout.

**Grouping:**
- Use blank lines between logical groups and brace imports for related names where helpful. A test module can import parent internals with `use super::*`, as in `crates/codegen/xai-grok-config/src/fs_atomic_tests.rs`.

**Path Aliases:**
- Use Rust paths (`crate::`, `super::`, dependency names) rather than inventing project-wide aliases; see `crates/codegen/xai-grok-config/src/loader.rs`.

## Error Handling

**Patterns:**
- Propagate failures with `?`. Add operation context when crossing tool or I/O boundaries, as the protoc wrapper does with `anyhow::Context` in `crates/build/xai-proto-build/src/lib.rs`.
- Use a typed `thiserror` enum with a `#[source]` when callers need structured errors, following `RequirementsError` in `crates/codegen/xai-grok-config/src/validation.rs`.

**Error Types:**
- Use `io::Result<T>` for low-level filesystem operations; preserve `ErrorKind` so callers can distinguish expected failures, as in `crates/codegen/xai-grok-config/src/fs_atomic.rs`.
- Distinguish deliberate fallbacks from mandatory failures at the boundary: `crates/codegen/xai-grok-config/src/loader.rs` warns when skipping a managed layer; `crates/codegen/xai-grok-config/src/validation.rs` returns a typed startup validation error.

## Logging

**Framework:**
- Use `tracing` events, e.g. `tracing::warn!` in `crates/codegen/xai-grok-config/src/loader.rs`.

**Patterns:**
- Put diagnostic context in fields, such as `path = %path.display()` and `error = %e`, with a message describing the decision. For log assertions, reuse the scoped `MessagePrefixCounter` in `crates/common/xai-test-utils/src/tracing_capture.rs` rather than installing a process-wide subscriber.

## Comments

**When to Comment:**
- Record invariants and platform differences rather than restating control flow. See the platform-specific path handling comments in `crates/codegen/xai-grok-config/src/fs_atomic.rs`.

**Rustdoc:**
- Use `//!` to explain module contracts and `///` for API semantics; link related symbols with Rustdoc intra-doc links, as in `crates/codegen/xai-grok-config/src/lib.rs` and `crates/codegen/xai-fuzzy-file-search/src/lib.rs`.

**TODO Comments:**
- Make follow-up notes actionable; `clippy.toml` links a TODO to its upstream issue and `Cargo.toml` records a condition for tightening a lint.

## Function Design

**Size:**
- Keep public entry points focused and name helpers around decisions: `resolve_atomic_destination` and `resolve_atomic_slot` share the policy-driven resolver in `crates/codegen/xai-grok-config/src/fs_atomic.rs`.

**Parameters:**
- Borrow read-only paths with `&Path`; use an enum instead of an opaque boolean for named policies, following `LeafSymlink` in `crates/codegen/xai-grok-config/src/fs_atomic.rs`. Use a builder when the API exposes several optional settings, as in `crates/build/xai-proto-build/src/lib.rs`.

**Return Values:**
- Use `Result` for fallible operations and `Option` for absence; favor early guards to keep the main path readable, as in `crates/codegen/xai-grok-config/src/validation.rs` and `crates/build/xai-proto-build/src/lib.rs`.

## Module Design

**Exports:**
- Keep implementation modules private or `pub(crate)` when possible. Expose a selective API through `pub use` or deliberate `pub mod` declarations, as in `crates/codegen/xai-grok-config/src/lib.rs`.

**Barrel Files:**
- Use `lib.rs` as the crate façade. Config keeps selective root re-exports (`crates/codegen/xai-grok-config/src/lib.rs`); a types-only crate uses wildcard re-exports for its families (`prod/mc/cli-chat-proxy-types/src/lib.rs`). Match the crate's existing scope.
- Preserve upstream conventions and local patch notes in vendored code rather than applying first-party style wholesale; see `third_party/README.md`.

---

*Convention analysis: 2026-12-10*
*Update when patterns change*
