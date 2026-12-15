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
- `--body-timeout-s S` (default 20) and `--body-min-rate B` (default 500):
  a request body must start within S seconds and earns a second for every
  B bytes received, Apache httpd's mod_reqtimeout default
  (`body=20,MinRate=500`). A body that falls behind is answered 408
  `request_timeout`; nothing is executed, and the connection closes.
- `--max-sessions-per-tenant N` is the quota of a tenant that has none of
  its own. By default, `--max-sessions` is shared evenly among the tenants
  in the applications file, rounded up. `syndeo-runtime set-tenant-quota
  --apps FILE --tenant T --max-sessions N` gives one tenant its own quota,
  which wins; the server reads it when it starts. Lowering a quota closes
  no session; it refuses the next.
- `--max-in-flight-per-credential N` (default twice `--max-sessions`),
  `--credential-rate R` (default 50 a second) and `--credential-burst B`
  (default 100) hold each credential, application or actor token, to N
  requests in flight, counted while their bodies arrive, and a token-bucket
  rate. Past either, 429 `rate_limited` with `Retry-After`. These numbers
  are provisional: no engine runs, so no agent's request pattern has been
  measured to size them.
- `--egress-connections N` caps the connections each session's egress
  proxy holds at once. By default it is an eighth of the open-file limit
  shared among `--max-sessions`, at most 256. Below 32 the runtime warns at
  start: raise the service's open-file limit (`LimitNOFILE`) or lower
  `--max-sessions`. The cap is provisional, not yet measured against pages.
- `--network-isolation namespace` (Linux) gives each session a user
  namespace and a network namespace of its own.
  - Its only device is loopback, and its only listener is the session's
    egress proxy, which connects out from the runtime's namespace.
  - An engine starts its processes inside (`SessionNet::enter`), as the
    runtime's own user, not root.
  - The runtime makes one at start and refuses to start if it cannot.
  - It needs unprivileged user namespaces. On Ubuntu 23.10 and later that
    takes an AppArmor profile granting them to the runtime (below).
  - The default, `none`, is only for the mock, which opens no connections.
    A browser engine must not run without namespaces.
- At start, the soft open-file limit is raised to the hard limit, as Go
  programs do (on macOS, to `kern.maxfilesperproc`). The limit the process
  started with is kept for browsers it will start.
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
# The runtime raises its soft open-file limit to this hard limit at start.
LimitNOFILE=65536
```

Whether `NoNewPrivileges` and the other hardening settings suit a real
engine's sandbox is decided per backend. If the unit sets
`RestrictNamespaces=`, it must allow `user net` for
`--network-isolation namespace`.

### An AppArmor profile for the namespaces (Ubuntu 23.10 and later)

```
abi <abi/4.0>,
include <tunables/global>
profile syndeo-runtime /usr/local/bin/syndeo-runtime flags=(unconfined) {
  userns,
}
```

Load it with `apparmor_parser -r`. It grants user namespaces to this one
program; the system-wide restriction stays as it is. Processes that only
join a namespace, as an engine's do, need no profile. CI loads the same
profile for the runtime binary it builds before the namespace tests. The
profile as written here has not been run as a deployment.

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
  unless sessions run with `--network-isolation namespace` (R-03).
