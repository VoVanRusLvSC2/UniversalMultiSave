# Restore coverage in 0.24 beta

Use **Verify** after loading. A matching count refers to the properties listed below. Applied actions and estimated movie times still need a game test.

| State | SC2Mod | Expanded copy and limits |
| --- | --- | --- |
| Abilities | Per-owner cost rows, levels, enable/show flags, auto-cast where commands expose it, shared cooldowns, spent charges, regeneration adjustment and weapon period | The current catalog determines which commands exist. Hidden costs and arbitrary scripted catalog changes can be missed. |
| Behaviors | Reconcile stack counts, remove later effects, resolve the first readable source or player, apply duration and linked costs where available | Per-stack duration, secondary casters, periodic pulses and automatically reapplied auras can differ. Verification covers stack count, enabled state and resolved primary caster. |
| Production | Compare queues by slot. Preserve matches, attempt reconstruction with known orders, reapply integer progress, pause state, rally targets and resources | Empty or incomplete command data can prevent reconstruction. Rally links and parallel job assignment depend on the target ability. Queue cancellation can trigger map events. |
| Orders | Record command, queue position and point, item, unit or no target. Validate before issue. Unresolved targets are skipped. | Extended attempts custom orders. An accepted order can later be rejected by the simulation. Native acquired orders and arbitrary internal order flags are not reproduced. |
| Structures | Apply combat data to existing buildings, restore construction, cargo and production, compare add-on parent and coordinates | A recreated add-on, builder assignment, terrain, power and physical attachment can require mission-specific logic. |
| Decorations | Registered scale, tint, animation and visibility | Replay supported literal region and individual doodad changes in latest-write order. Stable actor template bindings can recreate retained actors. No blind actor enumeration, arbitrary message execution, or undo of an unknown baseline. |
| Timers | Registered duration, remaining interval, pause, clock and known periodicity | Observed starts and restarts, live pause and recognized window builders. Unknown timers retain pause only. A map that changes its timer in an expiration callback may override the period. |
| Interface | Registered geometry, text, image, selected row, visible and enabled states and supported controls by player | Retain GUI choices, guard empty fades, mirror known lists, capture tooltip, color and fade targets. Only recognized construction blocks are eligible. Complex layout bindings need a builder. |
| Cinematics | Mission time, camera, environment, registered scenes | Estimated seek, named bookmarks, current audience, pause, global filter and up to 16 simultaneous tracked filters per movie, guarded bookmark actions. No sample-exact audio, transmission cursor or private conversation state. |

## Storage and recovery

The checkpoint is a single SC2Bank section per stage and generation. A and B alternate per map. A single checkpoint must still fit. Packed object rows share a dictionary and hold the first behavior inline. The Verify detail screen groups string values by capture pass. Text, XML markup, section headers and keys add overhead. The elapsed times use the engine's real-time timer. Phase seconds are grouped by restore pass. Object matching is grouped with players, linked orders with stats, and the final camera and fog pass with scenes. The capture counters and restore timings can refer to different saves. A fresh client has no last-capture values. Store copies before stress testing.

Reopen a checkpoint after a full client restart. Test a damaged newer bank only on a disposable account copy. Automated runs use substitute engine calls and cannot establish Battle.net durability or synchronization.

## UI read and replay matrix

A direct write means a map-side call recognized by Expanded. Each recipient has an independent value. Captured writes use the saved field key and player mapping. The runtime skips unknown values, including those set by external library internals.

| Element and creation | Direct reads | Replay from observed calls |
| --- | --- | --- |
| Ordinary button, label or edit box | Text and position | Size, enabled, visible, tooltip, color and supported fade target |
| Ordinary image | Image and position | Same observed properties |
| Ordinary slider or progress bar | Value and position | Same observed properties |
| Ordinary checkbox | Checked and position | Same observed properties |
| Ordinary list or pulldown | Selection and position | Same properties and complete known item history |
| Hookup, standard hookup or template identified by Expanded | Skip ordinary property probes | Known writes only. Reconnect a missing standard handle for an unambiguous literal path |
| Generic panel or unknown type | Skip generic position and content | Known writes only |
| Destroyed widget | No stale-handle probe intended | Retention, recognized builder or explicit registration is required |

Control properties 6, 11, 12, 13, 14 and 15 have no speculative read path. A stale nonzero handle, unrecognized library wrapper or unsupported element-specific command may still require an adapter. Layout analysis lists XML frames, template names, paths and possible matches. It does not interpret arbitrary bindings, model animations or dynamic XML expressions.

## Custom map behavior

| Area | Stored or reconstructed | Remaining boundary |
| --- | --- | --- |
| Resources and upgrades | Four fixed resource balances, supply limit, upgrade deltas including zero, supported currency fields | Native fixed-point range and engine caps |
| Catalog | First baseline and current value for up to 1024 observed fields or references. Writes are applied as absolute values and checked by readback | Unseen external changes and aliases with conflicting writes |
| Wait and Custom Script | Branch state, typed frame locals, game or real time, supported event context, 128 parked invocations | Static specialization of direct calls, no general stack snapshot or arbitrary recursion |
| Context-free fallback | Restart a counted active instance at an eligible direct wait once per load | Earlier side effects can repeat. Unresolved event-dependent handlers are skipped |
| Scene | Independent clocks, paused position, filters, viewers, known bookmarks, guarded events and timed ranges | Timed ranges restart at the named boundary. Sound and interpolation remain approximate |
| AI | Campaign difficulty flags, attack clocks, town and wave checks, supported settings and live unit orders | Opaque tactical decisions and arbitrary controller side effects |
| Reports | Verified by readback, applied commands, estimated films, restart count, missing references, failed catalog values and unknown UI groups | Individual unsupported fields and incompatible source sites are listed in the preparation reports. The in-game report aggregates several causes |

The menu defers the latest intercepted subtitle for a player in the private browser. Already displayed text and messages outside the adapter can still overlap.
