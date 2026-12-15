# Deploying the browser runtime

> **Status: not deployable as a browser runtime.** No browser backend is
> permitted yet (ADR 0005), so the only engine this build serves is the
> deterministic mock, which is not a browser. What is described here is the
> part that is engine-independent: credentials, listener, state and
> operation. It has run only as the contract-test harness runs it. Do not
> treat this as production guidance until a backend is permitted, its tests
> have passed, and a deployment has been rehearsed on the target
> infrastructure.

## 1. Host prerequisites (Linux, x86-64 or ARM64)

| Need | Why | Verified? |
|---|---|---|
| A permitted browser engine, and what its sandbox needs | the engine | **none yet** (ADR 0005). The candidates' sandboxes need unprivileged user namespaces, which Ubuntu 23.10+ restricts through AppArmor; whatever is needed must be provided without disabling the sandbox |
| A TLS certificate and key for the listener (PEM) | the runtime refuses a non-loopback listen without TLS | TLS path contract-tested with a self-signed cert |
| A state directory on local disk, owned by the service user, mode 0700 | sessions, profiles, audit | contract-tested (modes) |

**Containers.** Browser sandboxes need namespaces. Never run a browser with
its sandbox disabled, and never use a privileged container to make one
work. **Unverified:** no container run has been done (R-06).

## 2. Provision an application credential (the operator's act)

```sh
syndeo-runtime provision-app --apps /etc/syndeo/apps.json \
  --app app_intake --tenant ten_example \
  --scope sessions:read --scope sessions:write --scope browser:navigate \
  --scope browser:observe --scope browser:interact --scope media:view \
  --scope control --scope actors:write --scope runtime:read
```

- This prints the token once. The file stores only its SHA-256 and is
  written 0600, atomically and durably.
- This **is** the server's unattended authorization: a deliberate act by
  an operator. Nothing else grants access.
- Deliver the token to the application through your secret manager.
- *Contract-tested* (the test harness provisions exactly this way).

## 3. Run

```sh
syndeo-runtime serve \
  --listen 0.0.0.0:8443 \
  --tls-cert /etc/syndeo/tls/cert.pem --tls-key /etc/syndeo/tls/key.pem \
  --state-dir /var/lib/syndeo-runtime \
  --apps /etc/syndeo/apps.json \
  --engine mock \
  --max-sessions 16
```

- `--engine` is required. Today its only value is `mock`, for SDK and
  integration testing; the runtime logs a warning that no browser runs.
- `--allow-private ADDR:PORT` (repeatable) lets sessions reach one specific
  private socket address. Use it only for a service the tenant is entitled
  to. Every other private, loopback, link-local, CGNAT and metadata address
  is refused.
- `--max-connections N` caps the API's open connections. Past it, a new
  connection is closed before TLS. The default is half the process's
  open-file limit, so that connections cannot take every descriptor the
  runtime needs for its state and engines. It has not been measured under
  load.
- `--header-timeout-s S` (default 30, hyper's own default) closes a
  connection that has not sent a whole request head in that time,
  including one idle between requests.
- `SIGTERM` stops all engines and exits.
- On the next start, every session comes back `closed`, with control
  `paused`. Nothing resumes by itself. Actor tokens must be issued again.
  Deletions that were cut short are finished.
- `--ready-file PATH` writes the bound address once it is listening, for
  supervisors and tests.

### An illustrative systemd unit (not executed)

```ini
[Service]
User=syndeo
ExecStart=/usr/local/bin/syndeo-runtime serve --listen 0.0.0.0:8443 \
  --tls-cert /etc/syndeo/tls/cert.pem --tls-key /etc/syndeo/tls/key.pem \
  --state-dir /var/lib/syndeo-runtime --apps /etc/syndeo/apps.json --engine mock
StateDirectory=syndeo-runtime
StateDirectoryMode=0700
NoNewPrivileges=yes
ProtectSystem=strict
ReadWritePaths=/var/lib/syndeo-runtime
PrivateTmp=yes
Restart=on-failure
```

Whether `NoNewPrivileges` and the other hardening settings suit a real
engine's sandbox is decided per backend.

## 4. Operate

| Task | How | Verified? |
|---|---|---|
| Health | `GET /v1/health`, unauthenticated, no tenant data | contract |
| Per-session memory and CPU | `get_resource_usage` (PSS, RSS, CPU from `/proc`, over the session's process group, recorded in `sessions/<id>/engine.pgid`) | requirement written, blocked |
| Audit | `state/audit.jsonl`, JSON lines, 0600; retention 30 days, applied at start and hourly | unit |
| Revoke an agent | `DELETE /v1/actors/{actor}/tokens` by the application | contract |
| Delete a session and its data | `DELETE /v1/sessions/{id}`, returns what was removed | contract |
| Engine security updates | rebuild the image or package on every security release of the chosen engine, then restart. Sessions come back closed and paused; persistent profiles are kept | operational duty, once an engine exists |
| Data residency | run the host, the state directory and the logs in the required region. The runtime's code makes no outbound calls of its own; the engine must not either (ADR 0004) | not demonstrated: a code property, no capture of a deployed host's traffic; no engine has run |
| Encryption at rest | the runtime does not encrypt profiles or state; put the state directory on an encrypted volume | not established: the runtime does not check it |

## 5. Exposure rules

- **Never expose the engine's control channel.** It is a pipe or the
  runtime's own process, so there is no port to expose; backend settings
  that would open one are refused.
- Put the API behind your load balancer only with TLS passthrough or
  re-encryption. Disable response buffering for
  `/v1/sessions/*/streams/*/events`, which are Server-Sent Events.
- Keep the runtime host free of reachable unprotected private services
  until per-session network namespaces exist (R-03).
