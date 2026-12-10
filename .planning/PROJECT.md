# Copilot Build

## What This Is

Copilot Build is an independent Rust terminal coding app for people with an existing GitHub Copilot subscription. Personal use on macOS is the first implementation target; v1 uses Homebrew for macOS installation and GitHub Releases downloads for Linux and Windows. The app reuses suitable parts of the existing Rust code while replacing the Grok product and xAI service integrations with a supported Copilot integration.

## Core Value

Use an existing GitHub Copilot subscription to request a repository-aware edit in a Rust TUI, explicitly approve it, and review the resulting diff without sending client-side telemetry.

## Requirements

### Validated

Existing capabilities identified from the codebase map; none are yet verified with Copilot:

- The Rust terminal UI presents streamed agent updates and interactive sessions.
- The application has existing workspace, permission, and diff boundaries that can be evaluated for reuse.
- The upstream application includes separate headless and editor-facing entry points.

### Active

- [ ] Establish a supported Copilot subscription path on macOS before selecting the agent loop.
- [ ] Retain the existing Rust agent loop where a supported subscription integration is proven; otherwise use the official Copilot runtime behind the Rust TUI and reuse suitable local tools through supported interfaces.
- [ ] Stream a repository-aware response, require approval before applying the proposed edit, and display the resulting diff.
- [ ] Remove Grok/xAI branding and functionality from the shipped app, including service integrations, settings, and distribution surfaces, while preserving required attribution.
- [ ] Replace the Grok logo with the GitHub Copilot logo only where authorized; otherwise use an original, neutral icon.
- [ ] Remove inherited client-side telemetry, disable Copilot client-side telemetry, and verify the release has no client telemetry traffic.
- [ ] Verify the same core workflow and privacy gate on macOS, Linux, and Windows; provide Homebrew installation on macOS and downloadable builds on Linux and Windows.

### Out of Scope

- Headless and editor integrations, managed team rollout, and Linux/Windows package-manager distribution are deferred.
- Undocumented endpoints, token extraction, and alternative inference billing are not substitutes for using the existing subscription through a supported path.
- Historical Git revisions and mandatory license or provenance notices are not shipped Grok functionality; retain required notices and attribution.
- GitHub's server-side logging of authorized service requests is outside the app's control.

## Context

- The existing Rust workspace has a terminal front end, a separate agent/session runtime, and reusable workspace and presentation components. See [architecture](codebase/ARCHITECTURE.md) and [stack](codebase/STACK.md).
- Existing Grok-specific surfaces include authentication, inference, settings, feedback, telemetry, and distribution. See [integrations](codebase/INTEGRATIONS.md) for the brownfield baseline.
- The [official Copilot SDK](https://github.com/microsoft/copilot-sdk) documents a Rust SDK and subscription-backed access through the Copilot agent runtime. A supported subscription-backed path for the existing agent loop is not established and must be verified before relying on it.

## Constraints

- **Grok Build parity (guiding principle):** `cb` must look and function like Grok Build — same full-screen TUI, layout, commands, and workflows — with only the backend swapped to GitHub Copilot (plus Monokai theme and Copilot branding). Every Grok feature is kept working via a Copilot equivalent where one exists; hiding a feature is a last resort and must be recorded here.
- **Authentication and billing:** Use the user's existing GitHub Copilot subscription via documented, supported interfaces; honor account and service policies.
- **Privacy:** No client analytics, crash reports, feedback uploads, trace exports, or other telemetry from the app or its Copilot runtime. Allow only traffic required for authentication and requested Copilot operations. Block release if telemetry cannot be disabled and verified.
- **Permissions:** Require explicit approval before applying a local edit; a denial must leave the workspace unchanged by the proposed action.
- **Attribution:** Preserve required copyright, license, and third-party notices for reused code. Do not present the app as an official GitHub product.

## Key Decisions

| Decision | Rationale | Outcome |
| --- | --- | --- |
| Ship the personal macOS Rust TUI first | Validate the user's actual coding workflow before adding more interfaces or platforms | Accepted |
| Release v1 on macOS, Linux, and Windows | Install via Homebrew on macOS and provide direct GitHub Releases downloads on Linux and Windows | Accepted |
| Use an original icon if official logo use is not authorized | Remove Grok branding without implying official endorsement | Accepted fallback |
| Prefer the existing Rust loop only when supported | Preserve useful local behavior without relying on unsupported subscription access | Feasibility pending |
| Use the official Copilot runtime as fallback | Protect subscription compatibility while retaining the Rust UI and reusable tools where supported | Accepted fallback |
| Make zero client-side telemetry a release gate | Privacy is mandatory, including runtime-owned client telemetry | Accepted |

## Evolution

After each phase transition, update validated and active requirements, record new decisions and exclusions, and check that the product description still matches the implementation. At each milestone, also recheck the core value, scope boundaries, and current project context.

---
*Last updated: 2026-12-10 after initialization*
