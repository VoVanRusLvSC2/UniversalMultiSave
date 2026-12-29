# Cross-checking Galaxy declarations

The compiler uses the local [declaration catalog](../src/ums_scenario/catalog/signatures.json). The optional [Rust check](../rust/galaxy/examples/check_api.rs) compares it with a separate [SC2 client catalog](https://github.com/sc2-arcade-watcher/sc2-file-format-docs/blob/main/data/galaxy-natives-96921.json). Neither building a map nor installing UMS requires network access.

Download the JSON and run the following from the repository root.

```powershell
cargo run --locked -p ums-galaxy --example check_api -- .\galaxy-natives-96921.json
cargo test --locked -p ums-galaxy --example check_api
```

The check validates the count and indices, rejects repeated function names, and decodes each [type signature](https://github.com/sc2-arcade-watcher/sc2-file-format-docs/blob/main/galaxy-native-catalog.md) before comparing the result and all ordered parameters by name. A malformed file, missing registration or difference from the editor table produces a nonzero exit code. SDK discrepancies appear separately. The check never rewrites the catalog.

## Reference run

Client build 96921, Git blob `234e10be74bcb68771475cc942c978a0179ff2f7`, compared with the editor 97563 table.

| Observation | Count |
| --- | ---: |
| Registrations present in both with identical signatures | 2,874 |
| Of these, reserved invalid slot | 1 |
| Callable functions matching both editor and SDK | 2,863 |
| Callable functions matching editor with SDK differences | 10 |
| Missing editor registrations or client records | 0 |

Eight SDK entries declare a void return where both registration tables record a boolean. They are `UnitAbilityAdd`, `UnitAbilityRemove`, `UnitAbilityChangeCardId`, `UnitAbilityChangeLink`, `UnitInventoryAdd`, `UnitLootDropPoint`, `UnitLootDropUnit` and `BehaviorAddToSharedTrackedUnitList`. Both tables also include a leading trigger parameter for `TriggerAddEventGameTimeEvent` and `TriggerAddEventUnitSpendVital` that is absent from the SDK entries.

Signature agreement establishes arity and types for these builds. It cannot establish property safety on an individual control, runtime side effects, or save/load equivalence. For example, [DialogControlGetDialog](https://mapster.talv.space/galaxy/reference/dialog-control-get-dialog) and [DialogControlGetType](https://mapster.talv.space/galaxy/reference/dialog-control-get-type) accept an integer handle. A recreated object must still belong to the correct parent and match the expected control type. [DialogControlIsEnabled](https://mapster.talv.space/galaxy/reference/dialog-control-is-enabled) also requires the player. A single shared boolean cannot represent per-player state.

## Checking region argument positions

The Rust check also validates seven [reader signatures](../rust/galaxy/src/inventory/readers.rs) against both catalog columns. An argument is identified by its zero-based index and the exact arity. The result field `verified_region_parameters` should be 7 for the current inventory. The R2657 reference run passed all seven checks. This verifies argument types and positions only.

A map or library can define a function with the same name. [Recovery](../rust/recovery/src/analysis/readers.rs) removes shadowed readers from the initial set, then follows calls from known leaves. A recursive cycle alone provides no proof of a read-only argument. A [unit region event](https://mapster.talv.space/galaxy/reference/trigger-add-event-unit-region) can retain its region beyond the call, so registration needs a separate lifetime and ordering check.

## Applying the comparison to a map

Intersect the differing names with Recovery call sites. Exclude declarations and locally resolved symbols. Identify the caller, arity, use of the return value and the resulting state change. Compare the same call in the packed script before attributing an error to code generation.

The R2618 scan of the twelve original map entry scripts found one use of a disputed name in 204,003 call records. The unit ability addition was a standalone statement with the same arguments in the existing R2594 output. This check covers the map entry scripts. Dependency implementations and live gameplay need separate checks.

An ability list change is different from enabling an existing ability. [Combat](../src/mod/Combat.galaxy) and [Advanced](../src/mod/Advanced.galaxy) iterate abilities present on the unit. This does not establish that the saved set itself is restored. A regression test should compare the set of ability links before addition, after addition and after returning to either checkpoint, both with a surviving unit and with a recreated unit. Check command availability separately.
