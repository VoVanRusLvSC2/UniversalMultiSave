# Scenario restoration after the UI milestone

The current milestone is UI restoration. The next objective is a reproducible offline
checkpoint and continuation test on twelve maps. The compiler must stay independent
of map names, script identifiers, locales and player numbers. Keep map-specific
actions and assertions in local QA fixtures. Never distribute campaign maps, banks
or personal profile data in this repository.

## What qualifies as restored

For a given map revision, compare an uninterrupted run with a run interrupted by
save, mutation and load. Capture the state immediately before the save, after the
mutation, after the load, and after repeating the mutation. Check both the values
and who received the action. An upgrade may roll back correctly while its button
still ignores purchases. A matching screenshot cannot prove a click fired exactly once.

For every field record its declaration, writes, reads, object lifetime, event
dependencies, snapshot keys and verification method. Separate a known zero, false,
empty or absent value from an unknown one. A missing row is a regression to review.
A closed-engine visual estimate must have an explicit tolerance and must never
stand in for an unknown gameplay effect.

## Architecture and implementation order

1. **Compiler evidence.** Resolve local and library declarations in the same Recovery
   project. Track aliases, fields, array indices, delayed calls and event arguments.
   Propagate effects through helper calls and callback targets. Report unresolved
   effects with source locations. Do not execute arbitrary author code to discover state.
2. **Identity and lifetime.** Represent instances by creation site, invocation or
   indexed slot, generation and parent identity. Validate constructor inputs before
   replacing the world. Remove only objects proven to belong to the superseded
   generation. Restore parents first, rebind children and subscriptions, then resume.
3. **State adapters.** Each adapter defines capture, preflight, create or bind,
   restore, readback and cleanup. Keep Python analysis separate from Galaxy runtime
   templates. Use the same adapters for emergency rollback and ordinary loads.
   Handle variable-size payloads across bank parts and preserve the previous valid copy.
4. **Scheduler.** Resume from saved control-flow positions with original argument
   values and event context. Freeze and thaw time-dependent effects on the correct
   clock. Check generation before a resumed callback can mutate the world.
5. **Verification.** Reuse the same checks for a new session and a same-session
   rollback. Record exact, estimated, unavailable and failed properties separately.
   Preserve the old world if preflight fails. A deferred request remains visible
   until captured or cancelled. Never silently omit a live handler to reach a target count.

## Backlog by observable failure

The pinned twelve-map inventory at `5eafe92` (compared with `624817b`) supersedes the mixed-revision
baseline. It includes 25 additional Star Party controls detected by the
compiler. Counts describe fields. Several fields can share one defect.

| Existing partial fields | Work and acceptance test |
|---|---|
| Controls 806, dialogs 216 | Check generation, parent, seat, template defaults, journal, position, fade and event binding after recreation. Repeat a purchase or selection and count deliveries. |
| Regions 34, revealers 11 | Restore shape operations, placement, host, per-seat visibility and exploration separately. Test a host changing owner and a future-only reveal. |
| Triggers 25, timer windows 14, timer 1 | Verify registration lifetime, event payloads, active frames, timers, remaining duration and one subsequent firing. Include both real time and mission time. |
| Sounds 26, actors 14, cutscenes 7 | Separate story dependencies from rendering. Check skip, completion, timing, actor host and transition state. Report unobservable playback phase separately. |
| Bank handles 8, doodads 6, provider string 1 | Distinguish external persistent state from local checkpoint data. Resolve references by identity, never overwrite unrelated user banks. Test replacement in a fresh session. |
| Board integers 6, pings 4, objective 1 | Bind the correct instance, restore rows, priorities and audience, remove later replacements and replay the next objective step once. |

Audit unit ownership, resources, purchases, orders, production, cargo, control groups,
camera and fog in every relevant fixture even when the field inventory is green.
Check both live unit counts and stable identities. Include default values, destroyed
objects, repeated loads and a truncated bank part.

## Offline fixtures

| Map | Minimum behavior to observe after rollback |
|---|---|
| Mining Station | Purchase, restore resources, owner, vision and availability, buy again |
| KSP 3 | Restore one of two crystals and the 1/2 objective, finish it again |
| Zombie World | Return to the previous wave and see its scoreboard and next spawn |
| Zombie Fallen | Restore hero selection, highlight and interaction |
| Ultimate Boss Battles | Restore all available categories and select a hero |
| Roleplaying | Read a large multipart save from a fresh session and continue |
| Unitazophobia | Resume a scripted event with a live UI interaction |
| Probes vs Zealot 2 | Continue production and apply an upgrade exactly once |
| Mercs Episode 3 | Continue text, camera and scene after a mid-sequence load |
| Ice Baneling Escape 2 | Restore the gate timer and its dynamic listener |
| StarCraft Fortress | Resume wave progression, AI targets and construction |
| Star Party | Restore countdown, voting, concurrent score effects and multipart state |

## Reproducing the inventory

Use two UTF-8 CSV manifests with header `map,revision,report,sha256`. Each row names
a stable map key, compiler revision, TSV path relative to the manifest or absolute,
and the SHA-256 digest of the original report bytes. Compare the same set of maps.
The current manifest must identify one revision.

```powershell
python tools/compare_scenario_reports.py previous.csv current.csv changes.json
```

The command retains old and new explanations, additions and missing fields.
It tracks UI mechanisms separately by kind and exact field path. Concrete
slots and loop expressions remain distinct. Preflight, delayed creation,
live ownership and shared factory rows also identify the parent. Losing a
mechanism, changing the parent or demoting a supported field to partial
requires review even if the total number of partial fields stays constant.
A zero exit status only covers the compared static evidence. Store compilation, simulation, editor and offline game results separately.
For gameplay evidence record map and dependency hashes, compiler revision, checkpoint,
player, expected and actual states, event count, duration, log and screenshots.
No multiplayer result is implied.
