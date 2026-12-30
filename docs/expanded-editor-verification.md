# Expanded editor migration verification

The first run (R2945, commit `9f51d20e`) rebuilt all twelve private inputs with the native callback projection. Each output archive matched its R2928 baseline byte for byte. The second run (R2951, commit `07bbc029`) repeated four builds after moving editor dispatch and recursive child compilation into Rust. The four rows marked **yes** identify that subset. R2953 (commit `b12426ca`) subsequently repeated all twelve builds with the native callback mirror pass. Every archive matched R2928 byte for byte. The field inventory matched by status, type and identity including multiplicity. This covers 1,423 editor dispatches and 407 click routes. There were no Blocked or Unsupported entries. Three external entries remain skipped.

R2960 (commit `7675e0f6`) repeated the twelve builds after native frame assembly, typed receipts and bulk library call rewriting. All twelve archive hashes matched R2945 on disk. The field inventory matched R2928, including repeated entries.

| Map | Supported | Partial | ExternalSkipped | Workers | Wait sites | R2951 retest |
| --- | ---: | ---: | ---: | ---: | ---: | :---: |
| Ultimate Boss Battles | 1,366 | 57 | 0 | 384 | 1,322 | pending |
| Ice Baneling Escape 2 | 554 | 21 | 2 | 161 | 404 | pending |
| Zombie Fallen | 732 | 18 | 0 | 26 | 43 | yes |
| StarCraft Fortress | 182 | 0 | 0 | 27 | 854 | pending |
| KSP 3 | 291 | 20 | 0 | 72 | 299 | yes |
| Mercs Episode 3 | 863 | 26 | 0 | 219 | 698 | pending |
| Star Party | 1,323 | 64 | 0 | 304 | 906 | pending |
| Roleplaying | 1,640 | 5 | 0 | 422 | 4,126 | pending |
| Mining Station Rescue | 145 | 0 | 0 | 37 | 108 | yes |
| Unitazophobia | 650 | 27 | 1 | 75 | 396 | pending |
| Zombie World | 303 | 0 | 0 | 73 | 129 | yes |
| Probes vs Zealot 2 | 944 | 22 | 0 | 36 | 103 | pending |
| **R2945 total** | **8,993** | **260** | **3** | **1,836** | **9,388** | **4/12** |

## What was checked

- [Batch preparation](../tools/batch_recovery.py) ran with two jobs and an AST cache. The full run used the R2928 manifest as its baseline. Reports and archives were checked against their SHA-256 receipts.
- The multiset of status, type and field name matched the baseline on every tested map, including the three external skips and 22 persistent markers. No run had a Blocked or Unsupported row. The 260 Partial fields remain open.
- [Archive verification](../tools/check_compiled.py) checked the packed scripts. The [parking verifier](../rust/galaxy/src/frames/parking.rs) checks emitted wait sites against worker dispatch. Site counts do not measure simultaneous suspended instances.
- The runs used the Expanded host with the native extension. These checks cover source conversion and packing. They do not establish standalone Rust wizard parity, editor compilation, offline gameplay, network synchronization or correct gameplay after loading.

## Editor trigger identity

[Startup projection](../rust/map/src/gui/document/extras.rs) reads the original Galaxy declarations and the active XML trigger order together. The native compiler reserves their owner range before allocating any library starts. [Handler binding](../rust/map/src/gui/document/handlers.rs) checks the ordered XML IDs and identifiers again before applying edits. An inserted metadata node does not invalidate this pairing. A replacement trigger with the same count does.

The [native editor test](../rust/map/src/gui/dispatch.rs) takes an XML trigger and a Galaxy function with a delayed reward through Recovery discovery, worker compilation, XML editing, frame assembly and final dispatcher verification without loading Python. It rejects premature publication and checks that only the worker contains the reward call. This is a static check of generated code. It does not execute the reward in StarCraft II.

R2970 (commit `ba994ccf`) rebuilt all twelve maps with native trigger identity checks and source-bound editor jobs. The archive digests and field inventories matched the baseline. This run predates the subsequent local callback, observer and visual factory migrations.

## Local callback ownership

[The native source inventory](../rust/map/src/gui/dispatch/sources.rs) associates a registered function with an include, an editable XML block or a generated eventless action. Recovery checks XML against the runnable export before selecting a block. One ordered set of bindings supplies recursive child names, reserved slots and lazy installation through final assembly. An environment with different source text or a different slot range is rejected before compilation.

[Registration tests](../src/tests/test-registration50.py) exercise the three origins through Expanded. The compiler distinguishes a global empty initializer from later handle replacement, and preserves the standard action gate on a private callback. The host still supplies the include and XML text, applies accepted edits, coordinates dynamic instrumentation and supplies snapshot metadata.

## Native frame assembly

The [frame runtime](../rust/map/src/gui/runtime.rs) accepts committed workers, pending UI recipes and editor declarations. It assigns startup and recursive helpers to the same owner namespace, resolves region and doodad references, checks the generated module in Recovery and verifies the assembled dispatch table. The caller receives screen callbacks and control evidence only after these checks succeed.

The [Rust integration test](../rust/map/src/gui/workers.rs) compiles an editor startup and a nested action into two runnable workers without a Python host. It checks that a reserved owner rejects the batch. The [screen test](../src/tests/test-screen-slot50.py) inserts a duplicate worker in the final callbacks and checks that compilation rejects it without publishing the pending screen binding. These tests run separately from the packed map comparisons above.

The Expanded host still supplies the editor document and analysis settings. It also writes the resulting editor changes and reports. The native runtime is one stage of the migration to a standalone compiler.

The [worker receipts](../rust/map/src/gui/receipts.rs) travel with the compiled family until final dispatch. Each receipt must match the final owner, handle and ordered slot widths. The [library pass](../rust/map/src/library/lower.rs) gathers starts and stops from each original caller tree, then commits edits for complete families together. R2960 covers both passes.

Later changes keep editor, startup and recursive worker bodies in Rust until [final assembly](../rust/map/src/gui/assembly.rs). The host reads startup counts and routing identifiers. The bridge transfers each batch once. The dispatcher checks the entire module before returning library owners. The [library tests](../src/tests/test-library-loops47.py) check that a failed dispatch preserves the previous owner. R2967 (commit `0cc02247`) checked these changes on Mining Station and Zombie World. Both packed archives matched R2945 byte for byte and both field inventories matched R2928. This subset covers 448 supported fields, 110 workers and 237 wait sites. The other ten maps have not been retested on this revision.

