# Runtime benchmarks

**No results, and none possible yet.** The harness exists, compiles and is
engine-neutral. It needs a real browser engine on Linux, and none is
permitted yet (ADR 0005, `../risks.md` R-01). It refuses the mock. No figure
in any runtime document is a measurement until a JSON result is committed
here.

## The harness

`crates/syndeo-runtime/tests/bench.rs`, test `resource_profile`:

```sh
SYNDEO_BROWSER_ENGINE=<a permitted engine> \
SYNDEO_BENCH_OUT=bench.json \
SYNDEO_BENCH_SESSIONS=1,2,4,8 \
SYNDEO_BENCH_HOLD_S=10 \
cargo test -p syndeo-runtime --test bench -- --ignored --nocapture
```

For each session count it starts a fresh runtime, then runs that many
sessions concurrently. Each session:
1. starts an ephemeral session, with the sandbox verified;
2. navigates the synthetic form;
3. types 16 and 18 characters, reads a field back, and captures one
   screenshot;
4. holds a 10 fps live view for `HOLD_S` seconds while counting frames.

Then it samples every session's process group from `/proc`.

## What the JSON records

`schema: syndeo-runtime-bench/1`:
- **host:** architecture, kernel, CPU count and model, total and available
  memory, runner name and image;
- **per run:**
  - session count;
  - engine version, sandboxed;
  - wall time;
  - session start latency: min, p50, p95, max;
  - per-operation latency;
  - frames per second as viewed;
  - PSS per session and in total;
  - host memory available after;
- **per session:** process count, PSS, RSS, CPU ms, profile bytes.

PSS is the figure to size hosts by. It splits shared pages among the
processes that share them, so per-session sums add up to the host's real
use. RSS double-counts shared libraries.

## Results

| Date | Runner | Commit | File |
|---|---|---|---|
| none yet | | | |
