# Expanded map generator

Keep this directory next to `scenario_bind.py`. Run the following in `src` with Python 3.10+ and a clean, editable map copy.

```powershell
python scenario_bind.py MyMap.SC2Map --analyze
python scenario_bind.py MyMap.SC2Map --expanded --retain-ui
```

The CLI handles inputs, validation and output. Use the generated TSV to inspect coverage. Players run the compiled map and mod.

## How one dialog survives a wait

A trigger creates a countdown panel, launches an animation and waits. An unrelated
handler opens a different window. The engine's last-created dialog now points at
that second window. Restoring an integer handle from the checkpoint could also
point at an unrelated panel after a new session.

```mermaid
flowchart TD
    A[GUI triggers and Galaxy includes] --> B[Recovery AST and symbol analysis]
    B --> C{Can we prove the parent and constructor?}
    C -->|Named sequence| D[Capture the invocation's own panel]
    C -->|Anonymous image sequence| E[Allocate an ordinal and record its generation]
    C -->|Uncertain| F[Keep the original action and report uncertainty]
    D --> G[Generate worker and replay code]
    E --> G
    G --> H[Verify packed Galaxy and frame bindings]
    H --> I[Checkpoint and validate references]
    I --> J[Rebuild parent and children]
    J --> K[Resume the original instruction]
```

1. **Find the source of the handle.** The Recovery query in
   [presentation_effects.js](frontend/recovery/presentation_effects.js) recognizes
   constrained sequences of panel operations. [overlay.js](frontend/recovery/overlay.js)
   handles a separate pattern with a local image array. A helper that can create a
   different dialog requires further analysis.
2. **Generate a continuation.** [worker.py](compiler/worker.py) compiles one handler.
   [visual_waits.py](compiler/visual_waits.py) pins the named panel on the running
   stack. Its resume path binds the recreated panel. It does not rerun the original
   trigger, sound or reward to find a new handle.
3. **Restore anonymous images.** [WaitOverlay48.galaxy](galaxy/WaitOverlay48.galaxy)
   stores positions and delegates property capture to the mod. On rollback it
   checks generations before deleting old panels, rebuilds in creation order and
   resumes fades on the new controls. [frames.py](compiler/frames.py) supplies the
   bank callbacks and schema fingerprint.
4. **Check the output.** [check_panel_owners.py](../../tools/check_panel_owners.py)
   checks parent assignment and scheduler order. The
   [overlay regression](../tests/test-wait-overlay48.py) uses a deterministic clock,
   two simultaneous invocations and recycled handles. Engine rendering requires a
   separate game test.

The compiler mixes Recovery queries with existing statement and token passes.
Coverage is scoped to the proven construction patterns. See the
[acceptance criteria](../../docs/scenario-restoration-roadmap.md) before changing
an inventory status.

## Module map

| Module | Responsibility |
|---|---|
| source.py | Read declarations, fields and argument lists while protecting strings and comments. |
| fields.py | Select supported values and generate field bindings. |
| events.py | Connect periodic events, attack clocks and AI hooks. |
| waits.py | Coordinate helper expansion, callback dispatch and wait guards across the map. |
| compiler/worker.py | Compile a single resumable handler and allocate its typed locals. |
| frontend/recovery/overlay.js | Prove local ownership, constructor arguments and permitted image uses across a wait. |
| compiler/overlay.py, galaxy/WaitOverlay*.galaxy | Bind the panel recipe to the frame schema and restore image instances by invocation. |
| films.py | Connect cinematic actions and bookmarks. |
| presentation.py | Apply the [native presentation plan](../../rust/map/src/gui/presentation.rs) to the live editor nodes in handler order. |
| rewind.py | Plan handler cancellation, persistent markers and placed-unit event bindings. |
| parser/ | Preserve quoted text, delimiters and statement structure across lines. |
| analysis/call_graph.py | Propagate waits through local calls and identify observable custom callback handles. |
| compiler/custom.py | Bind eligible TriggerCreate callbacks in local includes and matching GUI Custom Script definitions. |
| compiler/expressions.py | Split leading value calls from their consumers without reordering side effects. |
| compiler/dynamic.py | Track computed trigger registrations and release them at destruction. |
| analysis/records.py | Check structure member types and dimensions against GUI variable IDs and an optional independent export. |
| analysis/ui_factory.py | Collect literal image panel construction calls for restoring dialogs without mission side effects. |
| analysis/vision.py | Restore tracked regional vision and account for actor and ping lifetimes. |
| compiler/frames.py | Allocate typed storage and emit owner, schema and preflight checks. |
| templates.py | Load Galaxy files and validate callback placement. |

