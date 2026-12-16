# The human viewer

Status, 2026-12-14:
- **Implemented and contract-tested** against a synthetic frame source: the
  viewer's own behaviour in the Rust client (`syndeo-runtime-client`,
  `viewer.rs`).
- **Not tested with any browser.** None is permitted (ADR 0005).
- **No user interface yet.** The Swift client (`clients/swift`) has the
  streams and input this is built on, but not yet this behaviour; it and a
  person-facing view are next. The Kotlin client is not started.

## What it is

A viewer is how a person sees a session and acts in it: live frames, the
control state, takeover, private mode and input. It uses the person's own
credential, a human actor token with `media:view`, and the API every client
uses:
- frames and control changes arrive by server-sent events;
- input and control are ordinary requests.

Nothing here is a separate protocol.

## Its rules

These are what the Swift and Kotlin clients must match.

| Rule | How |
|---|---|
| Its own credential, nothing else | The stream ticket is bound to the credential that asked for it. A forged token, a token for other sessions, an agent without `media:view` and another tenant's application are all refused, and the viewer stops rather than retrying |
| Latest frame only | A slow viewer gets fewer frames, never a queue |
| Reconnects by itself, slower each time | A dropped connection, or a refusal that passes with time (`rate_limited`, `resource_exhausted`, `session_unavailable`, anything `retry: safe`), is retried after a wait that doubles from 250 ms to 8 s, randomised over its upper half. `Retry-After` is honoured |
| Stops for good | when the session ends, or the runtime refuses the credential (`unauthenticated`, `forbidden`, `not_found`, `observation_revoked`), or the person closes it |
| Never takes control by itself | If the person's last connection drops while they hold control, the runtime leaves control with nobody (`disconnected`). Agents and the application cannot take it meanwhile. The viewer reconnects and shows that state; the person resumes with `transfer_control{reconnect}`. Closing the viewer while holding control has the same effect |
| Input aimed, fenced and in order | Input carries the control epoch the person last saw and the latest frame's viewport revision, so input aimed before a takeover or a resize is refused, not misapplied. Input is sent one request at a time. If another viewer with the same credential numbered further, the runtime refuses before any effect and says the last number it saw, and the viewer sends once more, numbered after it |
| The newest control state wins | A control view with an older epoch never replaces a newer one, whether it came from the stream or from the person's own control call |
| Private mode | The runtime ends agents' and the application's streams at once, and refuses them until the person allows observation again. Leaving private mode does not allow it. The person, and other people the application has given a viewing token for the session, keep seeing |

## The synthetic frame source

With `--engine mock`, frames are test cards (`syndeo-runtime`,
`synthetic.rs`):
- 640 by 400 PNG;
- labelled across the top, in large letters, `SYNTHETIC FRAME - NO
  BROWSER`;
- marked with the last pointer position the engine received.

They never show typed text. They are encoded with miniz_oxide (without its
`simd` feature) and crc32fast, both already in the lock. A card was read
back by macOS's own image decoder (`sips`) as well as by the tests' reader.

## What the tests establish

`crates/syndeo-runtime/tests/viewer.rs`, against the runtime process over
TLS:

| Test | Shows |
|---|---|
| `a_person_sees_labelled_synthetic_frames_with_their_own_credential_only` | frames reach the person, carry the label, and keep coming; four kinds of wrong credential get no stream and no frame, and their viewers stop |
| `the_persons_input_reaches_the_engine_and_shows_in_the_next_frame` | a click shows at its position in later frames; two viewers with one credential keep their input in order; a stale viewport is refused |
| `a_person_takes_over_from_the_agent_and_the_agent_is_fenced` | the person holds control at a new epoch; the agent is refused at the old epoch (`stale_epoch`) and the new (`not_controller`); the agent's own view shows the change |
| `in_private_mode_the_person_keeps_viewing_and_the_agent_and_application_see_nothing` | the agent's and the application's viewers stop with `observation_revoked` and receive no further frame; the person keeps seeing and clicking; text typed in private mode is not in the audit log; leaving private mode does not restore the agent's view, allowing observation does |
| `a_dropped_connection_leaves_control_with_nobody_until_the_person_resumes` | through a relay that cuts every connection and refuses new ones for a while: the viewer retries, the runtime goes to `disconnected` with private mode held, the agent and the application cannot take control, the viewer comes back but does not resume, input is refused, and the person resumes and clicks |
| `a_viewer_stops_when_its_token_is_revoked_or_its_session_is_deleted` | revocation and deletion stop the viewer; closing it while holding control leaves control with nobody |

Unit tests cover the retry waits, the refusal classes, and the rule that an
older control view never replaces a newer one.

## What they do not establish

- Anything about a browser: page rendering, frame rates or latency of a
  real engine, input reaching real pages, viewport changes (the mock's
  viewport never changes, so the viewport fence is tested only by refusal).
- Touch, IME and wheel input through a viewer.
- A person-facing interface.
- Behaviour over real networks, beyond the relay's cut connections.
