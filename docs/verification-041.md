# 0.41 offline validation in progress

These results cover several development builds leading to 0.41. Each test uses isolated banks and a private copy of the input. Campaign maps and third-party mods are excluded from release assets.

## What the tests measure

The driver records the mission clock, one map field, minerals and operation durations using an independent SC2 real-time timer. Between save and load it modifies the field and the resource balance. A successful rollback must restore both, match the bank clock and resume execution. A paused intro requires separate evidence of the transition into play. This test does not certify the full mission or online play. A manual checkpoint can change A/B order. The verifier locates the named probe revision on disk.

Run `python tools/check_stages.py evidence.SC2Bank /path/to/UMS11ProbeName` on an isolated probe. Keep the A/B files and their numbered parts alongside that prefix.

## Findings

* Ice Baneling Escape 2 initially refused recovery during an active gate callback. A bounded retry now checks that the handler has finished before taking the recovery snapshot. The mod never declares an incomplete stack safe.
* In build C, the three checkpoints restored at 12, 57 and 142 mission seconds. At 57 seconds the unit accepted a move order and travelled two units. At 142 seconds the test deliberately cleared the dependency's hero reference. Loading restored the original unit tag, owner and selection. The unit accepted a move order but was no longer observed alive through that reference at the next sample. Keyboard and mouse control remain unverified.
* Unitazophobia started with a paused clock, then advanced after the ready trigger. The third recovery write failed after 5,447 records. Build D moves two-part recovery snapshots to volatile storage. Larger captures still use staging.
* Mercs Episode 3 restored at 12, 45 and 102 seconds. The private probe automatically chooses a character. Saving inside that menu remains unverified. The first text crawl returned with 5 seconds remaining. After the second restore the next five seconds moved the scrolling text from the saved Y of 479 to 399. All 87 progress samples observed the input lock and no unexpected camera drift before the view restore. This checks lock calls and camera targets, not physical mouse input. The probe identified a stale click ID after the menu closed. The compiler now distinguishes event-only IDs from live controls.
* Probes vs Zealot 2 and Roleplay each passed isolated probes at 12, 57 and 142 seconds. Roleplay took 45.375 seconds per load before sparse scan batching. Each pass scanned 1,383,032 array slots. Three optimized loads measured 15.625, 15.6875 and 15.6875 seconds on the SC2 timer. Despite input lock, two camera samples drifted during the second save and 16 during the third load. Manual clicks in the Roleplay checkpoint browser were reported unresponsive and remain unverified. Camera validation remains open.
* Fortress passed at 183, 228 and 313 seconds in a private copy retaining the original placement files.
* Zombie Fallen passed at 13, 28 and 43 seconds. An automated hero change reverted to the selected Zealot and restored both tracked desaturation flags. The visibility control disabled the map's test-only reveal and sampled after a temporary reveal expired.
* Boss is excluded from the seven passes. A live handler blocked the probe. The rebuilt compiler emits ten resumable waits for the dropship handler. Gameplay validation is pending.

## Integration limits

The Expanded adapter reads accessible library declarations in local SC2Mod dependencies. It can rebind typed unit references and groups, and selected scalar globals. Inspect ExternalBinding and ExternalSkipped in the TSV. Opaque native code, unrecognised handle types, and suspended external callbacks are not serialized automatically. Camera input is held for active users and explicit map locks intercepted by Expanded are reapplied. Locks set by uninstrumented external code cannot be queried by this adapter.
