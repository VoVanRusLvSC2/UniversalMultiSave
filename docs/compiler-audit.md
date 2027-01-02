# Expanded compiler audit and static regression protocol

The unit of coverage is a typed field path in one input map. Passing a packed
map check means that the offline compiler emitted a package and its static
invariants passed. Neither Galaxy VM acceptance nor in-game equivalence follows
from that result. The Python reference and native Expanded generators are
separate paths. This audit targets the native path.

## Architecture inventory

Source paths in the table are relative to [ums-galaxy](../rust/galaxy/src)
unless linked. A status applies to the stated scope. A specialized proof is
sufficient for its own lowering even when a general analysis is absent.

| Technology | Status | Evidence and limits |
|---|---|---|
| Lexer | Fully implemented | `lib.rs`, `source.rs` and `positions.rs` preserve byte, scalar and SDK offsets through Unicode and comments. |
| Parser, AST and Recovery AST | Partially implemented | `calls.rs`, `statements.rs`, [Recovery](../rust/recovery/src/analysis) and the [SDK queries](../src/ums_scenario/frontend/recovery) cover full sources and fragments. Refuse invalid trees and unresolved cross-file context. |
| Semantic analysis and symbol resolution | Partially implemented | `inventory`, `storage.rs` and Recovery imports project declarations, startup entry points and lexical ownership. External mods can hide effects. |
| Type system and inference | Partially implemented | Declared SDK signatures, native handle hints and field domains classify integer-backed handles. Indirect factories can still be ambiguous. |
| Intermediate representation | Equivalent mechanism exists | Typed statement and continuation rows, field schedules, transfer plans and phase outputs have distinct consumers. |
| Control flow graph and basic blocks | Equivalent mechanism exists | `liveness.rs` computes statement successors, loop back edges, break and continue targets. Straight-line proofs require sibling statements. |
| Call graph and interprocedural analysis | Partially implemented | `effects.rs`, `inline.rs`, `events/clocks.rs` and Recovery project calls, recursive reachability and timer readers. Dynamic callbacks remain restricted. |
| Data flow | Partially implemented | Local uses, kills, array overrides and suspension effects flow over statement edges. |
| Liveness | Fully implemented | The backward worklist in `liveness.rs` computes live frame values for the supported statement graph. |
| Reaching definitions | Partially implemented | Cursor, timer and constructor proofs resolve producer sites in restricted paths. General reaching sets across arbitrary callbacks are absent. |
| Def-use and use-def chains | Partially implemented | `inventory` and transfer owners relate writes to consumers. Recovery source locations are evidence only. |
| Alias analysis | Partially implemented | `transfer/registry`, slot families and frame links handle specific copies and shared identities. |
| General points-to analysis | Missing | Current ownership proofs reject unconstrained escapes. The largest remaining need is mutable collections of handles passed through helper parameters. |
| Ownership, escape and lifetime | Requires architectural improvement | `inventory/retention.rs`, `transfer/cleanup.rs` and resource journals check publication, retirement and replacement. GUI and emitted lifetime evidence can disagree. |
| Side effects | Partially implemented | `effects`, `consequences` and native observers identify waits, calls and wrapped mutations. Unknown external calls cannot be assumed pure. |
| Abstract interpretation | Equivalent mechanism exists | Domain-specific abstract states include cursor ownership, empty/live slots and finite sets of frame effects. |
| Path sensitivity | Partially implemented | Predicates, branch alternatives and occupancy witnesses qualify supported constructors. Arbitrary correlated predicates remain unresolved. |
| Flow sensitivity | Partially implemented | Statement order, kills and last-created invalidation constrain lowering. |
| Context sensitivity | Partially implemented | Inline and frame identities distinguish invocation sites. Arbitrary recursive heap effects lack a context model. |
| Dominators and post-dominators | Missing | Direct block and unique startup proofs establish some mandatory edges. No general dominator tree was found. |
| Fixed point and worklist algorithms | Fully implemented | Frame liveness converges over finite slot sets. Effect propagation and inlining have explicit convergence or rejection conditions. |
| SSA | Equivalent mechanism exists | Frame slots, explicit PCs and generation-aware journals preserve the identities required by these transformations. There is no global SSA form. |
| Program slicing | Partially implemented | Frame spills and restricted UI recipes select required dependencies. Arbitrary map side effects cannot be replayed as constructors. |
| State machine lowering | Fully implemented | `frames/continuation.rs` and frame emitters lower supported waits to explicit resumable program points. |
| Coroutine frames and continuation passing | Equivalent mechanism exists | `frames/slots.rs`, continuation rows and parent/child links restore per-invocation values and return points. |
| Event context capture | Partially implemented | `events` and `frames` preserve supported selectors, timers and UI references. Some placed filters still require a persistent subscription. |
| Object graph reconstruction | Partially implemented | `transfer/registry`, ordered constructors, child links and readback checks rebuild supported families. Live-only surfaces are reported separately. |
| Stable object identity | Partially implemented | Placed IDs, logical keys, generation slots and mapped players cover proven owners. A raw runtime ID cannot establish identity after loading. |
| Serialization and schema versioning | Fully implemented | `field_schema.rs` and transfer signatures distinguish incompatible layouts within UMS12. A new ordered journal has its own signature. |
| Dependency graph and restore order | Equivalent mechanism exists | `transfer/order.rs` and `transfer/pipeline.rs` order checks, preparation and application across registered dependencies. |
| Scheduler and deterministic execution | Partially implemented | Frame dispatch, private clocks and stop/rebind phases have a deterministic generated order. Engine scheduling and network synchronization require runtime tests. |
| Generation and independent verification | Partially implemented | [Linked checks](../rust/map/src/coverage/handlers/native/linked.rs), startup validation and [archive audit](../tools/check_compiled.py) test emitted artifacts. Some checks share template logic with the emitter. |

