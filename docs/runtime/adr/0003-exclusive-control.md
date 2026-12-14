# ADR 0003: Exclusive control, the epoch, and private mode

- Status: **Accepted provisionally** (2026-12-13). The state machine is
  implemented and unit-tested, including a 2000-walk random-invariant test
  (`syndeo-runtime-core/src/control.rs`). It is integration-tested through the
  external API against the mock engine (`tests/api_mock.rs`). Against a
  real browser it is written, engine-neutral (`tests/browser.rs`), and
  blocked: no backend is permitted yet (ADR 0005).
- Deciders: implementation engineer; reviewer: the founder's reviewing agent.

## Context

At most one party may drive a session at a time. A person must always be
able to take over. Control returns to an agent only when someone explicitly
grants it. A command issued under an earlier ownership must never land after
the ownership has changed. Private input must be invisible to the agent and
the application. That has to be enforced by the runtime, because the model
can't be trusted to look away.

## Decision

### One state machine, in the core crate, with no I/O

The `Control` type holds the following fields:
- `phase`
- `epoch`
- `holder`
- `disconnected_holder`
- the offer: to whom, and by whom
- `private`
- `agent_observation`
- `human_involved`

Every accepted command produces a `Transition` and increases the epoch by
exactly one. A refused command changes nothing.

The ten phases:
- Agent controlled
- Human intervention requested
- Waiting for human
- Human controlled
- Resume requested
- Paused
- Disconnected
- Completed
- Failed
- Terminated

### Fencing happens in the runtime, at every step

- Each input request carries the `epoch` its sender last saw. `check_input`
  rejects it with `stale_epoch` if the epoch moved, and with
  `not_controller` if the caller is not the holder. The stale check comes
  first, so a late command learns that the world changed.
- The runtime checks the fence again **between dispatch steps**: before
  each keystroke, and before the press and the release of a click. The
  check runs under the session's input lock, against the live state. A
  takeover in the middle of `type` therefore stops typing at the next
  character. The error reports `steps_done`, so the caller knows what
  landed.
- Observations take a ticket (`observation_ticket`). The runtime delivers
  a result only if no transition happened while it was being produced
  (`deliver`). A page read before a takeover can't come back after it.

### Priority and return

- Both of these preempt the agent:
  - a human `TakeControl`;
  - a human acknowledging an intervention request.
- Only the person, or the application, can offer control back
  (`OfferToAgent`). The agent then reads the page, and `AcceptOffer`
  requires **the epoch at which it read**. If anything moved in between,
  the agent must look again.
- The application can `Pause` at any time. That is cancellation: the epoch
  moves, so every in-flight agent operation fails at its next step.

### Nothing resumes by itself

- If the holder's last stream disconnects, the session goes to
  `Disconnected`. It does not pass to the other party.
- After a browser crash, or after a runtime restart and restore, the
  session goes to `Paused`. An explicit `assign_agent` or `TakeControl` is
  needed, and the epoch has moved, so pre-crash commands are stale.
- Idempotency entries still in progress become `outcome_unknown`. They are
  never replayed.

### Private mode

- `EnterPrivate`, or `TakeControl{private:true}`, sets `private` and
  revokes agent and application observation.
- The transition holds the session's `gate` lock for writing while it does
  two things:
  1. it tells every frame producer to stop, and ends the agent's and
     application's streams;
  2. it takes the gate, which means waiting for any frame still being
     sent under the read lock to finish.

  This is the **revocation barrier**. When the person's `enter_private`
  call returns, no frame from before the transition is still in flight to
  them, and none will start.
- `ExitPrivate` does **not** restore the agent's view. The person must
  call `allow_agent_observation`, or offer control back, which implies it.
  The person decides whether the agent may see what they did.
- The person's own API reads of a password field return
  `Redacted{length}`. `verify_field` can confirm a value without echoing it.

### Terminal phases

`Complete`, `Fail` and `Terminate` clear the holder, the disconnected holder
and any offer. Observation revocation persists. `Complete` is refused while
a person holds control or is the disconnected holder, so the person's
session can't be closed out from under them.

## Rejected alternatives

- **Leases with expiry instead of epochs.** Clocks and expiry races make
  "the lease ended just as my command landed" ambiguous. An epoch is exact.
- **Agent-side enforcement ("please don't look").** The model is not a
  security boundary.
- **Dropping frames at the client.** Data that reached the client has
  already leaked.

## Consequences

- Every input operation takes an `epoch`, which clients must track. The
  `Syndeo-Control-Epoch` response header and the `control` stream events
  supply it.
- Private mode stops only what the runtime produces. It does not stop
  what the browser itself sends to websites; that is website behavior, and
  the egress policy governs it (ADR 0004).