## Native handler compiler

The [Expanded compiler](../rust/map/src/gui/expanded.rs) accepts the editor XML, primary Galaxy source, ordered includes and resolved options in a single call. It stages startup edits, resolves local and recursive calls, rewrites script mirrors and assembles the dispatcher before publishing the result. The host still supplies the surrounding map analysis and writes the package. The standalone Rust test in [dispatch.rs](../rust/map/src/gui/dispatch.rs) checks that a delayed reward moves to exactly one worker. Separate negative cases corrupt the worker receipts before assembly.

R2976 exposed a regression in commit `957997d9`. The timing analysis received the concatenated program as the primary source as well as each include. The escape check then mistook a cleanup parameter in its own file for an external read. On Star Party this caused one blocked callback, one unsupported actor and one extra partial trigger. The fix keeps sources separate for ownership checks and joins them only for the timing query. The [integration test](../src/tests/test-state47.py) covers constructors in includes, escaped references and the script-only layout.

R2978 (commit `a2d334a9`) rebuilt Star Party, Mining Station and Zombie World. All three archives matched R2945 byte for byte. R2981 (commit `d1673f28`) verified all twelve archives against R2945 and compared the full field inventory against R2928. The result was 8,993 supported fields, 260 partial fields, three skipped external entries and no blocked or unsupported entries.

## Standalone handler compilation

