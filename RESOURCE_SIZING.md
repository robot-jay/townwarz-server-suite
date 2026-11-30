# Local Docker resource measurements and Azure sizing inputs

## Bottom line

The current Phase 3 services have a small memory footprint when the world is quiet. **Concurrent user count alone is not a sufficient sizing variable:** firing increased CPU, bandwidth and buffered memory substantially. The economy/control plane also became unhealthy at 50 quiet players while substantial CPU/RAM headroom remained.

Use these results to budget an initial Azure load test, not as a certified production player capacity. In particular, buying additional CPU/RAM alone has not been demonstrated to fix the measured latency/control-plane limits.

## Measurement setup

- Measurement timestamps: **2026-11-08 UTC**.
- Application commit: `2c89900fa0339b7070b842db4e9ce30401a40fb1`.
- Docker Desktop 28.3.2, Linux/x86-64 containers; VM reports **8 logical CPUs and 7.72 GiB memory**.
- Host processor: Intel Core i7-4790K, four physical/eight logical cores. Azure vCPU performance will differ.
- Release-optimized Rust binaries built with the project's Rust 1.85 container toolchain.
- One conductor, one gateway, two cells, PostgreSQL 14.9 and NATS with JetStream enabled; no JetStream streams were used.
- A fresh private database/volume/network was used. The existing `affectionate_shtern` PostgreSQL container was sampled as an idle control and its application data was not modified.
- Each synthetic player was an authenticated Mayor with a distinct account/town. Clients consumed all snapshots, targeted 20 input messages/sec and one JSON ping/sec, and periodically issued a harmless protected-townhall command to measure the economic request path.
- The benchmark gateway used production handlers and real RS256 verification with a preloaded, locally generated public JWKS, equivalent to a warm signing-key cache. External Auth0 traffic, public TLS termination, frontend hosting/rendering and platform/OS/monitoring overhead are outside these numbers.
- No CPU quotas were applied. Memory safeguards were 1 GiB each for PostgreSQL/gateway/cells, 512 MiB for conductor and 128 MiB for NATS. No container hit OOM; these safeguards are not recommended allocations.
- Main points ran for about 45 seconds after warm-up, with approximately two Docker samples/sec. This is preliminary short-duration profiling, not a long soak or confidence-bounded capacity test.

CPU below is CPU time expressed as core/vCPU equivalents: **Docker 100% CPU = one logical CPU**, not the entire eight-CPU VM. Memory is Docker's reported working set, not image size or an instantaneous unsampled RSS peak.

## Measured whole-stack resources

Totals include the six benchmark service containers and exclude the original PostgreSQL control, load generator and Docker/host overhead. Memory totals are sums of per-container means.

| Concurrent players / workload | Mean CPU, core equivalents | Mean working set | Snapshot payload to clients | Outcome |
| --- | ---: | ---: | ---: | --- |
| 0, idle | 0.018 | 71 MiB | — | Baseline |
| 10, stationary/input/heartbeats | 0.269 | 84 MiB | 1.75 MB/s / 14 Mbps | Healthy in this window |
| 25, stationary/input/heartbeats | 0.661 | 93 MiB | 7.98 MB/s / 64 Mbps | Healthy in this window |
| 50, stationary/input/heartbeats | 1.210 | 105 MiB | 27.99 MB/s / 224 Mbps | **Economic/control-plane failure** |
| 25, all rotating and repeatedly firing | 2.845 | 331 MiB | 79.56 MB/s / 636 Mbps | Successful probes, but **poor latency** |
| 25, quiet again with 20 purchased buildings across 10 towns | 0.693 | 260 MiB | 9.39 MB/s / 75 Mbps | Healthy again; memory remained elevated after firing |

A second independent 25-player quiet run measured 0.641 cores, 93 MiB and 8.01 MB/s, close to the ramp result. All 20 real research/factory purchases in the constructed profile succeeded.

The firing profile targeted approximately five rising-edge shots/sec/player, with up to 366 bullets in a sampled cell snapshot. Players remained dispersed at their own halls; this is not a dense-combat/handoff stress test. The built profile followed the firing profile: **its higher memory cannot be attributed solely to the new buildings**. Allocator/buffer high-water retention is evident and matters for memory provisioning.

### Per-container detail

CPU columns are means. Memory columns are the maximum sampled working sets for that profile, rounded to 0.1 MiB; they are not simultaneous cluster peaks.