## Runtime order

Edit shared Galaxy routines in [galaxy](galaxy/). Python emits the statements that depend on the input map. [Lifecycle.galaxy](galaxy/Lifecycle.galaxy) defines five substitution points.

1. `install` registers callbacks once and records original unit handles.
2. `capture` supplements the map variables on normal and recovery saves.
3. `before_load` runs after the mod validates the save and captures recovery data.
4. `restore` follows variable restoration. It reconciles markers, listeners and the visible stage.
5. `continuations` registers resumable work with the mod.

Run `python run-tests.py` from the parent directory with Node.js available. Regenerate maps from the original source after changes.

## Local callback coverage

A CustomWait row identifies a converted callback and its local file. Use a single global trigger declared in that file before the callback and assign it once with a literal TriggerCreate name. The callback must take two boolean arguments and use a simple action guard. Avoid direct calls, multiple registrations, conditional side effects before the guard and invocation-dependent return values. Expanded leaves an ambiguous definition in place. Check CustomRisk, Blocked and Unsupported rows before shipping. The tool writes only to the prepared map copy.

## Visibility and UI

The adapter can reconstruct a revealer assigned from a known region factory when it can track releases and the player is fixed or matches the array index. It removes future revealers, remaps restored owners and keeps a matching live region. This does not rewind the engine's history of explored terrain. An unused revealer is guarded at capture. If another script populates that handle, capture stops. Dynamic enabled states without an observable lifetime remain unsupported.

The generator can rebuild simple image dialogs from a restricted sequence of UI calls, including a player-indexed field. It copies constant arguments and restores the dialog and image references. Unknown calls, alternate factories and dynamic arguments exclude that recipe.

## Hand-written Galaxy

Expanded reads mutable global declarations in reachable local includes and matching Custom Script definitions. It supports non-GUI identifiers, nested records, fixed arrays and array dimensions derived from positive integer constants and simple sums. It excludes declarations inside functions. The existing typed bindings also handle these values. See ScriptGlobal, Supported, Partial, Unstable and Unsupported in the TSV. ScriptPauseGuard identifies directly registered event handlers gated during UMS holds.

A components directory without a Triggers file can use one void InitMap() entry. Expanded keeps a transformed copy of the authored script in Base.SC2Data/UMSMapSource.galaxy. The generated editor Custom Script registers its initializer. The standalone command adds the installed UMS mod dependency. The Windows wizard embeds UMS. Script-only maps must keep startup synchronous and avoid colliding with generated editor initialization names. A dynamic function reference is reported as unsupported. Use --strict to reject known gaps before publishing.

The Script Lab builder uses the same compiler to prepare a mixed GUI and Galaxy fixture. Run python build_script_lab.py with an empty output directory. In game, send -crystal, save, send -crystal again, load and check -status. The expected label changes from Beacon 2/2 back to Crystals 1/2. Send -delay to test the two consecutive waits and the final award of 20 minerals.

## Safe capture

Wait analysis recognizes Galaxy's native wait functions and conditional synchronous TriggerExecute calls. Only supported waits become parked frames. Native sound, bank and animation waits can block capture while active. For computed callback names, the generated registry tracks up to 512 live handles independently of the 512 parked frames. Overflow blocks further snapshots for that session. The registry cannot track creation or disposal inside an external mod.

Use --analyze to inspect the call graph, coverage and risks before generating a map. Use --expanded --strict to reject known blockers. A clean report does not cover hidden engine state or unknown external scripts.

The generator specializes finite call paths. Locals, arguments and the execution position are stored by invocation. A per-owner queue joins restored frames to their original trigger in checkpoint order. The pool holds 512 active frames. The controller checks registered active counts before normal and recovery captures. It validates each bank candidate before stopping the old timeline. The mod restores world references before loading the frames.

A parked unit reference or unit group must still resolve against the snapshot registry. A missing unit or incomplete group blocks capture. Restoring fewer units than the saved group size fails the continuation.

Timing between bookmarks and the initial value of a fade without a prior tracked value are estimates. Check the first difference in Restore Report against the same checkpoint and player mapping. The diagnostic sample covers unit type, owner, XY, life, standard resources and completed upgrades. It cannot certify multiplayer synchrony.


## 0.31 action coverage

The call graph propagates suspensions through ordinary functions and map library helpers. The library effect index includes conditional waits. A literal false blocking flag on TriggerExecute or its by-name wrapper is nonblocking. Use --dependency for each folder with extracted Galaxy definitions. Declarations alone cannot establish behavior. The scanner follows static calls, so inspect indirect callbacks and closed libraries separately.

