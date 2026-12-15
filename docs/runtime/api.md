# Syndeo runtime API, version 1

Status: **implemented in the contract crate, the server and the mock provider; no real browser backend is permitted yet (ADR 0005).** See the acceptance ledger for what has been executed.

## Conventions

- Transport: HTTPS (HTTP/1.1; the server offers no HTTP/2), JSON bodies. Every path starts with `/v1/`. A breaking change gets `/v2/`; additions inside v1 bump the minor version reported by `capabilities`.
- Authentication: `Authorization: Bearer <token>` (RFC 6750). Tokens are opaque; the server stores only their SHA-256 and resolves tenant, application, actor kind, actor id, scopes, session restriction and expiry from its own records. A request body or header never names a tenant.
- Every response that concerns a session carries `Syndeo-Control-Epoch`.
- Input-bearing requests carry the `epoch` the caller acted on, in the body.
- Consequential requests carry `Idempotency-Key: <8-128 of A-Z a-z 0-9 . _ : ->`. The key is bound to the authenticated principal, the session and the SHA-256 of the operation name and canonical body.
- Requests may carry `Syndeo-Timeout-Ms` up to the operation's maximum.
- Errors are `{"code", "message", "retry", "detail"}`; codes and retry rules are in [errors](#errors).
- Request bodies refuse unknown fields.

## Operations

The table is generated from `crates/syndeo-runtime-core/src/ops.rs`; a test fails when they differ (`SYNDEO_BLESS=1 cargo test -p syndeo-runtime-core` rewrites it).

Columns: **Authority** — `owner`: the caller's tenant owns the session (metadata only); `observe`: page content leaves the runtime, refused for agents and applications in private mode and withheld if control changed while it ran; `input`: the caller must hold control at the epoch it sends, checked at admission and again before each engine dispatch; `control`: a transition of the control state machine. **If no answer arrives** — `safe`: send again; `same_key`: send again with the same idempotency key only; `check_state`: read the session first.

<!-- operations:begin (generated from crates/syndeo-runtime-core/src/ops.rs) -->
| Operation | Method and path | Callers | Scope | Authority | Idempotency key | Timeout (default/max) | Cancellation | If no answer arrives | Audit | Capability |
|---|---|---|---|---|---|---|---|---|---|---|
| `capabilities` | `GET /v1/capabilities` | application, agent, human | runtime:read | none | no | 2000/60000 ms | anytime | safe | none | — |
| `create_session` | `POST /v1/sessions` | application | sessions:write | none | required | 30000/60000 ms | atomic | same_key | lifecycle | — |
| `get_session` | `GET /v1/sessions/{session}` | application, agent, human | sessions:read | owner | no | 2000/60000 ms | anytime | safe | access | — |
| `list_sessions` | `GET /v1/sessions` | application | sessions:read | none | no | 5000/60000 ms | anytime | safe | access | — |
| `open_session` | `POST /v1/sessions/{session}/open` | application | sessions:write | owner | optional | 30000/60000 ms | atomic | check_state | lifecycle | — |
| `suspend_session` | `POST /v1/sessions/{session}/suspend` | application | sessions:write | owner | optional | 30000/60000 ms | atomic | check_state | lifecycle | suspension |
| `resume_session` | `POST /v1/sessions/{session}/resume` | application | sessions:write | owner | optional | 30000/60000 ms | atomic | check_state | lifecycle | suspension |
| `restore_session` | `POST /v1/sessions/{session}/restore` | application | sessions:write | owner | optional | 60000/60000 ms | atomic | check_state | lifecycle | restore |
| `close_session` | `POST /v1/sessions/{session}/close` | application | sessions:write | owner | optional | 30000/60000 ms | atomic | check_state | lifecycle | — |
| `delete_session` | `DELETE /v1/sessions/{session}` | application | sessions:write | owner | optional | 60000/60000 ms | atomic | check_state | lifecycle | — |
| `complete_session` | `POST /v1/sessions/{session}/complete` | application | sessions:write | control | optional | 5000/60000 ms | atomic | check_state | transition | — |
| `navigate` | `POST /v1/sessions/{session}/navigate` | agent, human | browser:navigate | input | required | 30000/60000 ms | until_dispatch | same_key | action | — |
| `go_back` | `POST /v1/sessions/{session}/back` | agent, human | browser:navigate | input | required | 30000/60000 ms | until_dispatch | same_key | action | — |
| `go_forward` | `POST /v1/sessions/{session}/forward` | agent, human | browser:navigate | input | required | 30000/60000 ms | until_dispatch | same_key | action | — |
| `reload` | `POST /v1/sessions/{session}/reload` | agent, human | browser:navigate | input | required | 30000/60000 ms | until_dispatch | same_key | action | — |
| `list_tabs` | `GET /v1/sessions/{session}/tabs` | application, agent, human | browser:observe | observe | no | 5000/60000 ms | anytime | safe | access | tabs |
| `create_tab` | `POST /v1/sessions/{session}/tabs` | agent, human | browser:navigate | input | required | 30000/60000 ms | until_dispatch | same_key | action | tabs |
| `switch_tab` | `POST /v1/sessions/{session}/tabs/{tab}/activate` | agent, human | browser:navigate | input | optional | 5000/60000 ms | until_dispatch | same_key | action | tabs |
| `close_tab` | `DELETE /v1/sessions/{session}/tabs/{tab}` | agent, human | browser:navigate | input | required | 10000/60000 ms | until_dispatch | same_key | action | tabs |
| `get_current_origin` | `GET /v1/sessions/{session}/origin` | application, agent, human | browser:observe | observe | no | 2000/60000 ms | anytime | safe | access | — |
| `observe_page` | `POST /v1/sessions/{session}/observe` | application, agent, human | browser:observe | observe | no | 10000/60000 ms | anytime | safe | access | — |
| `get_accessibility_tree` | `GET /v1/sessions/{session}/accessibility` | application, agent, human | browser:observe | observe | no | 10000/60000 ms | anytime | safe | access | accessibility_tree |
| `get_document_structure` | `GET /v1/sessions/{session}/document` | application, agent, human | browser:observe | observe | no | 10000/60000 ms | anytime | safe | access | document_structure |
| `inspect_elements` | `POST /v1/sessions/{session}/elements/inspect` | application, agent, human | browser:observe | observe | no | 10000/60000 ms | anytime | safe | access | — |
| `inspect_fields` | `GET /v1/sessions/{session}/fields` | application, agent, human | browser:observe | observe | no | 10000/60000 ms | anytime | safe | access | field_readback |
| `get_visible_text` | `GET /v1/sessions/{session}/text` | application, agent, human | browser:observe | observe | no | 10000/60000 ms | anytime | safe | access | — |
| `capture_view` | `POST /v1/sessions/{session}/capture` | application, agent, human | browser:observe | observe | no | 10000/60000 ms | anytime | safe | access | capture_view |
| `get_page_state` | `GET /v1/sessions/{session}/state` | application, agent, human | browser:observe | observe | no | 5000/60000 ms | anytime | safe | access | — |
| `click` | `POST /v1/sessions/{session}/click` | agent, human | browser:interact | input | required | 10000/60000 ms | until_dispatch | same_key | action | pointer_input |
| `focus` | `POST /v1/sessions/{session}/focus` | agent, human | browser:interact | input | optional | 5000/60000 ms | until_dispatch | same_key | action | — |
| `type` | `POST /v1/sessions/{session}/type` | agent, human | browser:interact | input | required | 30000/60000 ms | between_steps | same_key | action | keyboard_input |
| `select` | `POST /v1/sessions/{session}/select` | agent, human | browser:interact | input | required | 10000/60000 ms | until_dispatch | same_key | action | — |
| `scroll` | `POST /v1/sessions/{session}/scroll` | agent, human | browser:interact | input | optional | 10000/60000 ms | between_steps | same_key | action | pointer_input |
| `check` | `POST /v1/sessions/{session}/check` | agent, human | browser:interact | input | required | 10000/60000 ms | until_dispatch | same_key | action | pointer_input |
| `uncheck` | `POST /v1/sessions/{session}/uncheck` | agent, human | browser:interact | input | required | 10000/60000 ms | until_dispatch | same_key | action | pointer_input |
| `upload_file` | `POST /v1/sessions/{session}/upload` | agent, human | browser:interact | input | required | 60000/60000 ms | until_dispatch | same_key | action | file_upload |
| `read_field` | `POST /v1/sessions/{session}/fields/read` | application, agent, human | browser:observe | observe | no | 5000/60000 ms | anytime | safe | access | field_readback |
| `verify_field` | `POST /v1/sessions/{session}/fields/verify` | application, agent, human | browser:observe | observe | no | 5000/60000 ms | anytime | safe | access | field_readback |
| `wait_for_condition` | `POST /v1/sessions/{session}/wait` | application, agent, human | browser:observe | observe | no | 30000/60000 ms | anytime | safe | access | — |
| `start_stream` | `POST /v1/sessions/{session}/streams` | application, agent, human | media:view | observe | no | 10000/60000 ms | anytime | safe | access | streaming |
| `stop_stream` | `DELETE /v1/sessions/{session}/streams/{stream}` | application, agent, human | media:view | owner | no | 5000/60000 ms | anytime | safe | access | streaming |
| `stream_events` | `GET /v1/sessions/{session}/streams/{stream}/events` | application, agent, human | media:view | observe | no | 3600000/3600000 ms | anytime | safe | access | streaming |
| `request_control` | `POST /v1/sessions/{session}/control/request` | agent, human | control | control | no | 5000/60000 ms | atomic | check_state | transition | — |
| `transfer_control` | `POST /v1/sessions/{session}/control/transfer` | application, agent, human | control | control | no | 5000/60000 ms | atomic | check_state | transition | — |
| `release_control` | `POST /v1/sessions/{session}/control/release` | agent, human | control | control | no | 5000/60000 ms | atomic | check_state | transition | — |
| `pause_execution` | `POST /v1/sessions/{session}/control/pause` | application, agent | control | control | no | 5000/60000 ms | atomic | check_state | transition | — |
| `resume_execution` | `POST /v1/sessions/{session}/control/resume` | application | control | control | no | 5000/60000 ms | atomic | check_state | transition | — |
| `enter_private_mode` | `POST /v1/sessions/{session}/control/private` | human | control | control | no | 5000/60000 ms | atomic | check_state | transition | private_mode |
| `exit_private_mode` | `DELETE /v1/sessions/{session}/control/private` | human | control | control | no | 5000/60000 ms | atomic | check_state | transition | private_mode |
| `allow_agent_observation` | `POST /v1/sessions/{session}/control/observation` | human | control | control | no | 5000/60000 ms | atomic | check_state | transition | private_mode |
| `send_pointer_input` | `POST /v1/sessions/{session}/input/pointer` | agent, human | browser:interact | input | optional | 2000/60000 ms | until_dispatch | same_key | none | pointer_input |
| `send_keyboard_input` | `POST /v1/sessions/{session}/input/keyboard` | agent, human | browser:interact | input | optional | 2000/60000 ms | between_steps | same_key | none | keyboard_input |
| `send_touch_input` | `POST /v1/sessions/{session}/input/touch` | agent, human | browser:interact | input | optional | 2000/60000 ms | until_dispatch | same_key | none | touch_input |
| `get_health` | `GET /v1/health` | application, agent, human | — | none | no | 1000/60000 ms | anytime | safe | none | — |
| `get_resource_usage` | `GET /v1/runtime/resources` | application | runtime:read | none | no | 5000/60000 ms | anytime | safe | none | resource_accounting |
| `get_session_status` | `GET /v1/sessions/{session}/status` | application, agent, human | sessions:read | owner | no | 2000/60000 ms | anytime | safe | none | — |
| `get_runtime_version` | `GET /v1/runtime/version` | application, agent, human | runtime:read | none | no | 1000/60000 ms | anytime | safe | none | — |
| `get_supported_capabilities` | `GET /v1/runtime/capabilities` | application, agent, human | runtime:read | none | no | 1000/60000 ms | anytime | safe | none | — |
| `issue_actor_token` | `POST /v1/actors/tokens` | application | actors:write | none | no | 5000/60000 ms | anytime | safe | lifecycle | — |
| `revoke_actor` | `DELETE /v1/actors/{actor}/tokens` | application | actors:write | none | no | 5000/60000 ms | atomic | check_state | lifecycle | — |
<!-- operations:end -->

## Errors

`retry`: `safe` — nothing happened, send again; `after_change` — the same request fails until something changes (new epoch, new element reference, backoff); `never` — the request is wrong or retrying could act twice; `reconcile` — the effect may have happened: observe before deciding.

<!-- errors:begin (generated from crates/syndeo-runtime-core/src/error.rs) -->
| Code | HTTP | Retry |
|---|---|---|
| `invalid_request` | 400 | never |
| `unauthenticated` | 401 | never |
| `forbidden` | 403 | never |
| `not_found` | 404 | never |
| `control_conflict` | 409 | after_change |
| `stale_epoch` | 409 | after_change |
| `not_controller` | 409 | after_change |
| `observation_revoked` | 403 | after_change |
| `stale_element_reference` | 400 | after_change |
| `stale_viewport` | 409 | after_change |
| `element_not_found` | 404 | after_change |
| `idempotency_key_required` | 400 | never |
| `idempotency_key_reused` | 409 | never |
| `operation_in_progress` | 409 | safe |
| `outcome_unknown` | 500 | reconcile |
| `unsupported_capability` | 501 | never |
| `timeout` | 504 | reconcile |
| `cancelled` | 500 | reconcile |
| `resource_exhausted` | 503 | after_change |
| `rate_limited` | 429 | after_change |
| `session_unavailable` | 503 | after_change |
| `state_not_durable` | 503 | safe |
| `request_timeout` | 408 | safe |
| `destination_refused` | 403 | never |
| `action_failed` | 422 | after_change |
| `internal` | 500 | safe |
<!-- errors:end -->
