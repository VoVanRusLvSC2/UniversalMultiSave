# Editor and worker migration on twelve maps

Run R2721 used the source snapshot at `a307121`. It rebuilt 12 game copies from the archived inputs with three workers in 983.49 seconds. The archive and report hashes for each map match R2645. R2744 used the later R2742 compiler snapshot to reopen the same files in 72.41 seconds. The second pass verifies existing output. A complete rebuild using R2742 is still a separate test.

| Map | Supported | Partial | Of which controls and dialogs | Verified wait sites |
| --- | ---: | ---: | ---: | ---: |
| Ultimate Boss Battles | 1366 | 57 | 48 | 1322 |
| Ice Baneling Escape 2 | 554 | 21 | 5 | 404 |
| Zombie Fallen | 732 | 18 | 17 | 43 |
| StarCraft Fortress | 182 | 0 | 0 | 854 |
| KSP 3 | 291 | 20 | 12 | 299 |
| Mercs Episode 3 | 863 | 26 | 23 | 698 |
| Star Party | 1322 | 65 | 34 | 906 |
| Roleplaying | 1640 | 5 | 3 | 4126 |
| Mining Station Rescue | 145 | 0 | 0 | 108 |
| Unitazophobia | 649 | 28 | 16 | 396 |
| Zombie World | 303 | 0 | 0 | 129 |
| Probes vs Zealot 2 | 944 | 22 | 20 | 103 |
| **Total** | **8,991** | **262** | **178** | **9,388** |

No fields were added or lost. No report contained a Blocked, Unsupported or Unstable row. Ice Baneling Escape 2 retained two ExternalSkipped and seven LibraryWait rows. Unitazophobia retained one ExternalSkipped row. Wait-site counts measure static continuation coverage. They do not measure simultaneous workers or successful in-game loads.

## What still needs work

The 178 interface fields have 33 distinct report messages. Five messages account for 128 fields.

| Current limitation | Fields | Maps | Evidence needed before promotion |
| --- | ---: | ---: | --- |
| Existing window | 39 | 7 | Constructor, original defaults, owner identity and complete child inventory |
| Existing control | 36 | 7 | Parent binding, constructor, per-seat property history and event targets |
| Registered instance with no reconstruction route | 26 | 1 | Reconstruct the same registered instance after destruction and reject reused IDs |
| UI-only builder with live controls | 15 | 5 | Verify every child created by the builder and rebind its consumers |
| Isolated lifetime with live properties | 12 | 4 | Capture values before the snapshot and verify them on a new instance |

These counts describe missing guarantees. To assess a fix, compare the [storage policy](../rust/galaxy/src/inventory/policy.rs), [replay coverage](../rust/galaxy/src/transfer/registry/coverage.rs), [startup contracts](../rust/galaxy/src/transfer/contracts.rs) and [packed builders](../rust/galaxy/src/transfer/registry/packed/builders.rs) against a save, destruction, reload and repeat-action test. Archive parity alone cannot promote a field.

## Checks beyond the archive comparison

- R2734 compared detached action removal on eleven original TriggerData documents, including their local libraries. Both implementations removed the same fourteen unreachable nodes on KSP 3 and none elsewhere. The next cleanup removed zero. Star Party had no source TriggerData document.
- R2733 and R2742 produced equal dictionaries across all twelve source scripts for member bindings, global variable bindings, trigger names and trigger identities. These are separate comparisons. A field may appear in multiple dictionaries.
- The first R2736 test for changed outer array bounds detected a premature XML identifier write. R2740 deferred the edit until the reference match succeeded. The regression is in [test-identity-records50.py](../src/tests/test-identity-records50.py).
- In a two-owner fixture R2727 edited the shared wait once. R2742 left it unchanged. In a separate trigger fixture both versions found the original registration. Only R2742 revoked the binding after a call to `TriggerDestroy((handle))`.
- No mission playthrough, SC2 Editor compilation or multiplayer rollback was performed for this run. The two ignored Rust integration tests require packaged artifacts.

The [compiler architecture](rust-transfer.md) describes the checks that precede an editor change. Use [batch_recovery.py](../tools/batch_recovery.py) to rebuild from local maps and [recheck_archives.py](../tools/recheck_archives.py) for independent inspection. Neither the original campaign maps nor player banks are included.