LibraryEffect counts possible suspension points before conversion. TimerCondition marks simple NativeLib timer thresholds with a stable timer and literal arguments. The compiler polls them in game time. FilmContinuation marks supported movie paths. Blocked or LibraryWait can require waiting for a handler to return before saving. Neither is evidence of resumable execution.

Expanded routes editable GUI calls through the same mod adapters as observed Galaxy calls. ActionSite records original calls. Unit scale uses the last observed percentages. Height interpolation uses mission time. Before the first observed change, the fallback is 100 percent scale and zero offset. UI mode is replayed after releasing the overlay. Skin restoration reads PlayerSkin. Fog sampling cannot reconstruct every cliff edge. Large UI grids require surviving controls and a known parent binding for relative positions.

ScriptGlobal includes supported fields in embedded map libraries, including arrays and currency. ExternalBank marks a handle whose persistent file remains outside checkpoint control. To avoid mixing generations use a new map ID when rebuilding a campaign for 0.31.

## Compiling a library call

Use the map's original components with a matching SC2Mod or a matching embedded library. Keep extracted Galaxy sources outside the author map. To include a private mod and the matching game sources in a conversion, use

    python scenario_bind.py MyMap.SC2Map --expanded --retain-ui --dependency GameSources --dependency PrivateMod

The converter can also read one source folder per line from ums-sources.txt beside scenario_bind.py or the frozen wizard. UMS_GALAXY_SOURCES overrides that file. Separate environment paths with the platform path separator. Explicit --dependency paths are added to either set. Only include dependencies actually available in your map. Do not mix different builds. The converter works on a copy and does not install dependencies. It can emit parts of referenced procedures in the prepared map. Review the source licenses before publishing. The portable packages contain no game sources.

The compiler scans reachable map scripts and indexes possible suspension paths through uniquely defined external functions. It specializes a call at the caller, preserving typed locals and moving an early return to the exit of its own function. Recursive entry dispatch is limited to eligible void, no-argument edges. The outer caller waits for the restored child instead of issuing its call again. A managed join requires a single child with a saved frame. An ambiguous instance or an opaque active child can prevent capture. This includes callbacks implemented privately by the engine. A nonblocking trigger launch does not need a join.

Timed waits use the selected game, real or AI clock. A simple end-relative SoundWait after SoundPlay uses a queried duration to estimate time left after a reload. The original sound is not played twice. A portrait, synchronization barrier or trigger event requires a valid target on restore. Arbitrary handle lifetimes, engine-private resources and external progress are outside this model.

Run audit-actions.py on an extracted source tree, then audit-continuations.py with its output folder, a baseline audit.json and the source directory. Resolved.csv keeps editor templates and inline code separate from inferred symbols. Continuations.csv records code generation with symbolic arguments and a fixed timer example. Timed and Conditional describe generated code. Both require validation in a running map.

### Auditing Galaxy calls

Expanded emits one GalaxyCall row per direct call inside an indexed function. The row gives the source location, caller, callee and classification. MapFunction includes map helpers. AdapterTarget identifies a native or library action with an observer. DirectCall means the call has no dedicated observer in this registry. These are source counts, including calls inside arguments. The wizard also inserts initialization code. AdapterBypass records a raw target remaining in a generated function outside the UMS implementation. Strict mode rejects these findings. Review dynamic callbacks and external functions separately.

Run `python audit_actions.py <TriggerLibs> <source.galaxy> <generated.galaxy>` from src with NATIVE pointing to NativeLib.TriggerLib. Use the directory containing natives.galaxy, AI.galaxy and NativeLib.galaxy. The checker reads supplementary declarations from natives_missing.galaxy beside NATIVE. It checks adapter signatures, GUI parameter IDs and return types, then direct call arities in each supplied script. It reports names absent from the SDK and the script, including declarations from unprovided includes. Runtime property availability, dynamic dispatch and gameplay effects still need testing.

UMS Setup writes ScriptSnapshot rows for Edit and Game. To check a report, run
```powershell
python audit_actions.py path/to/TriggerLibs MyMap_UMS.SC2Map/MapScript.galaxy --report MyMap_UMS.tsv
```
For the authoring project supply the Edit script and add `--role Edit`. Use the unpacked components. The checker compares script bytes, reachable local Galaxy includes, Triggers, DocumentInfo and BankList.xml when present. It tracks external include names only. A matching report does not verify assets, external mod versions or game state.