Build the [native preview](rust-transfer.md#native-windows-preview). The following example uses PowerShell 7.4 or newer for byte-preserving stdout redirection. Keep the output private because it contains the map's scripts and editable XML.

```powershell
.\native-preview\ums-map.exe --compile-handlers C:\Maps\Original.SC2Map > handlers.json
cargo run --locked --release -p ums-map --example verify_handlers -- handlers.json C:\Maps\Original_UMS.SC2Map .\native-preview\packer\sc2-mcp-archive.exe
```

[The native compiler](../rust/map/src/coverage/handlers.rs) stages the original, resolves its includes and compiles handler bodies in Rust using the bundled Recovery frontend. The JSON contains the rewritten source, triggers, local files, generated runtime, handler inventory, library clocks and diagnostics. Check the notes for deferred or blocked actions even when the command succeeds.

The `editorStorage` section contains the pre-install map revision, verified identity bindings and the editor declarations left after script ownership resolution. The compiler reads labels across locales and checks trigger lifetimes in the include closure. External library constants can supply array bounds. The [provider projection](../rust/map/src/library/projection.rs) feeds declaration types, widget lifetimes, stock frame hooks and timer uses into the same ownership checks as the build host. The artifact records `libraryState`, `clockAges` and write-only `profileAliases` separately. The checkpoint emitter still needs the corresponding lifetime and restoration adapters.

Compare the declaration paths to an independently generated report with `cargo run --locked -p ums-map --example verify_fields -- handlers.json report.tsv`. The comparison rejects missing or duplicate native paths, reports differences in both directions and checks external bank diagnostics separately. A path match does not establish type, codec or gameplay parity.

The `scriptStorage` section lists candidate fields, array dimensions, inferred handle types and bank diagnostics for enabled custom scripts present in the export and map-local includes. Ordinary editor variables and external mod declarations are outside this section. An empty list can be valid on a GUI-only map. The wizard reports the counts in its analysis JSON. The [shared storage pass](../rust/map/src/gui/storage.rs) resolves declarations in publication order and infers handles from calls before wrapper insertion. These entries describe storage requirements. Only the complete build and restore checks establish checkpoint coverage.

[The verifier](../rust/map/examples/verify_handlers.rs) reads the independently packaged map and parses the emitted Galaxy in both versions. It compares each worker ID, dispatch target and number of wait sites. It checks every parking call for a unique in-range continuation and a matching owner. Equal tables do not establish equivalent worker bodies or correct restoration of the whole world. The native CLI emits an intermediate module. Full Expanded map publication still uses the Python host for state discovery, adapter selection and final linking.

### Native handler comparison

R2989 compiled all twelve original archives through the standalone executable. Each output was checked with `verify_handlers` against the corresponding R2981 game archive. The verifier matched all 1,836 worker IDs, dispatch targets and wait limits, covering 9,388 distinct wait sites. No native handler report contained a `Blocked`, `Unsupported` or `CustomRisk` row. The field counts above belong to the full build only.

| Map | Workers | Verified wait sites |
| --- | ---: | ---: |
| Ultimate Boss Battles | 384 | 1,322 |
| Ice Baneling Escape 2 | 161 | 404 |
| Zombie Fallen | 26 | 43 |
| StarCraft Fortress | 27 | 854 |
| KSP 3 | 72 | 299 |
| Mercs | 219 | 698 |
| Star Party | 304 | 906 |
| Roleplaying | 422 | 4,126 |
| Mining Station | 37 | 108 |
| Unitazophobia | 75 | 396 |
| Zombie World | 73 | 129 |
| Probes vs Zealot 2 | 36 | 103 |

The Windows preview ran its packaged analysis on Mining Station and Zombie World. Their HTML and JSON reports included the worker and wait counts above. These checks used private maps and local dependencies. They did not run StarCraft II or exercise save and load during gameplay.

R2991 (commit `07f60f4f`) reproduced all twelve R2945 archive digests and the same R2928 field inventory. This run predates the shared editor binding pass and library constant import. It checks generated archives, not an in-game load.

The field comparison used R2994 for eight originals, R2998 for Ice Baneling Escape 2, Unitazophobia and KSP 3, and R2999 for Zombie World against the R2981 reports. Eleven inventories matched. Star Party had 1,367 matching paths and 30 missing anonymous control paths. This was an incremental compiler comparison across builds. Skipped provider entries and external bank references were checked separately from candidate fields. Ice Baneling Escape 2 matched 584 paths and 93 library diagnostics, including two deferred widget lifetimes. No in-game restore was measured.

R2995 (commit `caf9375d`) reproduced all twelve R2945 game archives after moving editor bindings into Rust. It predates the external widget projection.

R3001 compiled Star Party with indexed anonymous control registration. All 25 generated paths, owners and constructor names matched the reference in declaration order. The independently packed archive agreed on 304 workers and 906 wait sites. The field verifier matched 1,392 paths. One delayed label and four variant images were still absent. The native artifact records control ownership, constructors, effects and local transfers for subsequent lowering. These comparisons do not change the full-build Partial count.

R3006 compiled Star Party with the shared Rust delayed-label and image-branch pass. All 1,397 declared paths agreed with the independent R2981 inventory, including the five previously absent controls. The label callback, local, owner, child, effect list and the ordered variant branches also matched the R3002 report. The packed reference agreed on 304 workers and 906 wait sites. These checks cover compiler output. They do not measure in-game restoration or promote Partial fields.

The full R3006 native run matched 9,286 distinct per-map paths, 1,836 workers and 9,388 wait sites across the twelve R2981 references. Path comparisons include unused declarations and other diagnostics outside Supported and Partial. R3007 rebuilt the complete Star Party archive using the host and Rust extension. Its SHA-256 matched R2945.

R3002 exposed a signature regression on Unitazophobia. The field inventory matched, but a library layout route reached the UMS12 schema as a tuple where Recovery had supplied a list. Only three lines in MapScript differed, all carrying the Bindings19 fingerprint. The nested array test failed before the bridge correction and passed afterwards. The R3011 rebuild at `4fa379b0` matched the entire R2945 Unitazophobia archive byte for byte. No validation checks were disabled. This comparison did not load a player bank in SC2.

R3012 matched all 906 wait sites for Star Party but failed the stronger region function comparison. Five startup origins were present. Another 34 regions belonged to three registration batches. R3015 resolves both groups in order and includes 39 startup keys. All six wait-region functions matched the R2981 packed reference token for token, including forward and inverse ID lookups. The batch inventory contains seven handler bindings. This check covers region keys, not live event delivery after loading.

## Region listeners and visibility

The R3013 packaging run (commit `4f254b44`) matched the archive digests and field inventory for all twelve inputs. The R3017 subset (commit `c771c452`) matched both Star Party and Ice Baneling Escape 2. The full inventory still contained 8,993 Supported, 260 Partial, 22 PersistentMarker and three ExternalSkipped entries. No field was promoted by comparing generated code.

The native handler compiler resolves visibility ownership before it instruments region callbacks. A single owner supplies the vision wrappers in the map or an include. Source regions and final worker registrations must agree on callback order, arguments and event direction. Observed unions and live batches are recorded separately from candidate registrations. Restoring a circle requires a scalar trigger owner. The wait codec and replay code use the same startup numbering.

R3019 compiled Star Party with three revealer arrays and the wrapped circle constructor. All 42 foreground journal entries matched the reference in registration order (nine in the worker and 33 in its include), allowing for the outer event wrapper added at packaging. The independent handler check matched 304 workers, 906 wait sites and six region functions. The field comparison matched 1,397 paths. These are compiler checks. Event delivery, fog visibility, and repeated rollback still require game tests.

The `regionOwnership` section of `--compile-handlers` includes the vision lifecycle, observed registration indices, replay helpers and load checks. The module is intermediate output. The release packaging path still uses the host. To check a newly generated artifact against an independently built map, run the following from the repository root.

```powershell
cargo run --release --locked -p ums-map --example verify_handlers -- $artifact $referenceMap $archiveAdapter
```

R3023 exposed a difference in all six replay helpers. Native output was missing the observer wrappers and the union replay also needed table key routing. R3025 applied both existing passes before emission. All six bodies then matched without relaxing the comparison.

The check requires every emitted region helper body exactly once in the reference token stream. A missing replay section is an error. Rebuild old handler artifacts before running the new verifier.

## Native handler comparison across twelve maps

R3028 used commit `b30a3002` and independently packaged R2981 maps. The field verifier matched 9,286 paths with no missing or extra paths. The handler verifier matched 1,836 workers and 9,388 wait sites, including 30 region codec functions and six listener replay helpers. Both verifiers exited successfully on all twelve inputs. The comparison covers generated code and field identities. It cannot certify in-game event delivery or upgrade a Partial field to Supported.

The subsequent event migration uses the same Recovery tree and document projection for the Rust command and the packaging host. The serialized path replaces exact XML spans. The retained editor path resolves all element ordinals before editing, preserving object identity and avoiding shifts after removals. A computed duration receives a fresh parameter. Its expression stays at the original registration site and is evaluated only once.

The handler phase orders camera restoration and named window creation ahead of presentation replay. A separate continuation hook starts waiting workers after restoration. The camera plan is atomic across the main script, lowered workers and includes. A shadowed function, collision or invalid call inventory prevents publication of the camera edits.

## Startup selector verification

R3031 used the packaging path at `54eaee85` with the shared event and timer XML projection. All twelve archives matched R2945 byte for byte. The reports contained 8,993 Supported entries, 260 Partial entries, three ExternalSkipped entries and zero Blocked or Unsupported entries.

The standalone handler compiler now records `keyInputs`, `unitInputs` and `namedInputs`. Use a matching build of `verify_fields` with freshly generated artifacts. Missing tables are an error even when the map has no selectors. A field path alone cannot establish that the same key, unit or named region was registered.

For each selector, the verifier compares the trigger, callback, ordinal and operands with a separate Expanded report. For named inputs it checks the ordered region ID list, event count and digest of the original labels and directions. Reordering two subscriptions changes the digest even if their handler and names are identical. These checks complement the runtime checks for missing snapshots, changed owners and changed region identities.

R3045 checked all three maps with these selector types in the R2981 reference set. Station matched one unit selector, Zombie World matched one key selector and Probes vs Zealot 2 matched two ordered named-region sequences of 68 and 67 registrations. The native startup inventory assigned each sequence to the expected callback. Field and handler comparisons matched 1,415 paths and 340 wait sites across the three maps.

## Timer window evidence

The handler artifact contains the shared Recovery window plan in `fieldInventory.timerWindows`. It distinguishes constructor candidates, record members, private countdowns, disconnected actions and layouts whose clocks are present at startup. The final timer set includes accepted library readers. A listener with even one unavailable or retired timer loses its startup proof. The artifact records these exclusions in `rejectedTimerListeners`.

The field verifier checks emitted timer receipts against this plan, including constructor bodies, window clocks and layouts, unused slot extents, callback targets in registration order and library clock readers. A candidate alone cannot prove a runtime codec. Generate a fresh artifact when changing either the compiler or the evidence schema.

R3050 matched the reference receipts for three KSP timer windows, both Zombie Fallen layouts and its disconnected window array, and the Ice Baneling Escape 2 library clock reader. These are compiler checks. They do not measure display timing or engine event order.

## Trigger transfers and library references

The standalone compiler writes three ordered phases per trigger in `triggerPlan.steps`. The selection pass resolves all scalar owners before assigning array dispatch slots. Both the packaging bridge and standalone compiler use the same dispatch rules and library callback guards. A nullable library reference requires a nonempty set of targets. Each target must match the emitted startup callback before the compiler can confirm the reference. The alias shares its owner's refresh registration and stores a separate ordinal for save and restore.

Run `verify_fields` against the independent report to compare trigger paths and receipts, including their multiplicity. Run `verify_handlers` against the packed map to check each key and statement in its actual phase. Library guards must appear exactly once inside `UMS_AutoCheckFields`. A successful report comparison alone cannot establish that the generated script applies the state.

R3045 and R3047 together checked the twelve reference maps before adding the trigger transfer comparison. They covered 9,286 paths, 1,836 workers, 9,388 wait sites, 30 region functions and six replay helpers. In the first six-map comparison with the stronger verifier, R3057 matched Station, Zombie Fallen, KSP, Mercs and Unitazophobia. Ice Baneling Escape 2 exposed a dropped set of library targets affecting one startup owner and its alias. These checks measure compiler parity only.

R3063 restored the missing target set and matched 408 trigger receipts and 584 field paths on Escape. All 404 wait sites and nine replay helpers matched the separately packaged map. Zombie Fallen also matched on the repeat run. The two corrected receipts restore parity with the existing compiler. They do not reduce its outstanding Partial count.

## Placed region aliases

The compiler rechecks immutable region references against the linked library and map sources. An alias needs an exact match between the canonical target list, the assignments that the AST can prove, and the set of available placements. The ordinal alone is insufficient because another valid ordinal can address the wrong region. The save path also writes an independent origin witness. Preflight checks both values before restore.

R3074 matched the 30-target alias on Ice Baneling Escape 2. The report verifier checks the path, target order and transfer inventory. The packed verifier checks the save, preflight and restore statements. The separate codec simulation exercised null, two placements, fresh objects and tampered ordinals over 100 cycles. This evidence does not establish in-game visibility or event delivery order.

## Trigger comparison across twelve maps

These are cumulative standalone compiler comparisons against independently packaged R2981 scripts. Each artifact was checked with a verifier for its schema. After adding region alias output, older artifacts lack that section and require their original verifier or a fresh build. The new region comparison ran separately on Escape. Roleplaying needed a new build because the initial compiler missed a screen button passed through a never-called action. The repeated comparison included the original and linked AST checks.

| Map | Run | Field paths | Trigger transfers |
| --- | --- | ---: | ---: |
| Ultimate Boss Battles | R3067 | 1,423 | 779 |
| Ice Baneling Escape 2 | R3074 | 584 | 368 |
| Zombie Fallen | R3063 | 753 | 135 |
| StarCraft Fortress | R3067 | 182 | 124 |
| KSP 3 | R3057 | 315 | 148 |
| Mercs | R3057 | 892 | 396 |
| Star Party | R3067 | 1,397 | 458 |
| Roleplaying | R3076 | 1,645 | 514 |
| Mining Station | R3057 | 145 | 100 |
| Unitazophobia | R3057 | 680 | 195 |
| Zombie World | R3067 | 304 | 206 |
| Probes vs Zealot 2 | R3067 | 966 | 435 |
| Total | | 9,286 | 3,858 |

The combined comparisons covered 1,836 workers, 9,388 wait sites, 30 region functions and 25 replay helpers including 19 dispatch tables. Each trigger transfer is one field plan with separate refresh, save and restore phases. A matching plan may still have the same limitations as the packaged reference. The stricter default-handle verifier also checked Escape and Roleplaying against the AST evidence for vacant handles and sentinel readers.

## Empty controls and dialogs

The standalone compiler selects empty UI slots from Recovery evidence and the same declaration policy used by the packager. It preserves dimensions when lowering an empty handle to an integer. A verified external owner takes precedence over a local default. The artifact records complete save and restore loops, including any preflight statements, in `emptyUI`. The packed verifier indexes bank keys within each phase, then checks the surrounding statements and loop bounds.

For changes confined to the storage emitter, replay a previously compiled inventory against the independent report and game copy.

```powershell
cargo run --locked --release -p ums-map --example replay_empty_ui -- handlers.json report.tsv map_UMS.SC2Map sc2-mcp-archive.exe
```

Replay is read-only. It reuses declarations and AST evidence and runs the same field and packed-script checks for empty UI slots. Regenerate the inventory whenever the map, providers, compiler settings, AST analysis or ownership rules change. An older artifact with library diagnostics and no external ownership table must be rebuilt. A replay with zero eligible fields gives no evidence about live controls.

R3086 matched nine empty slots in Zombie Fallen, three in KSP and eighteen in Roleplaying. R3055 separately packaged all twelve maps at `e9332f95` with 8,993 Supported, 260 Partial, three ExternalSkipped, zero Blocked and zero Unsupported. All twelve packages matched R2945 byte for byte. R3081 repeated the package comparison for Escape after the region changes and also matched. No gameplay claims follow from these comparisons.

## Private defaults and mutable tables

The linked dialog pass collects default-only paths from the sole include that owns destructive calls. An external reference to the containing record disqualifies a member even if the second source never spells its full path. This proof survives when no live constructor needs rewriting. The pass never assigns a recreated control to a slot proven empty.

R3084 matched 11 field inventories. Star Party failed on an unpropagated private record member. R3101 repeated Star Party with the corrected projection and matched all 1,397 fields, eight default slots, 304 workers and 906 wait sites. Taken together these runs covered 9,286 paths and 9,388 wait sites on twelve maps. They used different compiler revisions. They do not measure changes to Partial counts.

The handler artifact also carries two independent tables.

- `fieldInventory.tables` records global literal declarations and numeric key families. Check binding, capture and the ordered family implementation against the game copy. R3096 on Boss matched 18 literal keys and 11 families.
- `fieldInventory.userData` resolves typed writes against SDK signatures and local GameData. Dynamic selectors and resets retain review diagnostics. Check the ordered cell list, helper routines and commands in save, preflight and restore. R3105 matched ten cells in Zombie Fallen and one in Zombie World.

Use artifacts generated with the corresponding schema. Earlier JSON files without these plans cannot verify them. The packaged references for these checks came from R2981. A successful comparison establishes agreement with the reference script only.

## Typed value transfers

The native handler compiler uses one declaration inventory for value transfers, empty UI slots and trigger dependencies. The inventory includes editor pins, script exports, unused members, integer handle hints and XML layout paths. Imported paths yield to local declarations. Recovery also traces selection references to their control arrays before the sparse array pass. Board IDs and control selections cannot use the plain integer codec.

`typedValues.types` maps each selected path to its resolved type. `typedValues.steps` records dimensions, complete save and restore loops and their preflight code. Empty UI slots use the same loop emitter with separate ownership evidence. Run both checks against a separate build of the same original map.

```powershell
cargo run --release --locked -p ums-map --example verify_fields -- $artifact $referenceReport
cargo run --release --locked -p ums-map --example verify_handlers -- $artifact $referenceMap $archiveAdapter
```

The first check compares typed paths and types in both directions. The second matches the generated statements in the corresponding Galaxy functions and rejects duplicate ownership. These checks cover what the scripts store. They cannot establish that an engine object survives a reload or that every effect of a trigger is observable.

### Packed comparisons R3120

The same two verifiers checked twelve native handler artifacts against independent R2981 packages and reports. The initial R3111 run found two incorrect ordinary fixed transfers in Escape. Their values depend on a library timer. The compiler now uses the relative age codec in all three phases and validates the clock identity and array width. R3120 uses the corrected R3119 artifact for Escape, R3118 for Fallen and Unitazo after sharing the declaration policy, and R3111 for the other nine. The compiler selected 3,517 ordinary values and two provider timestamps. Array counts refer to declarations, including multidimensional declarations once each.

| Input | Paths | Typed transfers | Arrays | Rank 2+ | Empty UI | Wait sites |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Boss | 1,423 | 346 | 210 | 50 | 44 | 1,322 |
| Escape | 584 | 181 | 133 | 25 | 0 | 404 |
| Fallen | 753 | 499 | 311 | 39 | 9 | 43 |
| Fortress | 182 | 46 | 36 | 8 | 0 | 854 |
| KSP | 315 | 101 | 29 | 2 | 3 | 299 |
| Mercs | 892 | 424 | 169 | 22 | 5 | 698 |
| Party | 1,397 | 630 | 237 | 11 | 8 | 906 |
| Roleplay | 1,645 | 565 | 382 | 77 | 18 | 4,126 |
| Station | 145 | 13 | 0 | 0 | 0 | 108 |
| Unitazo | 680 | 259 | 138 | 0 | 40 | 396 |
| World | 304 | 84 | 61 | 0 | 0 | 129 |
| Zealot | 966 | 371 | 144 | 10 | 12 | 103 |
| Total | 9,286 | 3,519 | 1,850 | 244 | 139 | 9,388 |

These are compiler comparisons across revisions. They do not update the packaging coverage count or test gameplay.

## Reusing Recovery queries

The native compiler and the transitional host accept `UMS_AST_CACHE`. Leave it unset for memory-only caching, set it to `off` to skip caching, or use a private directory outside the map and its dependency roots. Cached results can contain source text. Do not share this folder with untrusted writers.

```powershell
$env:UMS_AST_CACHE = Join-Path $env:LOCALAPPDATA 'UniversalMultiSave/Recovery'
```

The native cache groups executables by the Recovery host source digest, dependency lock, target, toolchain and build configuration. Rebuilding the wizard or changing downstream Rust analysis, projection or Galaxy emission can reuse Recovery answers. These passes run on every invocation. Only the raw VM response is cached. A host change starts a fresh namespace. Older per-executable caches stay separate. A query also depends on the loaded Recovery bundle, operation and typed arguments, including supplied scripts. Only successful results from eligible large queries reach disk. Incomplete records are treated as misses. This cache does not store a finished map or a player checkpoint.

R3153 measured the Station handler compiler at 19.89 seconds cold and 4.99 seconds warm. A different CLI executable built with the updated wizard (R3158) reused the same Recovery namespace in 2.78 seconds. All three handler JSON files had the same SHA-256 digest. Parallel map work varied during these runs, so these numbers demonstrate reuse on this input only.

In R3114, two separate processes compiled the Station handler inventory in 13.96 seconds with an empty directory and 2.32 seconds on the next run. Both outputs matched the uncached R3111 artifact byte for byte. These timings cover handler compilation on one machine.

## Native completion check

R3123 rebuilt Station and KSP from the staged native completion pipeline. The two packed archives matched R2945 byte for byte. Station retained zero Partial entries and KSP retained 20. Both had zero Blocked and Unsupported entries. The export regression test also rejects a missing placed-unit listener before opening the destination. These checks cover packaging and handler wiring. Gameplay and the remaining ten maps were outside this run.

## Placed listener checks

R3126 replayed the shared Rust ownership filter against the original event facts and unit manifests in twelve existing handler artifacts (R3111 with the R3118 Fallen and Unitazo and R3119 Escape updates). All 94 retained subscriptions matched in source order, including multiplicity. The independent R2981 reports matched 9,286 fields. The packed scripts matched 1,836 worker entries and 9,388 wait sites. Listener matching checks the artifact against its input facts. It does not measure event delivery in SC2.

R3127 also rebuilt Station with the typed startup and completion inputs. Its archive matched R2945 byte for byte. Run the new negative checks with `cargo test -p ums-map --example verify_handlers` and the matching bridge with `python src/tests/test-placed-events47.py` from an environment with `src` on PYTHONPATH.

## Native presentation and timer transfers

The compiler resolves integer handle hints before choosing the value, clock or presentation emitter. The `media` section holds sound, actor, cutscene and objective statements. `countdowns` holds timers and timer windows. Each step records the path, array dimensions and generated capture and restore code with preflight checks. The wizard exposes the smaller `Compiled transfers` summary in the offline analysis tree.

A registration can own the window only when its bind, lookup and replacement agree and the record stays private. A missing window can be recreated during `UMS_AutoPrepareFields`. Idle fields carry explicit bank markers. Invocation-owned actor arguments and scene repaint slots have their own lists to prevent a second writer. A missing actor owner or ambiguous lifetime remains visible in diagnostics. A generated transfer does not certify playback timing or animation phase.

For a change to timer emission alone, reuse existing evidence with the offline replay tool. The input must contain the complete declaration inventory, startup timer set, original window analysis and lowered sources. Recompile after changing any of those inputs.

```powershell
cargo run --locked --release -p ums-map --example replay_clocks -- handlers.json report.tsv packed.SC2Map sc2-mcp-archive.exe
```

The verifier reconstructs observer calls only on compiler-generated statements. It leaves the packed reference untouched and compares each complete loop inside its required function. A missing observer, repeated statement, changed timer owner or transfer moved to another phase fails the comparison.

### Twelve-map comparison R3134

The R3132 compiler processed all twelve inputs. The first World artifact exposed a window already owned by a countdown registry. R3133 rebuilt World after adding the registry proof. R3134 compared the resulting eleven R3132 artifacts and one R3133 artifact against independent R2981 reports and packed scripts. Offline timer replay also ran on the twelve R3128 inputs.

| Input | Timer and window fields | Sound, actor, film and objective fields | Prepare statements |
| --- | ---: | ---: | ---: |
| Boss | 1 | 5 | 1 |
| Escape | 2 | 0 | 2 |
| Fallen | 7 | 0 | 6 |
| Fortress | 2 | 1 | 2 |
| KSP | 7 | 9 | 7 |
| Mercs | 6 | 2 | 6 |
| Party | 0 | 17 | 0 |
| Roleplay | 4 | 5 | 4 |
| Station | 0 | 3 | 0 |
| Unitazo | 6 | 11 | 6 |
| World | 0 | 0 | 0 |
| Zealot | 23 | 0 | 23 |
| Total | 58 | 53 | 57 |

The 111 direct transfers include 43 timers, 15 timer windows, 26 sounds, 13 actors, seven cutscenes and seven objectives. One idle window needs no preparation. The comparison separately accounts for one invocation parameter, one repaint-owned actor and one registry-owned window. The full declaration comparison matched 9,286 fields. The dispatch check matched 1,836 workers and 9,388 wait sites. The listener check matched 94 subscriptions.

R3137 rebuilt KSP through the hosted packaging pipeline. The archive matched R2945 byte for byte with 20 Partial entries. R3138 ran the native Windows wizard smoke check on Station and inspected both report files. The wizard reported 37 workers, 108 wait sites and three objectives. No game session was run. The comparison does not change any field verdict.

## Dialog planning and XML anchors

R3141 rebuilt two original maps with the Rust scalar dialog planner in `1a527248`. Both the packed SC2Map and the complete TSV report matched R3055 byte for byte.

| Map | Stock placements | Staged placements | Partial | Blocked | Unsupported |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mining Station | 22 | 0 | 0 | 0 | 0 |
| Roleplaying | 236 | 29 | 5 | 0 | 0 |

Commit `9b3e1161` separately rejects contradictory XML anchors before checking callback ownership. The original Recovery trees contained one stock array and three attachments in Ultimate Boss Battles and one array in Star Party. Neither tree contained conflicting facts for these bindings. Automated tests exercised conflicting and identical duplicate facts, reversed input order, missing anchors and reuse of control IDs. These two maps received an AST check only in this pass. No game session was run.

## Native XML control compilation

R3152 compiled handler artifacts from all twelve original inputs using the Rust CLI. R3155 compared the fields against R3055 reports and the phases against Galaxy extracted from those independently packaged archives. R3160 repeated the comparisons with verification of the shared XML helper bodies, including data-table journal rewriting.

Across twelve inputs the comparison matched 9,286 field paths, 1,836 workers, 9,388 wait sites and 94 placed listeners. The XML pass applies to four of the inputs.

| Input | XML control fields including attachments | Binding rules | Additional checks |
| --- | ---: | ---: | --- |
| Ultimate Boss Battles | 14 | 25 | Sparse button array, three attached controls and nine positioned frames |
| Star Party | 7 | 11 | Six positioned frames and one sparse button array |
| KSP 3 | 2 | 2 | Authored placement, visibility and fade journals |
| Unitazophobia | 16 | 16 | Fifteen external bindings, including two projected from a mixed record |

An array has one storage field and can have several XML rules. An attached child has a field but no independent XML rule. The verifier compares the complete ordered Galaxy branches and checks the multiplicity of each rule separately. A control that cannot be bound after bulk destruction is reported as deferred.

The CLI artifact now carries shared Galaxy module sources alongside per-array helpers. The wizard report lists emitted XML control paths and unresolved issues without embedding generated code in the summary. The batch comparison used the handler artifacts from before the module sources were embedded. The verifier derived the required modules from the same binding evidence. R3162 repeated the wizard smoke test and both CLI comparisons for KSP 3 with the embedded module sources. The batch does not replace full Expanded map packaging, loading in SC2 or measuring Partial reductions.

## Native region transfers (R3172 / R3174)

The standalone Rust handler compiler now emits region capture, preflight and restore steps. It uses the same placement and startup key space as suspended workers. A library alias and a shared union have their own owners. Neither receives a second generic write. When a placed ID is absent from the manifest, the compiler requires matching constructor sites in the source and a unique executable component before wrapping the constructor result.

All 12 handler compilations passed both comparisons against independent R3055 reports and packed Galaxy. The checks matched 9,286 declaration paths, 1,836 workers and 9,388 wait sites. Of 79 region fields, 77 use field transfers, one uses the imported alias codec and one belongs to listener replay. The verifier checks owner multiplicity, diagnostics, transfer phases, scope membership, forwarded arguments and mixed rectangles. It compares constructor arguments and declarations in the packed include as well as the main script.

Two mixed rectangles in Star Party retain Partial status. Their geometry checks do not prove restoration of external effects on camera bounds, playable area, terrain and visibility. These comparisons do not measure gameplay or a reduction in the overall Partial count.

## Visibility checks (R3175)

Run `verify_fields handlers.json report.tsv` to compare grid order, source recipes, timed and table hooks, and camera observer counts. Pass the same independent report as the fourth argument to `verify_handlers handlers.json packed.SC2Map adapter.exe report.tsv` to check the packaged vision transaction, including preflight, capture, commit and readback. Omitting the report skips this additional transaction check.

All 12 R3172 artifacts passed against R3055. The comparison covered 14 revealer fields and 132 camera sites across seven maps with camera bounds changes. The test checks generated code. It cannot confirm what each player actually sees after loading.

## Native child controls and dispatch (R3194 / R3195)

The standalone compiler joins Recovery constructor candidates with the emitted worker receipts. [Dialog families](../rust/map/src/coverage/handlers/dialog_families.rs) select one owner per child before emitting capture, preflight, preparation and readback. [Binding evidence](../rust/map/src/coverage/handlers/dialog_bindings.rs) checks constructor cursor ownership, list journals, wildcard listeners, delayed clicks and selector arrays. Active-player captions are split from the parent recipe to prevent double creation.

Across twelve inputs the compiler emitted 356 child transfers, 223 window constructors and 177 private retirement helpers. The packed comparison checks the executable tokens of these helpers and the corresponding child operations in their transaction phases. The TSV comparison checks field identity and the builder and event evidence for those children. This includes 92 typed builder records. A separate negative test changes a delayed target or duplicates the handler and requires verification to fail.

The comparison uses existing R3055 archives. Twelve include-owned windows are routed to registered factories and two shared siblings are outside the scalar pass. Their full native runtime integration remains pending. These results provide no new in-game rollback measurements or changes to the Partial total.

## Shared window factories (R3205 / R3206)

[Shared UI](../rust/map/src/coverage/handlers/shared_ui.rs) joins constructor sites, broadcast owners and per-seat aliases before allowing retirement. The [attached button pass](../rust/map/src/coverage/handlers/shared_ui/attached.rs) also checks that the anchor is a unique label outside its parent's replay interval. A missing event route prevents publication of the entire button suffix.

Unitazophobia exercised 72 shared factories. These comprise 64 constructor-family members, four attached buttons and four active captions. The comparison checks the compiled constructor and the applicable transaction fragments, including the six window validators. The field verifier requires agreement between the shared factory inventory, emitted transfers and reference diagnostics. R3205 compiled handlers for all twelve inputs and R3206 matched 9,286 field identities against R3055. This exercise covers the standalone handler artifact. End-to-end assembly and gameplay verification remain separate.

## Private UI factories (R3236 / R3239)

The standalone handler compiler now joins Recovery declarations and control
publications across one editable include. It projects each replay fragment
through the parser again, checks relative window ownership by connected
component and uses the existing Galaxy planners for array slots, loop
payloads, texture layers and callbacks. An incomplete or cyclic dependency
cannot publish an independent child constructor. Dynamic assignments keep
their index expressions. Named indexed families register after assignment.

Star Party matched all 1,397 field paths in the R3055 reference. The UI
comparison matched 258 report rows, including 176 scalar constructors, 33
indexed recipes, 25 delayed controls, ten loop repairs, five layer rows,
three payloads, two relative windows, three borrowed handles and one borrowed
replay. The archive comparison also matched all 176 constructor bodies and
121 ordered claim expressions in the include. A matching inventory does
not establish gameplay support or change the Partial count.

R3240 emits the factories and layer guards through the common Galaxy module
planner. R3242 compared the emitted functions with the R3055 archives,
including both layer guards on Star Party. Three deliberately altered copies
failed verification as expected after removal of a constructor, replacement
of a claim key and removal of a relative window link.

| Input | Matched paths | Workers | Wait sites |
| --- | ---: | ---: | ---: |
| Ultimate Boss Battles | 1423 | 384 | 1322 |
| Ice Baneling Escape 2 | 584 | 161 | 404 |
| Zombie Fallen | 753 | 26 | 43 |
| StarCraft Fortress | 182 | 27 | 854 |
| KSP 3 | 315 | 72 | 299 |
| Mercs | 892 | 219 | 698 |
| Star Party | 1397 | 304 | 906 |
| Roleplaying | 1645 | 422 | 4126 |
| Mining Station | 145 | 37 | 108 |
| Unitazophobia | 680 | 75 | 396 |
| Zombie World | 304 | 73 | 129 |
| Probes vs Zealot 2 | 966 | 36 | 103 |
| Total | 9286 | 1836 | 9388 |

All twelve handler inventories matched the reference path sets in both
directions. The counts measure static transfer checks. The Expanded packaging
pipeline and in-game checkpoint replay require independent testing.

To check the standalone handler artifact against an independently packaged
map, use PowerShell 7.4 or newer for byte-preserving stdout redirection.
Run from the repository root with the executable paths, map, adapter,
reference, report and scratch directory set for the local checkout.

```powershell
cargo build --locked --release -p ums-map --bin ums-map --example verify_fields --example verify_handlers
if ($LASTEXITCODE) { throw "Build failed" }
$env:UMS_AST_CACHE = Join-Path $scratch "queries"
$artifact = Join-Path $scratch "handlers.json"
& $compiler --compile-handlers $map --compiler-data src/ums_scenario --adapter $adapter > $artifact
if ($LASTEXITCODE) { throw "Handler compilation failed" }
& $verifyFields $artifact $report
if ($LASTEXITCODE) { throw "Field comparison failed" }
& $verifyHandlers $artifact $reference $adapter $report
if ($LASTEXITCODE) { throw "Archive comparison failed" }
```

## Indexed UI transfers (R3246 / R3248)

The standalone compiler joins include-local AST constructors to bank fields
by declaration, parent and array layout. Each family shares one generation
and sibling repair policy. Subscription proofs require the owning trigger
and callback. The verifier compares emitted field loops to the corresponding
functions in the packed reference, after linking observer calls.

Star Party supplied 33 indexed fields across three windows, including 25
anonymous controls. All 457 private UI report rows matched. The comparison
covers capture, preflight, preparation, readback and, for controls, refresh,
key rebinding and fade dispatch. One dynamic caption still lacks a complete
property proof. Mutating a readback call in a scratch artifact caused the
archive verifier to reject the affected field in UMSX_Prepare.

Across 12 original maps the standalone runs matched 9,286 fields, 1,836
workers and 9,388 wait sites against R3055. These comparisons do not measure
gameplay or establish end-to-end standalone Expanded packaging.

## Private window and control transfers (R3256 / R3257)

The standalone compiler now binds literal cells and loop-generated children
to the same Rust transfer emitter as indexed families. It resolves private
callback and list evidence before selecting a property profile. Window
placement dependencies require independent checks on every child. Replay
uses the original sibling groups and checks the generation of borrowed
controls before reusing a handle.

The Star Party comparison covered 176 scalar or fixed-cell constructors,
10 loop repairs and 5 layered fields. The packed reference matched 191
capture, preflight and preparation fragments each, 190 readbacks and 148
position and fade bindings each. In total 1,195 private UI report rows
matched, including the earlier indexed families. Separate negative cases
broke a scalar constructor and a loop readback. The verifier reported the
corresponding field and phase in each case.

A mixed dialog array still uses several ownership strategies. One literal
cell has a constructor but lacks a complete window profile, so the compiler
does not claim full readback coverage. A matching reference does not prove
that this window or a dynamic caption survives every game transition.

## Retained slots and worker images

The Rust handler compiler now separates constructor ownership from a live
reference. Recovery joins writes, retirement sites and sibling claims before
adding guards to an include. For mixed arrays the empty-slot pass skips
occupied cells. Panel children follow their parent and recorded row order.

Star Party supplied 62 retained transfers, including 22 vacant slots, plus
30 fade bindings and six panel repairs. The verifier compares the emitted
slot operations, panel links, preflight checks and verification routines with
the packed reference. The private UI comparison now covers 1,306 report rows.

A separate Recovery query checks worker-created images against the map and
its includes. It requires a literal constructor, a single writer for each
handle, a surviving parent and direct worker-owned destroy statements.
The worker releases its key on destruction. Restore can recreate the image
without running the gameplay callback. Identity checks are inline. This
does not establish independent readback of every rendered property.

These comparisons measure the Rust port against existing archives. They do
not measure gameplay or reduce the reference Partial count.

## Live control ownership and constructor replay

The native handler path uses the original Recovery tree to resolve a
control's parent and selectors. Imported functions can refine cursor
effects only when the second analysis preserves the original writers and
registrations. Constructors that publish the child themselves are analyzed
in the project parser. A split child must have independent allocation
evidence. The lowered script is checked again before inserting handoffs.

Across the twelve R3055 archives, R3288 matched 398 live parent bindings
and 375 native control types. The other 23 have parent guards only. The
comparison includes four mixed-array ranges, six branch-owned fields,
41 guarded cursor bindings, 14 checkbox routes and 34 handoff writes in
eight displaced button arrays. The two additional window factories
reconstruct 21 startup fields and 17 named form children respectively.

The field verifier compares the evidence as a multiset. The archive
verifier checks save and prepare guard tokens, the complete window helper
definitions, assignment destinations and the packed ownership graph.
These checks do not cover every property transfer or simulate a running
client. Expanded publication still requires the existing build driver.

## Window graph and selected UI references

The native handler compiler retains both the declaration shape for dependency
analysis and the full selector path for bank transfers. Dedicated constructors
own their windows. The remaining typed controls resolve to window declarations
through checked axis projections. Borrowed selections use a separate pass so
the player index and the selected cell indices remain independent.

R3296 compares the graph against 257 child edges and 41 window roots in R3055.
The Zombie Fallen fixture contains three control selections and two dialog
pages. The packed verifier checks capture, preflight, rebinding, helper bodies
and readback calls. Replacing the first owner axis with the second in a copy
of the plan failed verification in `UMS_AutoPrepareFields`.

This checks generated fragments against existing packed scripts. It does
not certify unrelated control properties or gameplay after loading.

## Projected control properties and events

R3300 uses the Recovery allocation and effect tables to join listeners, owner
axes, sampled properties, layout anchors and delayed clicks. A trial pass checks
reverse-ordered sibling groups before admitting a relative placement. The
planner consumes field indices directly and shares its property rules with
the existing compiler.

R3304 compared 570 evidence rows and matched the save fragment, bank preflight
and post-load probes of 255 controls against the R3055 scripts. These comprise
140 in Boss, 48 in Zombie Fallen, 35 in Probes vs Zealot 2, 17 in Mercs and
15 in Unitazophobia. Deleting the readback code for the difficulty button in
a copy of the Zombie Fallen plan caused verification to fail at that field.

Two projected controls still lack proof. One has an unresolved relative
position and one has listeners outside the verified click routes. Constructor
controls have a separate lifecycle. These counts describe the projection pass
only and do not reduce the outstanding Partial total.

## Constructor controls and cursor ownership

R3307 resolves startup dependencies and borrowed layout anchors before the
builder pass. The pass uses the same slot boundaries for mixed arrays as the
owner planner. It joins typed controls, selections, constructors and click
routes before generating preflight and readback probes.

R3308 matched all 178 builder records across 12 packed references. The 92
child records and 86 split controls share the builder planner. The split path
emitted 117 transfers including 17 decorations and 14 form checkboxes.
The verifier compared capture, bank validation and post-load probes. The
41 cursor ownership records also matched. Substituting a different parent
in the hero selection button readback failed at `UMSX_Prepare`.

These checks compare fragments with the R3055 packed maps. Native end-to-end
packaging and in-game rollback remain separate checks.

## Startup windows and bank validation

R3312 joins the startup trigger, window construction, roster, clock and
child-effect evidence before generating dialog transfers. Projected cells
require exact indices. Bounded factories also require matching type intervals
and constructor tokens. Atomic families retire future children together.

R3316 compared 47 window slot scans and their save, prepare and restore
fragments with the 12 R3055 packed references. These included 14 fixed
windows and three atomic families. One family uses a one-shot clock.
Removing the first bounded guard from a copy of the KSP plan exposed a
suffix match in the initial verifier. It now reconstructs the required
guards from the roster and dimensions before matching the packed tokens.
The edited plan failed and all 12 intact plans passed.

This comparison covers generated code. It does not exercise the SC2 engine
or prove that all visual properties can be recovered in a new game.

## Live control array boundaries

The native handler plan emits complete registration and preparation loops
for each live control. The archive comparison requires exactly one matching
loop per phase and checks that every ownership edge has both phases.
Projected and constructor-backed captures use the same loop emitter. It
keeps the array bounds, bank key and property writes together.

R3317 matched 398 live bindings across the 12 reference archives. In a
negative test, increasing the saved difficulty button array bound by one in
a copy of the Zombie Fallen plan caused the verifier to reject that field
in UMS_AutoSave. The original archive remained untouched.

R3320 compared the complete capture loops for 255 projected and 117
constructor-backed fields across all seven maps with live bindings. The
remaining 26 bindings have no capture coverage in these two groups.

## Reproduction

Build the matching native extension, place it in the source checkout, and supply independent original maps with distinct stems. Use a fresh output directory for each run. Keep the same dependency roots and build options as the baseline. A subset requires its own reference inventory because the full baseline checks the complete map set.

```powershell
$maps = Get-ChildItem -LiteralPath $inputDirectory -Filter '*.SC2Map' | Select-Object -ExpandProperty FullName
python tools/batch_recovery.py --jobs 2 --cache $cache --out $output --baseline $baseline @maps
```

Compare the two manifests by map name and verify the actual archive digests. The test maps and player data stay outside the repository.