## Priorities and implemented changes

1. **Restore regression coverage.** The baseline test build referenced a retired tint emitter and incomplete UI fixtures. Use the public record emitter, defaults for unrelated owners and the current seat payload functions. Instantiate the row template before grammar validation. Keep malformed and missing payload tests.
2. **Preserve constructor identity.** `TimerStart(t,...)`, `TimerWindowCreate(TimerLastStarted(),...)`, `TimerWindowShow(TimerWindowLastCreated(),PlayerGroupAll(),true)`, then a field assignment used to break two separate proofs. Both now recognize the same closed visibility expression. Viewer state has its own transfer. Reject computed audiences, waits and shadowed natives. Never replay the start expression.
3. **Preserve the clock domain.** For a unique startup listener with a positive literal period, the existing private timer receives the original AI domain. The timer registry stores its phase and checks the domain. The pause value preceding the IO hold has a separate checked key and schema signature. Computed AI deadlines, duplicate or conditional registrations and timer-context readers remain ineligible.
4. **Preserve all objective generations.** For a closed sequence of immediate constructor and cursor assignments, retain every live publication in order. A full audience reset ends that sequence. Store each field as an index, reuse the existing text-safe goal serializer and check the rebuilt audience, visibility and state. Refuse partial resets, individual destruction, escaped IDs, interrupted constructors and mismatched source/worker site counts. Capacity is 512 simultaneous goals. Overflow blocks capture. A missing or corrupt binding must fail before replay.
5. **Explain incomplete transfers.** Recovery writer projections include an original location, possible direct caller and available parent, event, retirement and unresolved-use evidence. Existing UI notes retain their format. Additional field diagnostics use `FieldWriter51`. Rejected schedules sample at most twelve missing transfers. Evidence never changes a verdict.

## Verification boundary

Run `cargo test --locked --offline --no-fail-fast` with the pinned Rust dependencies. The objective sequence simulation executes the production helper bodies with deterministic engine doubles. It exercises overwritten handles, ID reuse, missing text records, invalid references, capacity and save/load/save. This cannot measure SC2 event timing, engine text fidelity or Battle.net behavior.

For each eligible local input, pin the archive and script digest, run native `--prepare --expanded`, `--check-startup`, `--compare-reports` and the Python archive audit. Reject duplicate field keys, missing fields, downgraded fields, unsupported and blocked results. A failed build has no coverage denominator. Keep local maps, proprietary scripts and generated archives outside the repository.

## Expansion cohort at `c6e0cae2`

The fixed regression cohort contains 20 maps with 10,318 typed paths. The
additional cohort below includes the two largest successful scripts in the
independent screening group. Both were withheld during algorithm development.
Wait counts refer to verified generated sites and can differ from the number
of literal `Wait` calls.

