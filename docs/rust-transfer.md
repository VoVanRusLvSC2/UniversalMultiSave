# Field transfer in the expanded compiler

The native Windows preview builds a subset of Expanded maps with Rust and the bundled Recovery JavaScript frontend. The reference builder still uses Python for orchestration and parts of the analysis. Only the generated Galaxy runs in StarCraft II.

## Native Windows preview

See the [portable build experiment](native-expanded-preview.md) for all twelve map results and remaining limitations.

Build the [Win32 wizard](../rust/map/src/bin/ums-wizard/desktop.rs) from the repository root in PowerShell. Use a new destination directory. Keep the executable, archive helper, mod, and Recovery assets together.

```powershell
.\src\build_setup.ps1 -Output .\native-preview
.\native-preview\UMS-Setup.exe
```

Drop an editable map onto the window and choose **Analyze map** to inspect the source tree and [compile its handlers](expanded-editor-verification.md#standalone-handler-compilation). **Build Expanded** attempts to compile both handlers and field transfers. A successful analysis alone does not guarantee a build. When a transfer is missing, the compiler reports the reason and stops before publishing a map. The secondary world-only action is a separate mode with limited coverage. The preview also supports repacking and recovery from a matching backup.

The equivalent command in a portable installation is

```powershell
.\native-preview\ums-map.exe --prepare .\Example.SC2Map --expanded
.\native-preview\ums-map.exe --check-startup .\Example_UMS.SC2Map
```

[Native linking](../rust/map/src/coverage/handlers/native.rs) consumes the same Recovery session as handler compilation. It orders field transfers, binds worker state and lifecycle hooks, and links the resulting script with the staged GUI. The native schema has a separate signature. Use a disposable map and separate test banks. Startup validation checks the packaged entry point. In-game rollback requires separate testing.

The [shared Rust entry point](../rust/map/src/cli.rs) keeps the wizard compatible with `UMS-Setup.exe --prepare` (Expanded by default). For `ums-map.exe`, choose `--expanded` or `--basic` explicitly. Use `--dependency` for directories searched during analysis and `--local-mod` to include an installed dependency in the generated project. The two options have different effects on DocumentInfo.

### Comparing two builds

```powershell
.\native-preview\ums-map.exe --compare-reports .\before\report.tsv .\after\report.tsv
```

[Report comparison](../rust/map/src/report_diff.rs) joins by declaration path and type. Check missing fields separately from additional entries, downgrades and resolved fields. New storage can increase the total without degrading an existing transfer. A duplicate verdict or a report with no field verdicts fails comparison.

### How UI state reaches the bank

[Scheduling](../rust/map/src/coverage/handlers/native/schedule.rs) matches the Recovery declarations with ownership proofs. Each array family keeps its indices. A library may supply its own field projection. The scheduler records unused declarations only when the declaration analysis proves that they have no executable uses. A missing transfer is a build error.

[Phase verification](../rust/galaxy/src/transfer/pipeline.rs) retains the generated line boundaries of each phase. Dense XML controls, panels, recreated dialogs and private seat histories check their transfer against the corresponding phase after local renaming. Required preflight and readback blocks must also be present. These checks cover emitted code. A full rollback in the engine is a separate test.

The [field report](../rust/map/src/coverage/handlers/native/receipts.rs) feeds the selected clock, window, board and objective transfers into the shared value policy. Declaration names alone cannot prove restoration. A specialized lifecycle verdict takes precedence over a generic value description.

The [UI router](../rust/map/src/coverage/handlers/native/ui.rs) uses one precedence order for type selection and phase emission. The schema includes the selected UI codec because the same Galaxy integer may need a different record after a change to its constructor. The transfer pipeline runs refresh, capture, restoration and preparation with separate ordering for preparation.

| Evidence | Native implementation | Validation |
|---|---|---|
| Scalar and indexed factory instances | [Registered families](../rust/map/src/coverage/handlers/native/registered.rs) | Match expanded slots to their original owner and verify captured links |
| Named windows and their children | [Builders](../rust/map/src/coverage/handlers/native/builders.rs) and [ownership projections](../rust/map/src/coverage/handlers/native/projected.rs) | Restore the parent first and retain the proven sibling order |
| Shared frames and anonymous parents | [Shared UI](../rust/map/src/coverage/handlers/native/shared.rs) | Validate the factory, host and retirement rules |
| Startup phases and image arrays | [Staged controls](../rust/map/src/coverage/handlers/native/staged.rs) and [image cells](../rust/map/src/coverage/handlers/native/image_cells.rs) | Check publication sites, copies and delayed frame assignments |
| Consecutive dialog and image allocations | [Image pairs](../rust/map/src/coverage/handlers/native/pairs.rs) | Match both handles to one constructor. Verify the journal against the linked script when the write sequence is known |
| References into existing lists or pages | [Selections](../rust/map/src/coverage/handlers/native/portraits.rs) and [clicks](../rust/map/src/coverage/handlers/native/clicks.rs) | Rebind the selection after rebuilding the candidate controls |
| Only a surviving handle is known | [Existing UI](../rust/map/src/coverage/handlers/native/existing.rs) | Retain a Partial verdict. Check presence, type and available parent identity, with additional identity evidence in the same session |

A field verdict applies to the named field. It does not certify the surrounding trigger or an entire map. The compiler retains conflicting explicit verdicts for the duplicate-owner check. A generic description is used only when there is no explicit verdict. A normal build, the independent packed handler verifier and a game rollback exercise different guarantees.

To check the packaged analyzer without displaying a window, run the following command on a test map. It writes analysis files and updates recent projects under the current user's local app data. Exit code zero requires both JSON and HTML output. Inspect `handlerCompilation.error` in the analysis JSON separately for compilation failures.

```powershell
$process = Start-Process .\native-preview\ums-wizard.exe -ArgumentList '--smoke', '"C:\Maps\Example Map.SC2Map"' -WindowStyle Hidden -Wait -PassThru
$process.ExitCode
```

### Registered interface controls

The [fade planner](../rust/galaxy/src/transfer/registered/fades.rs) reuses the slot owner and parent checks during pause and resume. It skips unbound cells and resolves each handle again after reconstruction. The [packed verifier](../rust/galaxy/src/transfer/registry/packed/grids.rs) checks the loop bounds, guard conditions and slot order against the generated token fingerprint. This detects changes during packaging. The timing of rendered transitions still needs a game test.

The Recovery query records constructors, indices and native types. [Panel discovery](../rust/galaxy/src/inventory/widget_sites/panels.rs) matches all assignments to an owner. The [slot planner](../rust/galaxy/src/transfer/registered/panels.rs) joins those facts with dimensions and publication order, then emits preflight, index and readback checks. A live numeric ID alone never establishes ownership. The [Galaxy helper](../src/ums_scenario/galaxy/PanelRepair49.galaxy) checks the parent generation and recreates missing children using the original raw or template constructor. An unmatched owner, unknown type or expression with side effects cannot authorize repair.

```mermaid
flowchart TD
    A["Map script and local libraries"] --> B["Recovery syntax tree"]
    B --> C["Field inventory, owners, event and lifetime evidence"]
    C --> P["Native declaration policy and field types"]
    P --> Q["Handle lifetime and ownership"]
    Q --> D["Transfer plan and ordered rows"]
    Q --> X["Excluded or delegated with a reason"]
    D --> E["Route for this field and phase"]
    E --> F["Scalar or object reference"]
    E --> G["Registered widget or grid"]
    E --> H["Dialog, control or timer"]
    E --> I["Shared object or selected array cell"]
    F --> J["Galaxy code, bank checks and readback"]
    G --> J
    H --> J
    I --> J
    J --> K["Phase barriers, catalog probes and event checks"]
    K --> L["Packaged map and coverage report"]
```

## Recovery input boundary

The Rust frontend assembles the vendored JavaScript SDK and selects a fixed module set per query. Galaxy source is a data argument. The language tools run inside QuickJS. The host can reuse a syntax session for independent fragments. A linked project gets a fresh session and a separate offset table per file. A developer probe changes only its own session and disables shared result caching there.

A query key covers the bundle, function and typed arguments. The on-disk namespace also identifies the native binary. The project cache includes ordered sources, settings, compiler rules and external libraries. Keep rule paths relative to the checkout and preserve external paths. If a dependency cannot be enumerated, parse without persistent project caching.

Run `cargo test --locked -p ums-recovery native_tree_and_linked_project` to exercise syntax and linking without the Python host. The reference map builder uses Python to orchestrate analysis, field generation and verification. The Rust test loads the vendored SDK from the repository.

## Expanded editor pipeline

See [packed archive comparisons](expanded-editor-verification.md) for the scope of each migration check.

The host passes the source directory to the [entry transaction](../rust/map/src/gui/entry.rs). It matches the executable startup with the editable action, resolves human slots and returns the position of the load action **after** inserting bank preloads. Installation runs only in the private staging directory.

| Pass | Input and output |
| --- | --- |
| [Callback projection](../rust/recovery/src/projection/callbacks.rs) | The project session reads Recovery trees in source order. It retains nullable handles, local constants, function owners and scalar offsets. Invalid syntax cannot authorize a private callback rewrite. |
| [Library and action workers](../rust/map/src/gui/document/extras.rs) | Library scopes resolve independently. The planner compiles Galaxy before detaching startup delays and computes reachability with the removed edges excluded. A shared wait keeps its parameters. |
| [Map trigger dispatch](../rust/map/src/gui/document/handlers.rs) | The planner resolves trigger identities and shared calls against the initial editor snapshot. Successful workers replace action references. A guarded wait keeps its branch annotation. |
| [XML transaction](../rust/map/src/gui/transaction.rs) | Edits address original element ordinals, excluding comments. The native writer can splice XML directly. The [transitional host](../src/ums_scenario/editor_transaction.py) applies the same edits to retained editor nodes. |

The [native editor pass](../rust/map/src/gui/dispatch.rs) compiles each map trigger and its recursive children using the original project for helper resolution and the rewritten map for the parent. It stages the whole family until the site audit succeeds. A rejected family cannot reserve a child ID or contribute a control binding. The [remaining wait audit](../rust/recovery/src/projection/waits.rs) follows calls in included files, string references and global initializers before Galaxy patches are applied.

[Expanded orchestration](../src/ums_scenario/waits.py) still coordinates local callback compilation, transfer of worker evidence into map-wide UI state, runtime assembly and diagnostics in Python. The standalone preview has a separate Rust path for the subset with linked field transfers.

## Editor identities across exports

The record pass uses the same Recovery declaration query as storage expansion. It matches each XML variable with its declaring structure, type and dimensions. For example, an XML maximum of 4 corresponds to an array of 5 cells. When a reference export is present, the root and member layout must agree before the working copy receives an identifier. Duplicate IDs and ambiguous names retain their original definitions.

A [TriggerCreate](https://mapster.talv.space/galaxy/reference/trigger-create) call identifies a callback by name. Two registrations can share that name while using different handles. The compiler tracks the registrations separately and requires an unambiguous owner for replay. The editor graph also checks for shared XML actions before applying a wait guard.

[DialogDestroy](https://mapster.talv.space/galaxy/reference/dialog-destroy) destroys child controls too. A temporary image on a destructible dialog needs a proven constructor for its parent. The worker checks the parent identity before recreating the child. See the [rollback tests](../rust/galaxy/src/frames/popup.rs) and [editor binding tests](../src/tests/test-identity-records50.py).

## From a call site to a saved execution

The compiler uses the original source positions and lexical owners from Recovery. This follows the separation between symbol resolution, transformation and archive verification in [SC2 Galaxy Trigger Recovery](https://github.com/VoVanRusLvSC2/SC2-Galaxy-Trigger-Recovery). UMS needs additional evidence for suspension, event responses and replay.

1. Join map functions and local includes in one dependency graph. Local definitions shadow imported implementations. Only map declarations use the generated handler filter.
2. Propagate waits and event reads independently. A helper may read the player through several calls without ever waiting. Other event responses can prevent splitting that helper into another trigger.
3. Match callback registrations against one editable body. Keep condition evaluations outside the worker. Use the Recovery preamble only when the direct action split fails and the source ranges are valid.
4. Stage one worker per handle in registration order. Apply edits to the source and its GUI mirror only after every worker for that callback compiles. Failure leaves the previous recursion registry intact.
5. Check the packed script separately. A static match verifies the generated paths and field inventory. Gameplay still needs a checkpoint, subsequent changes, a reload and continued execution.

## Navigation

| Concern | Implementation |
| --- | --- |
| Handle assignments, nested indices and destruction | [syntax evidence](../rust/galaxy/src/handles.rs) |
| Export stability and widget routing | [policy](../rust/galaxy/src/inventory/policy.rs), [bridge](../rust/bridge/src/transfer/policy.rs) |
| Invariant slots, object lifetimes and derived references | [lifetime](../rust/galaxy/src/inventory/lifetime.rs), [field adapter](../src/ums_scenario/compiler/field_inventory.py) |
| Region and window selection, field types and scalar encoding | [selection](../rust/galaxy/src/inventory/selection.rs), [geometry](../rust/galaxy/src/inventory/regions.rs), [values](../rust/galaxy/src/inventory/values.rs) |
| Animation, order and Data Table call sites | [source edits](../rust/galaxy/src/presentation.rs) |
| Visual commands, owner lookups and replay eligibility | [statement journal](../rust/galaxy/src/presentation/journal.rs), [replay](../rust/galaxy/src/presentation/replay.rs), [Galaxy templates](../src/ums_scenario/galaxy/PresentationActions.galaxy) |
| GUI callback ranges, bookmark events, pause guards and replay | [handlers](../rust/galaxy/src/presentation/gui.rs), [visual transactions](../rust/map/src/gui/presentation.rs), [leaf checks](../rust/galaxy/src/presentation/leaves.rs), [XML adapter](../src/ums_scenario/presentation.py) |
| GUI and script declaration precedence, escaped members and timer families | [domains](../rust/galaxy/src/inventory/domains.rs), [source rows](../rust/bridge/src/transfer/domains.rs) |
| Selection references, registration capacity and sparse arrays | [slots](../rust/galaxy/src/inventory/slots.rs) |
| Region codes, immutable scopes and bounded geometry families | [keys](../rust/galaxy/src/inventory/region_keys.rs), [claims](../rust/galaxy/src/inventory/shapes.rs), [helpers](../rust/galaxy/src/transfer/region_helpers.rs) |
| Startup clocks, event filtering and unique UI initializers | [proofs](../rust/galaxy/src/inventory/startup.rs), [Recovery inputs](../rust/bridge/src/transfer/startup.rs) |
| Timer window origins, private countdown ownership and clearing retired handles | [ownership](../rust/galaxy/src/transfer/window_owners.rs), [release edits](../rust/galaxy/src/transfer/retirements.rs) |
| Suspended dialog locals and unique reload sites | [worker relinking](../rust/galaxy/src/frames/panels.rs) |
| Anonymous startup arrays, choice menus and suspended local owners | [eligibility](../rust/galaxy/src/inventory/startup_controls.rs), [runtime checks](../rust/galaxy/src/transfer/startup_controls.rs) |
| Staged builders, spill order, label resets and family retirement | [dialog ownership](../rust/galaxy/src/inventory/dialogs.rs), [constructor and retirement helpers](../rust/galaxy/src/transfer/dialogs.rs) |
| Indexed constructors, layer bounds and scalar factories | [factory plans](../rust/galaxy/src/inventory/factories.rs), [ordered adapter](../rust/bridge/src/transfer/factories.rs) |
| Recovery dialog projection and ordered presets | [families](../rust/galaxy/src/inventory/dialog_projection.rs), [bridge](../rust/bridge/src/transfer/dialog_projection.rs) |
| UI evidence and private aliases | [contracts](../rust/galaxy/src/transfer/contracts.rs), [copies](../rust/galaxy/src/transfer/copies.rs) |
| Retirement of array, scalar and inferred shared dialogs | [ownership graph](../rust/galaxy/src/transfer/shared_retirement.rs), [bridge](../rust/bridge/src/transfer/shared_retirement.rs) |
| Shared control constructors, seat property validation and event evidence | [native projection](../rust/galaxy/src/transfer/shared_projection.rs), [bridge](../rust/bridge/src/transfer/shared_projection.rs) |
| Include-local control claims and panel ownership | [sites](../rust/galaxy/src/inventory/widget_sites.rs), [panel templates](../rust/galaxy/src/inventory/widget_sites/panels.rs), [span edits](../rust/galaxy/src/inventory/widget_sites/rewrite.rs) |
| Indexed UI families | [anonymous children](../rust/galaxy/src/inventory/widget_sites/slots.rs), [bank layout](../rust/galaxy/src/inventory/widget_sites/projection.rs), [source evidence](../rust/galaxy/src/inventory/widget_sites/diagnostics.rs) |
| UI constructor fragments and ownership | [dimensions](../rust/galaxy/src/inventory/widget_sites/dimensions.rs), [constructor guards](../rust/galaxy/src/inventory/widget_sites/fragment.rs), [family proofs](../rust/galaxy/src/inventory/widget_sites/builders.rs) |
| Delayed child repairs | [writer checks](../rust/galaxy/src/inventory/widget_sites/late.rs), [12-map verification](expanded-r2211.md) |
| Isolated Recovery sessions and bounded caches | [query execution](../rust/recovery/src/query.rs) |
| Bundles, event registrations, board actions and linked AST queries | [SDK inputs](../rust/recovery/src/frontend.rs), [project and syntax queries](../rust/recovery/src/parse.rs) |
| Compiler rule discovery, dependency identities and atomic cache records | [map cache](../rust/map/src/cache.rs), [host scope](../src/ums_scenario/frontend/tree_cache.py) |
| Dynamic circle registrations, shared region batches and listener replay | [schedule](../rust/galaxy/src/transfer/listeners.rs), [ownership](../rust/galaxy/src/transfer/listeners/ownership.rs), [observer](../rust/galaxy/src/transfer/listeners/observation.rs), [replay](../rust/galaxy/src/transfer/listeners/replay.rs) |
| Placed components and region reader proofs | [editor identities](../rust/map/src/anchors.rs), [geometry readers](../rust/galaxy/src/inventory/readers.rs) |
| Local and union event subscriptions | [registration ownership](../rust/galaxy/src/transfer/listeners/discovery.rs), [Recovery adapter](../rust/bridge/src/phases/discovery.rs) |
| Placed IDs, named lookups and mixed rectangles | [manifest and sibling checks](../rust/galaxy/src/inventory/origins.rs), [AST projection](../rust/bridge/src/transfer/origins.rs) |
| Vision ownership, sparse identities, capture and readback | [registry](../rust/galaxy/src/vision.rs), [grid codec](../rust/galaxy/src/vision/codec.rs), [factory evidence](../rust/galaxy/src/vision/proofs.rs) |
| Fixed per-player vision and camera bounds | [Recovery references](../src/ums_scenario/frontend/recovery/vision_id.js), [compact codec](../rust/galaxy/src/vision/fixed.rs), [camera hooks](../rust/galaxy/src/vision/camera.rs) |
| Marker ownership, expiry and history | [AST inventory and readback](../rust/recovery/src/analysis/markers.rs), [lifetime](../rust/galaxy/src/markers/owners.rs), [transactions](../rust/galaxy/src/markers.rs), [continuations](../rust/galaxy/src/markers/edits.rs) |
| Vision include placement and trigger boundaries | [declaration anchors](../rust/galaxy/src/vision/anchors.rs), [optional prototypes](../src/ums_scenario/galaxy/VisionExtraHeaders.galaxy) |
| Resumable invocation storage | [locals, event inputs and slot assignment](../rust/galaxy/src/frames/planning.rs), [Recovery projections](../rust/bridge/src/planning.rs) |
| Dynamic callback entry and barrier validation | [statement ranges and guard checks](../rust/galaxy/src/frames/callback.rs), [idle, sound and array bounds](../rust/galaxy/src/frames/barriers.rs) |
| Dynamic event guards and registration dispatch | [project index and ordered patches](../rust/galaxy/src/frames/registrations.rs), [Galaxy wrapper](../src/ums_scenario/galaxy/FrameCallbacks.galaxy) |
| Cinematic actions and guard boundaries | [playback](../rust/galaxy/src/frames/cinema.rs), [handler sections](../rust/galaxy/src/frames/action_section.rs) |
| Handler site accounting and bookmark identity | [suspension inventory](../rust/galaxy/src/frames/accounting.rs), [transaction tests](../src/tests/test-worker-accounting.py) |
| Dynamic trigger observation | [observer](../rust/galaxy/src/frames/dynamic.rs), [registration identity](../rust/galaxy/src/frames/registrations.rs) |
| Emitted worker identity and step coverage | [parking verifier](../rust/galaxy/src/frames/parking.rs), [packed checks](../tools/check_compiled.py) |
| External GUI declarations, owner aliases and retirement sites | [library metadata](../rust/map/src/library.rs), [UI evidence](../rust/map/src/library/widgets.rs) |
| External field selection, mixed structures and clock access | [library transfer plan](../rust/map/src/library/fields.rs) |
| External trigger closure | [dependency sources and suspension paths](../rust/map/src/library/closure.rs) |
| External UI descriptor chains | [template and sibling evidence](../rust/map/src/library/layout.rs), [script isolation](../src/ums_scenario/analysis/layout_defaults.py) |
| External worker activation | [Recovery call span checks and elapsed clock ownership](../rust/map/src/library/loops.rs) |
| Native call observation | [Recovery session](../rust/recovery/src/analysis/observers.rs), [libraries](../rust/recovery/src/analysis/library_observers.rs), [observer ranges and audit](../rust/galaxy/src/observers.rs), [editor IDs](../rust/galaxy/src/observers/catalog.rs) |
| Linked functions, trigger dispatch and mutation evidence | [consequence graph](../rust/galaxy/src/consequences.rs), [property catalog](../rust/galaxy/src/consequences/catalog.rs) |
| Editor and SDK differences, call sites and advisory lifetime warnings | [source audit](../rust/galaxy/src/consequences/ledger.rs) |
| Names shared by map and includes, literal handles and startup imports | [file scope](../rust/galaxy/src/inventory/scope.rs) |
| Map-owned script storage | [Declaration owners and export visibility](../rust/galaxy/src/inventory/project.rs) |
| Startup XML arrays and relative panel children | [Ownership, layout and phase guards](../rust/galaxy/src/inventory/stock.rs) |
| Packed XML rows and anchors | [Reconstruct bindings and check ownership independently](../rust/galaxy/src/inventory/stock/report.rs) |
| Recovery projections | [Calls, source coordinates and snippets](../rust/recovery/src/analysis.rs), [trigger registrations](../rust/recovery/src/analysis/triggers.rs) and [object lifetimes](../rust/recovery/src/analysis/objects.rs) |
| Temporary UI handles | [Scrolling labels](../rust/galaxy/src/frames/scroll.rs), [callback evidence](../rust/recovery/src/analysis/labels.rs) and [anchors, groups and repeated writes](../rust/galaxy/src/inventory/publication.rs) |
| Game-only UI retention | [GUI actions](../rust/map/src/retention.rs) and [call-site guards](../rust/galaxy/src/inventory/retention.rs) |
| Read-only interface report | [Executable calls and declarations](../rust/galaxy/src/audit/interface.rs) and [frame paths and aliases](../rust/map/src/layout_report.rs) |
| Trigger registrations | [Native timer and dialog listener plans](../rust/galaxy/src/events.rs) and [clock ownership](../rust/galaxy/src/events/clocks.rs) |
| Placed units | [Stop and rebind handover](../rust/galaxy/src/events/rewind.rs), [callback conditions](../rust/galaxy/src/events/conditions.rs), [GUI references](../rust/map/src/gui/placed.rs) |
| Click and hover dispatch | [AST route inventory](../rust/galaxy/src/clicks.rs), [packed callbacks](../rust/galaxy/src/clicks/packed.rs), [frame slots](../rust/galaxy/src/clicks/dispatch.rs) and [selection loops](../rust/galaxy/src/clicks/selection.rs) |
| Projected controls | [Control eligibility, aliases and placement proofs](../rust/galaxy/src/transfer/projection.rs) |
| Controls created inside a dialog factory | [Sibling order, placement, property sampling and checkbox events](../rust/galaxy/src/transfer/builder.rs), [bridge](../rust/bridge/src/transfer/graph_controls.rs) and [host graph edits](../src/ums_scenario/verification/graph_controls.py) |
| Mixed control arrays | [Total intervals and generated selectors](../rust/galaxy/src/transfer/cells.rs) and [per-interval property and click evidence](../rust/galaxy/src/transfer/mixed.rs) |
| Packed control ownership | [Window and child inventory](../rust/galaxy/src/transfer/registry/packed/owners.rs), [key assignment and phase checks](../rust/galaxy/src/transfer/registry/packed/owners/phases.rs) and [interleaved repair order](../rust/galaxy/src/transfer/registry/packed/owners/branches.rs) |
| UMS12 schema, ordered field bindings and event identities | [wire encoding](../rust/galaxy/src/field_schema.rs), [host adapter](../rust/bridge/src/field_schema.rs) |
| Widget constructors, payloads, position owners and required helpers | [widget modules](../rust/galaxy/src/transfer/modules/widgets.rs) |
| Scalar candidates, journal loops and ordered layer allocation | [journals](../rust/galaxy/src/inventory/widget_sites/journals.rs), [layers](../rust/galaxy/src/inventory/widget_sites/layers.rs), [Galaxy constructor](../src/ums_scenario/galaxy/LayerConstructor.galaxy) |
| Packed indexed control guards, parent identities and sibling order | [indexed verifier](../rust/galaxy/src/transfer/registry/packed/indexed.rs) |
| Packed wait windows, delayed controls, motion, overlays and variant selection | [worker index](../rust/galaxy/src/transfer/registry/packed/workers.rs), [control frames](../rust/galaxy/src/transfer/registry/packed/workers/controls.rs) |
| Original assignment coordinates, borrowed and anonymous controls, guarded transfers and replay separation | [claim verifier](../rust/galaxy/src/transfer/registry/packed/claims.rs) |
| Stock control samples, cursor restrictions, meter masks and form order | [stock planner and checks](../rust/galaxy/src/transfer/registry/packed/stock.rs) |
| Delayed click selection, alias masks and subscription forwarding | [event planner](../rust/galaxy/src/transfer/clicks.rs), [packed subscriptions](../rust/galaxy/src/transfer/registry/packed/clicks.rs) |
| UI allocation across waits, staged operands, inherited defaults and position replay | [staged controls](../rust/galaxy/src/transfer/registry/packed/staged.rs) |
| Staged button families, selector cells, click owners and layout order | [selector plans](../rust/galaxy/src/transfer/selectors.rs), [frame routes](../rust/galaxy/src/transfer/staged.rs), [packed checks](../rust/galaxy/src/transfer/registry/packed/selectors.rs) |
| Chronological dialog journals and private window lifetime | [order and family emitter](../rust/galaxy/src/transfer/art_order.rs), [packed phases and retirement](../rust/galaxy/src/transfer/registry/packed/private.rs) |
| Retained children and indexed image pairs | [AST getter matching and concrete addresses](../rust/galaxy/src/transfer/pair_history.rs), [journal and placement verification](../rust/galaxy/src/transfer/registry/packed/journals.rs) |
| Dialog surface claims, parked startup windows, controls and localized list mutations | [builder checks](../rust/galaxy/src/transfer/registry/packed/builders.rs), [worker matching](../rust/galaxy/src/transfer/registry/packed/parked.rs), [list publication](../rust/galaxy/src/transfer/registry/packed/lists.rs) |
| Optional cross-build declaration check | [Method and results](native-catalog-check.md), [Rust example](../rust/galaxy/examples/check_api.rs) |
| Builder children, grid peers, placement, selection and staged event bindings | [Evidence join](../rust/galaxy/src/transfer/builder/bind.rs), [transactional graph edits](../rust/galaxy/src/transfer/builder/bind/output.rs) |
| Vacant handles, shared triggers and localized list replay | [Lifetime](../rust/galaxy/src/inventory/widget_sites/lifetime.rs), [constructor scope](../rust/galaxy/src/transfer/registry/cursor.rs), [pending slot diagnostics](../rust/galaxy/src/inventory/widget_sites/diagnostics.rs) |
| Native visibility hooks, deadlines, region links and packed transaction | [Recovery rules](../rust/recovery/src/analysis/sight.rs), [map planning](../rust/recovery/src/analysis/sight/project.rs), [packed proof](../rust/galaxy/src/vision/packed.rs) |
| Global declarations, structure arrays and isolated fragments | [Recovery declaration analysis](../rust/recovery/src/analysis/declarations.rs) |
| Ordered region subscriptions, empty cells and physical component checks | [Native verifier](../rust/galaxy/src/transfer/listeners/packed.rs) |
| Native Recovery registration discovery, closure analysis and region instrumentation | [Registration analysis](../rust/recovery/src/analysis/regions.rs), [boolean guard AST](../src/ums_scenario/frontend/recovery/region_batches.js) |
| Local and composite region events, checked phase ownership and duplicate detection | [Native listener audit](../rust/galaxy/src/transfer/listeners/single.rs) |
| Compact event spans and include-aware ownership | [AST span source](../src/ums_scenario/frontend/recovery/region_batches.js), [coordinate validation](../rust/galaxy/src/transfer/listeners/discovery.rs), [proof](../rust/recovery/src/analysis/regions.rs) |
| Region helper signatures, local shadowing, transitive reads and wait geometry | [Recovery reader inference](../rust/recovery/src/analysis/readers.rs), [fixed point](../rust/galaxy/src/inventory/readers.rs) |
| Region forwarding, moved editor IDs and startup context | [Shared phase codec](../rust/galaxy/src/transfer/region_arguments.rs), [Recovery diagnostics](../rust/recovery/src/analysis/region_diagnostics.rs) |
| Mixed region and map-wide domains, dynamic circle and rectangle instrumentation | [Geometry](../rust/recovery/src/analysis/geometry.rs), [packed audit](../rust/galaxy/src/transfer/region_helpers/audit.rs) |
| Startup region keys and sparse movement projections in packaged maps | [Identity audit](../rust/galaxy/src/transfer/region_helpers/identities.rs), [motion codec](../rust/galaxy/src/transfer/modules.rs) |
| Blocking fade boundaries, portrait and scroll targets, panel construction and frame-local child stamps | [Recovery](../rust/recovery/src/analysis/visual.rs), [visual waits](../rust/galaxy/src/frames/visual.rs), [panel sequences](../rust/galaxy/src/frames/visual/sequence.rs), [Galaxy](../src/ums_scenario/galaxy/FrameVisualWait.galaxy) |
| Native continuation tree, UI handoffs and profile read ownership | [Tree edits](../rust/galaxy/src/frames/continuation/edit.rs), [Recovery](../rust/recovery/src/analysis/handoff.rs), [staged construction](../rust/galaxy/src/frames/handoff/stage.rs) |
| Direct sound wait recognition, playback presence bits, entry initializers, loop bounds and timer ownership | [Worker](../rust/recovery/src/analysis/worker.rs), [audio](../rust/galaxy/src/frames/audio.rs), [Galaxy](../src/ums_scenario/galaxy/FrameAudio.galaxy) |
| Ordered helper graph across map functions, local includes and external libraries, with event response and region ownership proofs | [Helper inventory](../rust/galaxy/src/frames/recursive/inventory.rs), [region readers](../rust/recovery/src/analysis/readers.rs) |
| TriggerCreate callback ownership, condition boundaries, registration order and source patches | [Local registrations](../rust/galaxy/src/frames/registrations/local.rs), [Recovery fallback](../rust/recovery/src/analysis/callbacks.rs) |
| Native editor handler planning, matching Recovery guards by owner, auditing workers and applying the original action span | [Editor plan](../rust/galaxy/src/frames/editor.rs), [Galaxy entry templates](../src/ums_scenario/galaxy/FrameEntry.galaxy) |
| Local UI aliases, control liveness at bank and sleep boundaries, explicit control slots | [Slot analysis](../rust/galaxy/src/frames/control_slots.rs), [Recovery](../rust/recovery/src/analysis/worker.rs) |
| Publish worker routes, lifetime evidence, and verified frame code only for committed owners | [Frame publication](../rust/galaxy/src/frames/publish.rs), [local callbacks](../rust/galaxy/src/frames/registrations/local.rs) |
| Project live unit array cells and reconstruct temporary image parents before replay | [Worker queries](../rust/recovery/src/analysis/worker.rs), [popup recipes](../rust/galaxy/src/frames/popup.rs) |
| Trace library-scoped GUI actions, parameters and shared wait ownership | [Editor graph](../rust/map/src/gui/actions.rs) |
| Match editor structure members, global names and inclusive array bounds to Recovery declarations | [Editor identities](../rust/map/src/gui/records.rs), [declaration query](../rust/recovery/src/analysis/declarations.rs) |
| Reject destroyed or reassigned triggers and track escapes of record arrays | [Script ownership](../rust/galaxy/src/inventory/identity.rs) |
| Read dependency roots once and compute transitive suspension and cinema effects | [Dependency files](../rust/map/src/dependencies.rs), [library graph](../rust/galaxy/src/effects/dependencies.rs) |
| Analyze Galaxy and layout coverage on packed or component input without a Python host | [Standalone compiler](../rust/map/src/coverage.rs), [Recovery projection](../rust/recovery/src/projection.rs) |
| Link the full semantic project, declaration classes, action audit and state dependency graph | [Native audit](../rust/map/src/coverage/linked.rs), [Shared function bodies](../rust/galaxy/src/effects/dependencies.rs) |
| Compile invocation state, plan replay reads and allocate slots before emitting a worker | [Frame compiler](../rust/recovery/src/analysis/compile.rs), [Slot planning](../rust/recovery/src/analysis/compile/slots.rs) |
| Prepare a complete invocation from an author callback, pin implicit registers and validate the emitted Galaxy | [Invocation](../rust/recovery/src/analysis/compile/invocation.rs), [Source-scoped facts](../rust/recovery/src/analysis/compile/context.rs), [Unicode-safe patches](../rust/galaxy/src/frames/preface.rs) |
| Match delayed library starts and standalone editor actions before applying GUI edits | [Native editor jobs](../rust/map/src/gui/workers.rs) |
| Keep private wait guards and XML action references in sync, then compare the packed script with its editor copy | [Guard planning](../rust/map/src/gui/guards.rs) and [readback](../rust/map/src/gui/readback.rs) |
| Compile recursive children together before publishing their UI bindings and include anonymous image factories in the UMS12 schema | [Nested workers](../rust/recovery/src/analysis/compile/nested.rs) and [overlay recipes](../rust/galaxy/src/frames/overlay.rs) |
| Assemble fade hooks, ownership tests, staged constructors and local dialog recovery from one worker inventory | [Runtime projection](../rust/recovery/src/analysis/runtime.rs), [panel hooks](../rust/galaxy/src/frames/visual/hooks.rs) and [window factories](../rust/galaxy/src/frames/window.rs) |
| Final overlay owners, NativeLib screen callbacks and review evidence | [token checks](../rust/galaxy/src/frames/publish.rs), [Recovery projection](../rust/recovery/src/analysis/runtime.rs), [image call AST](../src/ums_scenario/frontend/recovery/overlay.js) |
| Staged image arrays and private window retirement | [frame and AST proofs](../rust/recovery/src/analysis/images.rs), [packed token verification](../rust/galaxy/src/transfer/registry/packed/images.rs) |
| Selected controls and dialog pages | [Recovery origins](../rust/recovery/src/analysis/objects.rs), [proof and readback](../rust/galaxy/src/transfer/selections/proof.rs), [packed stages](../rust/galaxy/src/transfer/registry/packed/selections.rs) |
| Window presence, array addresses and retained startup dialogs | [UMS12 slot loops](../rust/galaxy/src/transfer/window_slots.rs), [packed checks](../rust/galaxy/src/transfer/registry/packed/owners/slots.rs) |
| Fixed and delayed startup families | [lifetime planner](../rust/galaxy/src/transfer/startup.rs), [bounded and projected children](../rust/galaxy/src/transfer/startup_rosters.rs), [packed verification](../rust/galaxy/src/transfer/registry/packed/owners/startup.rs) |
| Child ownership and startup UI | [projected controls and guarded cursors](../rust/galaxy/src/transfer/live_owners/children.rs), [private windows and stock geometry](../rust/galaxy/src/transfer/panels.rs), [replacement label callbacks](../rust/galaxy/src/transfer/registry/labels.rs) |
| Displaced controls | [publication sites and Unicode-safe edits](../rust/galaxy/src/transfer/publications.rs), [packed producers, bank keys and phase checks](../rust/galaxy/src/transfer/registry/packed/owners/displaced.rs) |
| Startup array history and fades | [Recovery queries](../rust/recovery/src/analysis/grids.rs), [typed grid plans](../rust/galaxy/src/transfer/grids.rs), [packed history](../rust/galaxy/src/transfer/registry/packed/grids/history.rs), [animation guards](../rust/galaxy/src/transfer/registry/packed/grids.rs) |
| Dialog startup proof | [trigger and import verification](../rust/galaxy/src/transfer/registry/packed/owners/roots.rs), [shared owner verification](../rust/galaxy/src/transfer/registry/packed/owners.rs) |
| Imported calls during control creation | [provider graph and linked analysis](../rust/recovery/src/analysis/cursors.rs), [map-start call graph](../src/ums_scenario/frontend/recovery/dialog_roots.js) |
| Placed objects and local actor batches | [map defaults](../rust/map/src/doodads.rs), [placement AST](../rust/recovery/src/analysis/doodads.rs), [journal and packed readback](../rust/galaxy/src/presentation/doodads/packed.rs), [actor ownership](../rust/recovery/src/analysis/actors.rs), [batch replay](../src/ums_scenario/galaxy/ActorBatches.galaxy) |
| Ordered storage rows, trigger slots and typed UI evidence | [projection](../rust/galaxy/src/inventory/projection.rs), [host adapter](../rust/bridge/src/transfer/projection.rs) |
| Rows and phase orchestration | [pipeline](../rust/galaxy/src/transfer/pipeline.rs), [projection](../rust/bridge/src/transfer/pipeline.rs), [entry](../src/ums_scenario/field_emit.py) |
| Translation of resolved analysis facts | [bridge](../rust/bridge/src/transfer.rs) |
| Array keys, sparse values and phase ordering | [transfer](../rust/galaxy/src/transfer.rs), [order](../rust/galaxy/src/transfer/order.rs), [closing](../rust/galaxy/src/transfer/closing.rs) |
| Control ownership and writer identity | [live parents](../rust/galaxy/src/transfer/live_owners.rs), [writer coverage](../rust/galaxy/src/transfer/writers.rs), [registry](../rust/galaxy/src/transfer/registry.rs) |
| Sample masks and progress-bar requirements | [profiles](../rust/galaxy/src/transfer/profiles.rs) |
| Trigger membership and owner identity | [dispatch](../rust/galaxy/src/transfer/dispatch.rs) |
| Module dependencies and campaign settings | [runtime modules](../rust/galaxy/src/transfer/modules.rs), [AI](../rust/galaxy/src/transfer/modules/campaign.rs) |
| Field verdicts and callback slots | [lifecycle](../rust/galaxy/src/transfer/lifecycle.rs) |
| Choosing an emitter | [router](../rust/galaxy/src/transfer/router.rs) |
| Constructor dependencies and selection peers | [linked](../rust/galaxy/src/transfer/linked.rs), [selections](../rust/galaxy/src/transfer/selections.rs) |
| UI creation and verification | [surface](../rust/galaxy/src/transfer/surface.rs), [registered](../rust/galaxy/src/transfer/registered.rs) |
| Timer windows | [Recovery query](../src/ums_scenario/frontend/recovery/scenario_effects.js), [recipe validation](../rust/galaxy/src/transfer/window_recipes.rs) |
| Modifiable custom data | [XML](../rust/map/src/user_fields.rs), [selectors](../rust/galaxy/src/transfer/user_selectors.rs), [value codecs](../rust/galaxy/src/transfer/user_fields.rs) |
| Upgrade effects | [catalog targets](../rust/map/src/catalog_targets.rs) |
| Dialog builders and scenario linking | [Startup family proof](../rust/galaxy/src/transfer/builder_surfaces.rs), [editor and game insertion points](../rust/galaxy/src/linker.rs) |
| GUI script placement | [Editor tree ordering](../rust/map/src/gui/binding.rs) uses lexical dependencies and nested categories. Python still supplies XML nodes and applies the insertion. |
| List recipes | [Row journals](../rust/galaxy/src/transfer/registry/lists.rs) validate selection and publication indices for library and direct controls. |
| Offline tree viewer | [Native writer](../rust/map/src/tree.rs) and [HTML template](../rust/map/src/tree.html) shared by the wizard and standalone CLI. Use `ums-map --coverage Map.SC2Map --audit-all --tree Report.html` to create a new report. |

## Following a dialog control through the planner

1. Recovery records the allocation site, its effects, and the callback that consumes the control. Selection aliases must point back to the same declaration. The native planner keeps the source row index through filtering so a discarded neighbor cannot donate its property history.
2. The projection pass compares those facts with the field inventory. It plans changes on a private copy for candidate layout groups. It publishes the group only when every required field has a profile.
3. For children created in a factory, the builder processes independent siblings first. A relative scalar placement requires a proven sibling in the same window and an identical target in the preset and the AST. Grid images use a separate sibling proof. A checkbox requires the corresponding checked subscription in addition to the callback route.
4. The host applies the resulting edits in order. A mixed grid still needs the per-slot checks in [mixed_controls.py](../src/ums_scenario/verification/mixed_controls.py). The packed-script verifier independently checks event routes. A passing static check cannot establish what the game engine rendered.

### Distinguish a cursor, a parent and a player's view

[DialogControlLastCreated](https://mapster.talv.space/galaxy/reference/dialog-control-last-created) returns the most recently created item. The compiler requires a proven route between its creation and publication. After a wait or unresolved call, the [file-local audit](../rust/galaxy/src/transfer/registry/audit.rs) keeps the read and its source location for investigation. It cannot grant a reconstruction recipe. Reports retain distinct candidate routes on each site even when several share a declaration.

[DialogControlGetDialog](https://mapster.talv.space/galaxy/reference/dialog-control-get-dialog) identifies the containing dialog. [DialogControlIsVisible](https://mapster.talv.space/galaxy/reference/dialog-control-is-visible) reads visibility for a specific player. The [runtime owner check](../src/ums_scenario/galaxy/SharedUIOwner.galaxy) therefore cannot certify player-specific visibility. The [packed window verifier](../rust/galaxy/src/transfer/registry/packed/shared.rs) checks the validator signature and token stream, membership guards and removal order separately. Test the returned handle and the per-player state after a seat change.

### Following an imported call between creation and publication

Galaxy maps can create a button, call a library and then publish the last control handle. A library may dispatch an event that creates a different control. Repeating the constructor on load would then bind the wrong button.

1. For each resolved include, record function definitions and direct calls from its Recovery tree. Duplicate definitions stay ambiguous. The shortest path to an operation such as `UnitRemove` explains a risk. Absence of such a path proves nothing about writes.
2. Collect the required calls at every possible creation site. Reject a missing or repeated site record. Match the permitted leaves against argument counts in the merged SDK. Resolve map-start triggers through the original assignments and registrations. A named callback must return `bool` and take two `bool` parameters.
3. Recompute the widget facts in the project session with those call contracts. Normalize only fresh offsets and keep map-owned stock facts. Discard a projection that moves an owner or registration. The original tree remains available for another provider set.
4. Check the packed script separately against the published callback and event rows. A proof about a specific call chain does not grant blanket permission to replay a library.

The [Trigger Recovery pipeline](https://github.com/VoVanRusLvSC2/SC2-Galaxy-Trigger-Recovery#readme) documents dependency resolution across includes. [Galaxy Toolkit](https://github.com/sc2-arcade-watcher/sc2-galaxy-toolkit#readme) describes symbol references and trigger metadata. For an independent signature check see [UnitRemove](https://mapster.talv.space/galaxy/reference/unit-remove) and [TriggerCreate](https://mapster.talv.space/galaxy/reference/trigger-create). Builds use local source and SDK records and require no online lookup.

### Checking a packed array element

The verifier derives the expected bank address from the declared array axes and follows assignments to the local key in each phase. A write to the key before the owner guard invalidates the previous address. This also applies when the lexer splits `+=` into two tokens. Concatenating a suffix while reading a property leaves the original address intact.

The verifier checks assignment to the recreated handle, the positive-ID condition and the property write together. The final window readback must propagate failure before the scenario resumes. Repeated factory blocks count only once, and only the complete interleaved repair sequence can be excluded from the per-field audit.

## Review invariants

1. A selected control may occupy several slots. Replay must restore the entire peer set, including slots which should be empty. Owner indices come from the selected cell. The selection variable has its own indices.
2. A constructor is eligible once its dependent references can follow a replacement ID. Unresolved cycles stay on the existing-handle path. An invalid fixed progress cell also invalidates the provisional label that points at it.
3. Before sampling relative positions, register all eligible targets. On load, create the objects before rebuilding that lookup. A live numeric ID alone does not establish a matching owner or layout.
4. Unknown callbacks and conflicting timer constructors cannot be replayed as formatting commands. Preserve the ambiguity in the report. An inconclusive analysis cannot authorize an arbitrary choice of clock.
5. The UMS12 schema includes the Python representation of selection plans. Preserve it until a deliberate bank migration. Treat a missing presence marker separately from a saved empty slot.
6. Dynamic catalog selectors can have side effects. Capturing a candidate must never evaluate a player expression again.
7. Project trigger aliases from ownership facts. The human-readable verdict is output only. A table cannot supply a stable callback to another table once its own registration is removed.
8. Distinguish a missing object from an unsafe reference. Proved empty slots still require a marker and readback. A global destroy operation invalidates a local timer-window recipe. An owner that already serializes a field retains that responsibility.
9. Fill the field summary in the owned lifecycle template before adding any map data. Expand callback slots once, on dedicated lines. Quoted labels, Data Table keys and comments may legitimately contain marker names.
10. Resolve editor callbacks in their own library, using global declarations and executable tokens. Keep unrelated timer writes and captions observable when a trigger waits for another trigger. Validate pause guard IDs across all libraries before editing the XML tree.
11. Treat computed handle indices as potentially effectful. A guard may reread only a known stable slot or an approved read-only event expression. Never re-evaluate a custom selector to clear a retired handle.
12. Invalidate unsafe control alias families before selecting any child for retirement. A copy path cannot outlive its canonical source. Never qualify ambiguous evidence by filtering for a preferred origin first.
13. Require a closed roster before removing a shared window. Only apply inferred artwork after every sibling has an owner and broadcast chains agree on the startup callback. Derive event coverage and construction from the same descriptor.

The [coverage log](pre-1.0-coverage.md) distinguishes compiler equivalence, simulations and packed output. For a release, validate the resulting gameplay separately. A byte-identical archive can retain the same limitations as the reference build.

## Check the startup link in a delivered expanded map

Run the following command at the repository root on Windows.

```powershell
cargo run --locked --release -p ums-map -- --check-startup "Example_UMS.SC2Map" --adapter "src/packer/sc2-mcp-archive.exe"
```

The [startup checker](../rust/map/src/linkage.rs) stages the archive in temporary storage and reads the delivered Triggers and MapScript.galaxy. It requires a direct GUI load action followed by a single binding action, the action definition with a real call, and a matching call immediately after the Galaxy loader. A missing, repeated or detached binding returns exit code 2. Run this on expanded builds only.

This check runs without Python and leaves map files and banks untouched. It detects failures in the editor representation even if the script bytes match the reference. It does not launch SC2 or test the behavior of an active game.

## Test a packaged Windows wizard

Point the integration test at the packaged executable and an editable MPQ map. Use absolute paths.

```powershell
$env:UMS_SETUP_EXE = (Resolve-Path .\src\dist\UMS-Setup.exe).Path
$env:UMS_TEST_ARCHIVE = (Resolve-Path .\Example.SC2Map).Path
cargo test --locked -p ums-map --test packaged expanded_build_and_remove -- --ignored --nocapture
```

The [packaged wizard test](../rust/map/tests/packaged.rs) uses a temporary copy with spaces and Cyrillic characters in its filename. It runs the expanded build with redirected output, verifies the printed UTF-8 path and checks that only the original and the playable archive are visible in the map folder. It checks private recovery files, validates the startup link, removes UMS to a third copy and compares every restored component with the original. It also checks that the two input archives stay unchanged. Local mod dependencies must be available to the wizard. Gameplay and player banks require separate tests.

### Portable native preview

Use the CLI from a freshly unpacked distribution for the same build and removal checks. This test passes `--expanded` explicitly, creates a fresh AST cache and limits the CLI search path to Windows and System32. The separate startup check uses the Cargo-built checker.

```powershell
$env:UMS_NATIVE_CLI = (Resolve-Path .\NativeWizard\ums-map.exe).Path
$env:UMS_TEST_ARCHIVE = (Resolve-Path .\Example.SC2Map).Path
cargo test --locked -p ums-map --test packaged portable_native_round_trip -- --ignored --nocapture
```

To audit an existing removal, compare the original and the recovered map using the shipped archive adapter. The checker accepts both component trees and MPQ archives. It compares all logical component names and file digests, including assets and localized data. Only the original Galaxy script is mandatory. A missing GUI file is valid when both inputs omit it.

```powershell
cargo run --locked -p ums-map --example verify_recovery -- "Example.SC2Map" "Example_UMS_Clean.SC2Map" ".\NativeWizard\packer\sc2-mcp-archive.exe"
```