| Component | Idle sampled max | 25 quiet: mean CPU | 25 quiet: sampled max | 25 firing: mean CPU | 25 firing: sampled max |
| --- | ---: | ---: | ---: | ---: | ---: |
| Conductor | 4.1 MiB | 0.107 | 5.5 MiB | 0.201 | 6.1 MiB |
| Gateway | 1.5 MiB | 0.283 | 10.3 MiB | **2.007** | **124.3 MiB** |
| Cell A | 3.2 MiB | 0.069 | 4.7 MiB | 0.203 | **116.8 MiB** |
| Cell B | 3.4 MiB | 0.065 | 4.5 MiB | 0.171 | **79.1 MiB** |
| NATS | 5.7 MiB | 0.035 | 9.5 MiB | 0.051 | 10.2 MiB |
| PostgreSQL | 54.5 MiB | 0.102 | 61.8 MiB | 0.212 | 64.8 MiB |

Gateway firing CPU reached about **2.72 cores at the sample P95 and 2.94 at the sample maximum**. The sum of individual per-container memory maxima during firing was approximately 401 MiB; this is a conservative sum of separate peaks, not a measured simultaneous peak.

The existing PostgreSQL container was initially at 47.4 MiB and stayed around 49 MiB through the accepted benchmark runs, usually near zero CPU. That is an idle measurement of its current workload, not a database memory recommendation. The benchmark database was only about 9–11 MiB; a production database with a meaningful cache/history will need a larger budget.

## Capacity is constrained by responsiveness, not only CPU/RAM

| Profile | Approx. snapshots/client/sec | Observed ping P95 | Economic command-probe behavior |
| --- | ---: | ---: | --- |
| 10 quiet | ~30 | 20 ms | P95 36 ms, all nine expected responses |
| 25 quiet | ~30 | 25 ms | P95 41 ms, all nine expected responses; largest 222 ms |
| 50 quiet | ~30 | 37 ms | **All ten probes returned unexpected errors/uncertainty**; one response took about 44 seconds |
| 25 firing | ~30, bursty | **2,341 ms** | P95 **7,859 ms**, maximum 8,537 ms; no unexpected response codes |
| 25 quiet/built after firing | ~30 | 19 ms | P95 85 ms, all nine expected responses |

These are descriptive sample percentiles; nine or ten command probes are not enough to establish a production latency percentile. The probe intentionally expects `town_hall_protected`, avoiding a purchase mutation; real placement also needs spatial preparation and can take longer.

At 50 players no repeated economy updates were recorded during the 45-second measurement, despite ongoing simulation snapshots. Database row-update throughput fell from about 56/sec at 25 players to about 8/sec at 50. **The 50-player CPU/memory figures therefore describe a degraded system, not a successful 50-user sizing point.**

During firing, the client's event-loop P99 was about 30 ms and its maximum about 36 ms, far below the multi-second ping/probe delays. This supports treating the result as a stack/transport/backpressure issue rather than a blocked measuring loop. Docker Desktop networking remains part of the test environment, so Azure must be tested independently.

The initial pilot runs were excluded from the headline results after measurement-tool interference was detected. Accepted runs used a stable WebSocket client and nonblocking PostgreSQL telemetry over TCP, with no synchronous Docker CLI queries during a measured phase.

## How requirements grow with concurrent users

### Gateway and network: substantial quadratic work today

`twz-cellserver/src/main.rs` serializes all players/bullets hosted by a worker and the full active-town list into each client's snapshot. The gateway parses incoming snapshots to capture checkpoint state, then forwards them. The payload is not currently a compact, interest-filtered delta stream.

With one Mayor/town per player and two fixed workers, the quiet measurements fit approximately:

```text
Gateway CPU cores ≈ 0.0088 × U + 0.000120 × U²
Snapshot MB/sec   ≈ 0.0794 × U + 0.00961 × U²
```

`U` is concurrent connected players. These simple fits use the 10/50 quiet observations and are consistent with the intermediate 25-player data. They are illustrative work-growth models, **not validated capacities**; the 50-player point already has a failed economy plane.

| Users | Illustrative gateway CPU only | Illustrative quiet snapshot payload only |
| --- | ---: | ---: |
| 100 | ~2 cores | ~104 MB/s / 0.83 Gbps |
| 250 | ~10 cores | ~620 MB/s / 5 Gbps |
| 500 | ~35 cores | ~2.44 GB/s / 19.5 Gbps |

Other services, TLS/edge processing and operational headroom are additional. Extrapolation this far is highly uncertain and should motivate reducing the quadratic work, not purchasing those quantities blindly. Firing is substantially more expensive than the quiet model. Even the measured 25-player firing profile produced about ten times the quiet snapshot traffic.