| Additional map | Fields | Partial | Wait sites |
|---|---:|---:|---:|
| City of Tempest (control) | 770 | 100 | 311 |
| Project [DELETED] (control) | 250 | 26 | 142 |
| Test of Survival | 178 | 4 | 19 |
| Sunya 02 | 154 | 16 | 153 |
| Фронт Корхала | 130 | 0 | 141 |
| Pictionary | 108 | 19 | 13 |
| Sunya 01 | 80 | 5 | 184 |
| Разрушители порядка, миссия 1 | 66 | 1 | 52 |
| Falti's Temple | 51 | 2 | 7 |
| Honest War REMASTER | 40 | 4 | 27 |
| **Additional cohort** | **1,827** | **177** | **1,049** |

The initial screening and development passes used 49 distinct additional
script digests across several compiler revisions. Fourteen reached archive
verification. The four outside the final cohort contributed five Partial fields
during screening. The other 35 had no usable field denominator. Eighteen
lacked field transfers, nine hit strict handler safety checks, three failed
GUI declaration matching, three failed destruction-site reconciliation and
two exceeded the trigger limit. These counts describe the screening process.
They do not estimate the success rate of the final binary on random maps.

Test of Survival moved from nine to four incomplete paths with all five
AI registrations retained. Sunya 02 originally stopped before a field report.
Once the timer window was recognized, 39 paths were Partial. Ordered replay
reduced this to 16 by covering 23 objective fields with 38 publications
and 11 reset sites. The archive checker also rejected five mutations involving
the clock domain, pause key, cursor publication, reset audience and binding.

Remaining cases are concentrated in 86 controls, 25 dialogs and 48 triggers.
The remaining 18 are six revealers, three integer handles, two timers,
two windows, two banks, one objective, one sound and one cutscene.
The next high-value investigation is the identity of UI parents and their
children across replacements, followed by registration-time player selectors.
A dynamic selector must be sampled at registration and checked against the
restored listener. Re-evaluating the event context on load would change it.

## Offline baseline at `c6e0cae2`

All 30 selected archives passed generation, startup validation, field comparison
and archive inspection with distinct source script digests. All 10,318 original
fields remained Supported. Across the 30 maps, 11,968 of 12,145 fields were
Supported and 177 were Partial. No keys disappeared or regressed against the
available reference for each map. Twenty-one maps had zero Partial fields.
The delivered scripts contained 11,312 verified wait sites and 81,652,975 bytes
of MapScript.galaxy in total, including the embedded runtime.

Wall time for the native preparation process had a median of 37.1 seconds and
a maximum of 471.2 seconds. Peak working set for a single CLI process reached
987.8 MiB. The concurrent local run used the Recovery cache. Stage log intervals
had medians of 17.0 seconds for handlers and field dependencies, 4.8 seconds
for linking, 1.8 seconds for embedding, 1.2 seconds for packing and 1.4 seconds
for packed verification. These intervals include scheduling delays. No separate
parser and semantic pass timers were available.

The default Rust suite passed 1,050 tests. Two additional opt-in native tests
verified archive build and removal, including a corrupt backup rejection and
an Expanded portable CLI round trip. Five Python regression harness tests passed.
A transient Windows sharing failure during the baseline history test prompted
bounded retries of atomic replacement and publication of the in-memory list
only after successful persistence. The separate installer executable test was
not run. No SC2 or Battle.net session was started. Actual save size, bank key
usage, VM load, active frame counts, save/load latency and gameplay equivalence
remain unmeasured.

## Startup event player selectors

The listener analysis could prove fixed players and observe group members,
but a registration such as
`TriggerAddEventKeyPressed(t, EventPlayer(), c_keyB, true, 0, 0, 0)`
left the player unresolved. A later event context could yield a different
player. Even an apparent wildcard needs to be observed.

The native Expanded compiler now enables a narrow extension of the existing
[startup proof](../src/ums_scenario/frontend/recovery/trigger_factories.js).
It requires a unique callback owner, a single unconditional startup path,
the native SDK signature and immutable filters. It rejects shadowed names,
conditional registrations, reassignments and dynamic filters. The Python
bridge leaves this option disabled because its generator lacks these wrappers.

The [Rust pass](../rust/galaxy/src/events/players.rs) checks operands and
order after lowering. It redirects the key and effect calls to
[Galaxy observers](../src/ums_scenario/galaxy/PlayerSelectors.galaxy).
Property changes already have an observer. Each call passes the original
arguments once, registers the listener and records the evaluated player.
The existing player journal verifies the live owner, callback, count,
ordered seats and player routing before restore. A missing or mismatched
registration fails preflight. Loading never repeats the registration.
`startup-player-v1` adds the ordered binding to the field schema for affected
maps. The linked verifier checks the emitted wrappers and snapshots. The
archive audit independently matches each registration, filter, key and phase.

