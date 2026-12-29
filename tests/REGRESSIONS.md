# Big Beagle regression coverage

The Lua reference is the 0.2.1 distribution tested by `build/legacy/tests/run.py`. Its 26 cases share Lua globals and simulated engine objects. The port tests exercise the Rust collector, history, save and UI code against a mock game ABI. The C++ host test compiles the same MobileOS controls and painter as the mod with a Godot test double. Neither suite runs the ELF inside TNI.

## Case map

| Lua case | Port coverage |
|---|---|
| migration | [persistence](../src/tests/fixture/persistence.rs) checks 96-series replay, legacy rate eviction, live data and replacement |
| identity | Same file checks missing, late and changed identities and save eligibility |
| partial_ports | [worker_cases](../src/tests/fixture/worker_cases.rs) checks rotation across 16 ports, counter resets and missing ports |
| pin_fallback | [UI regressions](../src/ui/regression.rs) check fallback until the selected port appears |
| chart_scale | UI regressions check scale, axes, limits, gaps, 48 bins and styles. [MobileOS](mobileos.cpp) checks the scaled layer |
| network_order | UI regressions check network defaults and mutually exclusive traversal and bandwidth charts |
| server_order | UI regressions check ranking, tie order and changes to installed programs |
| chart_order | UI regressions check stable paired directions, new metrics and pinned comparisons |
| device_header | [dashboard](../src/tests/fixture/dashboard.rs) covers floor, warranty, faults, media grades, costs and stale clipboard targets |
| dashboard | Dashboard, UI regressions, worker cases and MobileOS cover rolling windows, grouping, sorting, filter totals, navigation, readings, queued work, layout, fonts, hover, scroll, opening and remount |
| port_rates | Worker cases check per-minute deltas, same-minute changes, reboots and fast sweeps |
| sampling | Worker cases and [fixture](../src/tests/fixture.rs) check inventory failure, offline controllers, timers, duplicate jobs, pause, fleet load, lag and recovery |
| idle | Worker cases check paused reads, idle wakeups and stalled timestamps. Fixture checks timer skips and idle encoding |
| budget | Worker cases check saved preferences, missing budget, wall-time limits and empty-world retries |
| midnight | Worker cases check both day/time update orders, selection, pin and retention boundaries |
| disappearing_device | Dashboard checks loss of the selected target and late Metrics and Back events |
| firewalls | Persistence checks filters, restoration and detail values |
| program_visibility | UI regressions check hiding and restoring releases |
| finalizers | MobileOS checks 180 stale and 180 live roots/tiles, old callbacks and late hover after exit |
| recovery | Persistence checks interrupted replay, paused saves and repeated import. MobileOS checks stale world exits |
| missing_history | Persistence checks unmatched records across 7,200 ticks, rescan count and later attachment |
| startup | Persistence checks empty-world clock rewind and original bytes during replay. UI regressions and MobileOS check Scan availability |
| persistence | Persistence and [interop](compat.py) cover settings, full fleet and Lua v3 import/export. BBH6 has separate native round trips |
| codec | Persistence, [codec tests](../src/tests.rs) and interop cover tokens, flags, malformed inputs, bounds and binary versions |
| retention | Persistence and dashboard cover chart and fleet expiration, including the longer BBH6 windows |
| save_limits | Persistence and codec tests cover replay, per-device and identity limits, overflow and late identity |

[Package tests](test_package.py) verify exact archive membership and binary and license contents, manifest, ELF target, profiler separation and retired identifiers. [Release note tests](test_release_notes.py) run unchanged against the same helper as the Lua project.

## Limits of the comparison

- The Lua suite can force coroutine cutoffs, count garbage collections and inspect Lua table identity. Rust has no equivalent GC or Lua stack. A forced interruption inside Rust is **not** covered by the partial-replay test. The C++ bridge suspends collection if it detects an unfinished Rust call. Resuming a half-mutated Rust state would be unsafe.
- The worker uses a time budget and background detail jobs. Tests check readings, queue bounds, freshness and backoff behavior instead of Lua stride counters, separate inspection queues or exact calls to Lua's clock. The native frame clock and actual sandbox latency still need in-game testing.
- The host checks emitted text, drawing commands, layout properties and interaction state. Real fonts, clipped text, mouse hit testing, frame timing, sandbox interruption and rendering quality need TNI.
- BBH6 keeps 576 chart slots and 4,032 fleet slots. The v3 compatibility build keeps 288 and 2,016. The midnight test checks expiration according to each build's actual retention.

## Sampling trace

On the Lua case's timeline, 107 targets receive 200 warmup callbacks followed by 1,200 callbacks, advancing one game minute every four callbacks. The minimum count over targets and both bandwidth and traversal charts was **60/60** at 1,500 reads/s with 200 ms callbacks. The Lua threshold is 59. Two extra runs compressed those same callbacks into 60 Hz. The minima were **51/60** at 4,000 and **59/60** at 6,000. The 4,000 result is diagnostic. It would miss the original threshold under that faster workload. These are synthetic counts, not frame-rate measurements.

## Reproduce

Follow the [build instructions](../README.md#build-and-test) and run `bash tests/check.sh` from the repository root. The suite builds the Lua reference from the pinned 0.2.1 commit, tests the old BBH4 and BBH5 writers against the BBH6 reader, and checks both release and profiler packages.