### Conductor/database: serialized economic work and active-town polling

The current gateway submits an economic time/state request roughly twice per second per connected player. Each cell also requests the whole active economic world every 500 ms. `GameRepository::economy_projections` opens a row-locked transaction for each active participation, and the economic coordinator handles requests serially.

A useful healthy-demand approximation is:

```text
U = connected players
T = active + reconnect-grace participations
C = cell-server processes

Economic mutations:            about 2 × U transactions/sec
Per-game reconciliation reads: about 2 × C × T transactions/sec
SQL command round trips:       about 8 × U + 6 × C × T, plus other operations
```

At 100 connected Mayors, `T≈U`, and two workers, that is roughly 200 economic transactions plus 400 reconciliation transactions per second, around 2,000 SQL command round trips/sec before other traffic. Disconnected games retained for 15 minutes increase `T` even when `U` falls.

The observed 50-player stall is consistent with this serialized polling/queueing design. Exact bottleneck attribution needs profiling; spare CPU does not prove the coordinator can complete its required work. Increasing worker count also increases world polling. Adding conductor replicas is not currently a supported throughput fix.

### Memory: connection count is only one term

Quiet gateway memory grew by roughly 0.2–0.3 MiB per connection over a small base in these short runs. That slope is not a reliable allocation ceiling: 25 firing clients used much more memory, and cells retained a higher working set afterward.

Memory also depends on explored terrain/chunk caches, active/grace towns, buildings, inventory/production state, request-ledger length and buffered snapshots. `mpsc::unbounded_channel` is used in outbound simulation paths; if consumers fall behind, buffered data can grow with time. Snapshot size itself grows with population/projectiles, so memory need not remain linear once the system is congested.

Long histories also make the per-game economic JSON more expensive to read/rewrite. Registered account totals primarily affect retained data/storage; simultaneous activity, history per session and spatial density determine active resource demand.

## Initial Azure resource budgets to test

These are raw service resource envelopes, not Azure product/SKU selections. Allocation granularity and CPU-to-memory ratios may force larger values on the eventual hosting platform.

- **Quiet 10–25-player pilot:** roughly 2–3 vCPU and 2–3 GiB across the fixed service set is a reasonable starting budget with operational headroom. It is not a heavy-firing capacity guarantee.
- **Busy 25-player load-test envelope:** reserve more gateway CPU and accommodate the observed allocator/buffer high-water marks:

| Service | Starting CPU budget | Starting memory budget |
| --- | ---: | ---: |
| Conductor | 0.5 vCPU | 128–256 MiB |
| Gateway | 3–4 vCPU | 512 MiB |
| Each of two cells | 0.5 vCPU | 256 MiB each |
| NATS | 0.25 vCPU | 128–256 MiB |
| PostgreSQL | ~1 vCPU | 1–2 GiB initially, then size against real data/cache/IO |

That is approximately **6–7 vCPU and 3–4 GiB total**, excluding operating-system/platform/observability overhead. This covers the measured heavy profile's CPU/memory with headroom, **but it does not resolve its latency**: the benchmark already had eight CPUs available. Treat it as a budget for a follow-up Azure test after addressing the relevant bottlenecks, not a promise that purchasing it supports 25 busy users.

The migration command is a short-lived deployment job, so it is outside steady-state totals. Its resource peak was not measured here; 0.5 vCPU / 256 MiB is a preliminary job budget to validate, while large data migrations can require significant database-side resources.

Before committing to 50/100+ player targets, prioritize economic projection batching/caching and queue fairness, interest-filtered/delta snapshots, and bounded/latest-state outbound buffering. Then rerun realistic movement/combat/building, reconnect and long-duration workloads on the actual Azure CPU, storage and network topology. Those changes should be measured separately from this baseline.

## Artifacts and cleanup

Accepted raw runs: `21484da7` (quiet ramp) and `59ab4cea` (25-player gameplay/buildings). Temporary scripts, per-container samples, service logs and derived JSON are retained locally under:

```text
C:\Users\JAYRAG~1\AppData\Local\Temp\opencode\twz-resource-bench\
  measured-results.json
  gameplay-results.json
  summary.json
  run.cjs / analyze.cjs / Dockerfile / benchmark-auth.rs
```

The load test stopped after the 50-player control-plane failure rather than advertising higher counts. No 100/250/500-user capacity was measured. All temporary benchmark containers, private networks and database volumes were removed; the original PostgreSQL container remained running. Application source was not changed by the benchmark; the local gateway fixture was built only into a separate benchmark image.