City of Tempest was used for development. Project [DELETED] was still
the independent control at this stage. On City of Tempest, all 770 field paths survived and
Partial dropped from 100 to 76. The 24 resolved triggers include ten effect
events, eight property changes and six key events. Mutating a copy of the
packed token stream to bypass a wrapper, substitute the player, alter a key
filter, remove preflight or change the owner caused all five checks to fail
as expected.

The final Rust suite passed 1,054 tests, including a
[simulation](../rust/recovery/tests/player_selectors.rs) exercised the
production Galaxy helpers against deterministic engine doubles. Both opt-in
native archive tests, the five Python regression tests and the player
subscription script passed. The latter covers mixed group and event selectors
and 100 journal cycles. The installer executable test remains unrun.

## Stable window ordering

Comparing Probes vs Zealot 2 with the baseline exposed a second problem.
The same seven ordered dialog streams could be emitted in a different
sequence. This changed the `Bindings19` fingerprint despite identical field
coverage. The [builder registry](../rust/map/src/coverage/handlers/native/builders.rs)
now iterates candidate windows by field path for both stream and sequence
generation. This preserves construction order inside each window. A unit
test varies insertion order. Two separate Expanded builds of the same input
produced byte-identical scripts and reports and the same schema fingerprint.
The repeat is excluded from coverage totals. Existing saves with a different
fingerprint still fail compatibility checks. No schema guard was relaxed.

## Offline baseline at `ed2f06b6`

The final native build passed generation, startup validation, comparison
and independent archive inspection on all 30 distinct scripts. All 10,318
original paths remain Supported. The ten additional maps have 1,674 Supported
and 153 Partial paths. Across both groups 11,992 of 12,145 paths are Supported
(98.74%). Twenty-one maps have zero Partial. Compared with `c6e0cae2` the
only status changes are the 24 resolved triggers described above. No field
was lost, downgraded, blocked or unsupported. The archive checks covered
11,312 wait sites and 81,680,658 bytes of MapScript.galaxy.

| Remaining type | Partial |
|---|---:|
| Control | 86 |
| Dialog | 25 |
| Trigger | 24 |
| Revealer | 6 |
| Integer handle | 3 |
| Timer, timer window and bank | 2 each |
| Objective, cutscene and sound | 1 each |

With the warmed Recovery cache, the native CLI took a median of 24.2 seconds
per map and a maximum of 116.5 seconds. Peak process working set was 519.4 MiB.
The median handler and dependency interval was 6.1 seconds and the linking
interval was 1.5 seconds. Cache state and concurrent load differ across runs,
so these measurements cannot isolate a speedup. SC2 and Battle.net were not
started. These results cover static checks and simulations only.

## Ordered dialog and control restoration

The [Rust planner](../rust/galaxy/src/transfer/widget_graph.rs) checks
constructor signatures, owner domains, aliases and frame assignments. When
the allocation sites are known, the [Galaxy journal](../src/ums_scenario/galaxy/WidgetGraph.galaxy)
records each live window, native child and XML attachment in creation order.
Multiple fields and suspended workers can refer to one node. Retired nodes
keep their identity across saves without allocating a replacement widget.
The loader checks the parent order, type and payload before releasing windows,
rebinds the fields and applies the layout after all nodes have owners.
Unknown references and journals beyond 8,192 entries block capture.

The journal changes the schema fingerprint. Independent archive checks
inspect the generated save, preflight, restore and readback calls. The
[simulation](../rust/recovery/tests/widget_graph.js) exercises aliasing,
retirement, repeated loads and invalid checkpoints. Engine ID reuse, native
widget rendering and multiplayer timing still require tests in SC2.

## Static coverage after the journal change

The same 30 distinct inputs passed startup, field comparison and archive
checks. All 12,145 field paths were Supported, including the 10,318 original
paths. The 153 transitions from Partial include 86 controls and 25 dialogs.
There were no other status changes. Archive inspection covered 11,312 wait
sites. SC2 was not launched.

The batch retained 28 successful builds. Two failed cases were rebuilt
after fixing ownership conflicts on Probes vs Zealot 2 and separating
registration from load-time rebinding on Sunya 01. The City of Tempest
archive passed after updating the independent verifier for the guarded
layout step and startup filters. Its bytes were unchanged.

The additional ten maps have now informed implementation work, including
Project [DELETED]. Treat all thirty as a regression set for future comparisons.
