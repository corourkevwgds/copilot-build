# External Integrations

**Analysis Date:** 2026-12-10

## APIs & External Services

**Payment Processing / Email / SMS:**
- No payment, email, or SMS SDK integration is detected in the CLI workspace dependency catalog or the proxy contract crate (`Cargo.toml`, `prod/mc/cli-chat-proxy-types/src/lib.rs`).

**External APIs:**
- **Grok inference and CLI chat proxy:** The sampler uses HTTPS and streaming responses. Endpoint resolution covers the proxy, xAI API, and model discovery; use `[endpoints]`, `GROK_CLI_CHAT_PROXY_BASE_URL`, `GROK_MODELS_BASE_URL`, or `GROK_MODELS_LIST_URL` as applicable. The proxy `/settings` request uses CLI auth; the explicitly configured custom model catalog requests `XAI_API_KEY` rather than the signed-in token (`crates/codegen/xai-grok-sampler/src/client.rs`, `crates/codegen/xai-grok-config/src/endpoints.rs`, `crates/codegen/xai-grok-cloud-config/src/settings_fetch.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/11-custom-models.md`).
- **Custom model providers:** `[model.<name>]` chooses OpenAI-compatible Chat Completions or Responses, or Anthropic-compatible Messages. Use `env_key` for model credentials and `env_http_headers` for provider-specific authentication headers. A compatible endpoint may be remote or local (`crates/codegen/xai-grok-pager/docs/user-guide/11-custom-models.md`, `crates/codegen/xai-grok-sampler/src/client.rs`).
- **Managed configuration and feedback:** The cloud-config client fetches remote settings and processes managed policy. Feedback resolves a separate configurable endpoint and supports assembling diagnostic archives for submission (`crates/codegen/xai-grok-cloud-config/src/managed_config/supervisor.rs`, `crates/codegen/xai-grok-config/src/endpoints.rs`, `crates/codegen/xai-grok-pager/src/slash/commands/feedback.rs`, `crates/codegen/xai-grok-feedback/src/feedback_archive.rs`).
- **MCP:** `rmcp` connects to local child processes over stdio and to remote servers over HTTP (Streamable HTTP or SSE). Configure servers under `[mcp_servers.<name>]`; remote credentials are per-server via headers, bearer-token configuration, or OAuth (`crates/codegen/xai-grok-mcp/Cargo.toml`, `crates/codegen/xai-grok-mcp/src/servers.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/07-mcp-servers.md`).
- **Editor and automation clients:** `grok agent stdio` exposes ACP over process stdin/stdout, separate from headless output for scripts. The gateway and binary own these client entry points (`crates/codegen/xai-acp-lib/src/gateway.rs`, `crates/codegen/xai-grok-pager-bin/src/main.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/14-headless-mode.md`).
- **Computer Hub:** The SDK multiplexes JSON-RPC over WebSocket, scoped by endpoint and principal, with bearer authentication. Workspace operations use a typed workspace client on the tool harness; the Hub-to-MCP adapter is a separate crate (`crates/common/xai-computer-hub-sdk/src/connection.rs`, `crates/codegen/xai-grok-workspace-client/src/lib.rs`, `crates/common/xai-computer-hub-mcp-adapter/Cargo.toml`).
- **Voice and plugin distribution:** Streaming speech-to-text connects over a bearer-authenticated WebSocket. Plugin marketplaces can obtain catalogs via Git (`crates/codegen/xai-grok-voice/src/stt/streaming.rs`, `crates/codegen/xai-grok-plugin-marketplace/src/git.rs`).

## Data Storage

**Databases:**
- Local bundled SQLite (`rusqlite`) backs session search and dashboard state; session search uses FTS5 for titles and prompts and can include remote results. No external database is required to use these local stores (`crates/codegen/xai-grok-session-search/src/db.rs`, `crates/codegen/xai-grok-dashboard-store/Cargo.toml`, `crates/codegen/xai-grok-pager/docs/user-guide/17-sessions.md`).

**File Storage:**
- Sessions live under `~/.grok/sessions/<encoded-cwd>/<session-id>/` by default. `updates.jsonl` is the authoritative event stream; `summary.json` holds metadata and `chat_history.jsonl` records model-facing messages (`crates/codegen/xai-grok-pager/docs/user-guide/17-sessions.md`).
- Trace upload is separate from the local session store; endpoint and optional bucket/region are configurable (`crates/codegen/xai-grok-config/src/endpoints.rs`).

**Caching:**
- Settings use a CLI-side cache scoped to the endpoint, account and client identity; no separate cache server is required for this path (`crates/codegen/xai-grok-cloud-config/src/settings_endpoint.rs`, `crates/codegen/xai-grok-cloud-config/src/settings_cache.rs`).

## Authentication & Identity

**Auth Provider:**
- Default sign-in is Grok browser OAuth2. Headless users can use device-code sign-in. The login manager refreshes credentials; use a per-model key when configured, otherwise the active session, then the global `XAI_API_KEY` fallback for normal model requests (`crates/codegen/xai-grok-login/src/manager.rs`, `crates/codegen/xai-grok-login/src/device_code.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/02-authentication.md`).
- CLI session credentials are stored in `~/.grok/auth.json` by default, and MCP OAuth tokens in a separate per-user file. The authentication guide documents owner-only permissions on Unix; treat both files and any relocated `GROK_HOME` as sensitive (`crates/codegen/xai-grok-login/src/storage.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/02-authentication.md`).

**OAuth Integrations:**
- Enterprise OIDC uses a customer IdP public client configured with `GROK_OIDC_ISSUER` and `GROK_OIDC_CLIENT_ID` or `[grok_com_config.oidc]`. An external auth helper configured via `GROK_AUTH_PROVIDER_COMMAND` takes precedence over OIDC, then default Grok login. MCP OAuth is separate from CLI login (`crates/codegen/xai-grok-login/src/oidc/login.rs`, `crates/codegen/xai-grok-login/src/external_auth.rs`, `crates/codegen/xai-grok-mcp/src/oauth.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/02-authentication.md`).

## Monitoring & Observability

**Error Tracking:**
- Client errors are represented among product telemetry events; no separate hosted error tracker is evident in the CLI dependencies (`crates/codegen/xai-grok-telemetry/src/events/errors.rs`, `Cargo.toml`).

**Analytics:**
- Product analytics routes CLI events and optionally Mixpanel through `xai-grok-telemetry`, controlled separately from customer OTLP export (`crates/codegen/xai-grok-telemetry/src/client.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/24-monitoring-usage.md`).
- Customer-controlled OpenTelemetry export requires `GROK_EXTERNAL_OTEL` or corresponding config plus enabled signals and a collector. The OTLP exporter supports standard `OTEL_*` settings and optional private CA/mTLS configuration (`crates/codegen/xai-grok-otel/src/otlp.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/24-monitoring-usage.md`).

**Logs:**
- Set `GROK_LOG_FILE` for a local TUI log and `RUST_LOG` for filtering. This is separate from telemetry upload (`crates/codegen/xai-grok-pager/docs/user-guide/02-authentication.md`).

## CI/CD & Deployment

**Hosting:**
- Native user-machine distribution uses published `x.ai` installer entry points or platform npm packages. The client includes release checking and updater logic (`README.md`, `crates/codegen/xai-grok-pager/npm/grok/package.json`, `crates/codegen/xai-grok-update/src/auto_update.rs`).

**CI Pipeline:**
- No checked-in workflow is detected under `.github/workflows/`. `README.md` documents per-crate Cargo checks/tests, and `SOURCE_REV` identifies the upstream monorepo snapshot; public-tree evidence does not establish the release pipeline or its secret management.

## Environment Configuration

**Development:**
- No global credential is mandatory for a source build. For live inference, sign in or provide `XAI_API_KEY` as appropriate. Use `GROK_HOME` to isolate local state and `GROK_CONFIG` / `GROK_CONFIG_PATH` for config overlays. Pager integration tests can use Wiremock instead of live endpoints (`README.md`, `crates/codegen/xai-grok-pager/docs/user-guide/05-configuration.md`, `crates/codegen/xai-grok-pager/docs/user-guide/02-authentication.md`, `crates/codegen/xai-grok-pager/Cargo.toml`).

**Staging:**
- No standalone staging deployment is defined in the public workspace. Use the configurable endpoint mechanism for an alternate proxy or model backend; do not assume production session auth is valid for it (`crates/codegen/xai-grok-config/src/endpoints.rs`, `crates/codegen/xai-grok-pager/docs/user-guide/11-custom-models.md`).

**Production:**
- End-user login state stays local. For enterprise deployments, use managed config and requirements to set policy, with credentials supplied by sign-in, an auth helper, or environment-backed model settings. Hosted backend redundancy and secret provisioning are not visible in the client configuration (`crates/codegen/xai-grok-pager/docs/user-guide/02-authentication.md`, `crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md`, `prod/mc/cli-chat-proxy-types/src/lib.rs`).

## Webhooks & Callbacks

**Incoming:**
- No public inbound webhook integration is detected. The tool RPC schema defines `GrokToolsCallbackService` for notifications and subagent requests; these are runtime callbacks over gRPC, not public webhooks (`crates/codegen/xai-grok-tools-api/proto/grok-tools.proto`).

**Outgoing:**
- No outbound webhook integration is detected. User-defined lifecycle hooks are local command integrations configured through the hooks subsystem, distinct from hosted callbacks (`crates/codegen/xai-grok-hooks/Cargo.toml`, `crates/codegen/xai-grok-pager/docs/user-guide/10-hooks.md`).

---

*Integration audit: 2026-12-10*  
*Update when adding/removing external services*
