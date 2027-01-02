# Universal Multi Save

## Native Windows work in progress

Build the current wizard and CLI with Rust and PowerShell. Run the following from the repository root with a fresh destination. The optional installer also needs Inno Setup 6.

```powershell
.\src\build_setup.ps1 -Output .\dist\native -Installer
.\dist\native\UMS-Setup.exe
```

Keep the portable folder together. Drop an editable map onto the wizard and select **Build Expanded**. The resulting `_UMS.SC2Map` is separate from the original. The CLI and GUI share the same compiler, including the bundled Recovery JavaScript frontend and Galaxy templates. The native package runs without Python. The Python reference and its optional Rust bridge remain available for migration comparisons. See [field transfers](docs/rust-transfer.md) and [offline results](docs/native-expanded-preview.md) before testing. Use fresh checkpoints for this build.

## Earlier Preview 3

**1.0 Preview 3** is an interim Windows build for offline testing. The wizard
prepares a separate playable map. The expanded compiler uses Rust, Python
and the Recovery syntax tree. The game runs Galaxy. See the [Preview 3 notes](docs/preview-3.md) and
[migration checks](docs/pre-1.0-coverage.md) for coverage and known gaps.

See [field transfer architecture](docs/rust-transfer.md) for the current Rust modules and verification rules. The [twelve-map source comparison](docs/native-coverage-r2758.md) covers the standalone CLI and its limits.

## Public build 0.49

**Offline test build.** Map preparation and automated checks do not certify a full playthrough. Multiplayer is unverified. [Stable 0.43](https://github.com/VoVanRusLvSC2/UniversalMultiSave/releases/tag/v0.43) remains available. Rebuild from the original map. Version 0.49 uses separate UMS12 banks. Keep your 0.43 map for previous UMS11 checkpoints. [Testing status](https://github.com/VoVanRusLvSC2/UniversalMultiSave/blob/v0.49/docs/verification-049.md)

**Drop an editable map → play Name_UMS.SC2Map.** Explorer selects the new file next to the original. No editor or Python is required. To reverse the build, click **Remove UMS**, select the gameplay map and confirm. The wizard creates a separate **Name_UMS_Clean.SC2Map**. Use **Export recovery ZIP** to keep a private backup for another PC. Without the matching archive or local cache, use your original.

**Inspect Galaxy** with **Advanced settings → choose original → Analyze map → Explore Galaxy tree**. The private HTML report includes the source. It links syntax, types, declarations, event bindings and control flow. Unsupported syntax, unknown symbols and uncertain types remain visible.

[12-map results](docs/status-049.md) · [Project structure](#project-architecture) · [0.49 checks](docs/verification-049.md) · [Russian guide](docs/ru.md)

Rebuild gameplay copies from the editable original for multipart saves. Each A/B generation can use up to 32 files per player. Keep all files with the same bank prefix together. [Map checks](docs/maps.md) · [0.42 validation](docs/verification-042.md)

[Russian guide](docs/ru.md) · [Public builds](https://github.com/VoVanRusLvSC2/UniversalMultiSave/releases) · [Expanded command line](src/scenario_bind.py)

Multiplayer checkpoints for StarCraft II custom maps. A single GUI action starts the shared checkpoint browser. The optional scenario adapter adds access to map-owned state.

[Download the mod](./UniversalMultiSave.SC2Mod) · [Test map](./UniversalMultiSave_Test.SC2Map) · [GUI library](./UniversalMultiSave.SC2Lib) · [Author guide](./src/README.md)

## Project architecture

The diagram follows the development branch. Downloadable 0.49 builds predate
the Rust migration. The reference Expanded compiler uses Python and QuickJS. The standalone Rust CLI and [native Windows wizard preview](docs/rust-transfer.md#native-windows-preview) handle source coverage, [handler compilation](docs/expanded-editor-verification.md#standalone-handler-compilation), basic builds, experimental Expanded builds, repacking and recovery. The native path uses the bundled Recovery JavaScript frontend and requires no Python installation. It stops before publication if required field transfers are missing.
Rust runs during map preparation. The game runs Galaxy.

```mermaid
flowchart TD
    Map["Editable SC2Map"] --> Host["Windows wizard / CLI"]
    Host --> Request["Rust project settings and private workspace"]
    Map --> Native["Rust CLI and native wizard preview"]
    Native --> Request
    Request --> IO["Component reader and archive adapter"]
    IO --> Sectors["Rust inventory and StormLib extraction"]
    Sectors --> Metadata["Rust MapInfo reader and UMS12 bank names"]
    Metadata --> Preload["Rust startup actions and bank declarations"]
    Sectors --> Src["MapScript, Triggers and local libraries"]
    Src --> GUI["Rust editor tree and external library order"]
    GUI --> Analysis
    Src --> Lexer["Rust source views, lexer and delimiter matcher"]
    Lexer --> Preload
    Preload --> Build
    Src --> VM["Rust QuickJS host and isolated worker"]
    VM --> AST["Recovery AST and symbol resolution"]
    AST --> Handlers["Rust handler compilation from staged map"]
    Handlers --> Fields["Classify values, timers and presentation fields"]
    Fields --> Roles["Resolve bank, invocation, repaint and registry ownership"]
    Roles --> VerifyHandlers["Owner, entry and wait-site verification"]
    VerifyHandlers --> NativeReport["Wizard tree and CLI handler artifact"]
    VM --> Cache["Query cache keyed by engine, rules and input"]
    AST --> Positions["Rust source positions and declaration checks"]
    Positions --> Calls
    Lexer --> Calls["Rust call sites and statement boundaries"]
    AST --> Storage["Rust globals, record and alias expansion"]
    AST --> Types["Rust type inventory and initialization diagnostics"]
    Types --> Check
    AST --> Lifetime["Rust control and parent lifetime checks"]
    Lifetime --> Registry
    Calls --> Effects["Rust callback resolution and wait propagation"]
    Effects --> Analysis["State changes and object lifetime"]
    Storage --> Analysis
    Analysis --> Registry["ObjectRegistry and UIGraph"]
    Registry --> Axes["Rust UI ownership and relative anchors"]
    Axes --> Plan["Field layout, UI, world and event bindings"]
    Plan --> Order["Rust phase barriers and dependency ordering"]
    Plan --> Keys["Rust field and journal keys"]
    Keys --> Codecs["Rust field codecs, sparse arrays and handle checks"]
    Codecs --> Emit
    Plan --> Triggers["Rust trigger registration, subscriptions and preflight"]
    Triggers --> Emit
    Order --> Emit["Field and widget transfer"]
    Calls --> Statements["Rust structured statements"]
    Statements --> Flow["Rust control flow and live references"]
    Effects --> Split["Rust helper expansion and recursive entry planning"]
    Split --> Flow
    Flow --> Slots["Typed frame slots and array cells"]
    AST --> Entry["Rust event capture and fresh entry"]
    Entry --> Workers
    Slots --> Workers
    Analysis --> Workers["Worker plans and UI handoffs"]
    Workers --> Resume["Rust continuation emitter"]
    Emit --> Build["Rust library insertion and localized assets"]
    Resume --> Schema["Rust UMS12 frame signatures"]
    Schema --> Build
    Build --> Verify["Rust recovery ZIP, packing and byte verification"]
    Verify --> Check["Independent packed-script checks"]
    Lexer --> Check
    Check --> Play["Gameplay copy with UMS"]
    Play --> Runtime["Galaxy runtime"]
    Runtime <--> Banks["UMS12 A/B checkpoint parts"]
    Verify --> Undo["Private recovery data"]
    Undo --> Clean["Remove UMS and compare original components"]
```

| Responsibility | Entry points |
| --- | --- |
| Source and archive handling | [CLI](src/scenario_bind.py), [wizard](src/wizard), [map I/O](src/map_io) |
| Component metadata | [archive sectors](rust/map/src/sectors.rs), [MapInfo and bank names](rust/map/src/lib.rs), [startup validation](src/map_io/preloads.py), [publication](src/map_io/publication.py) |
| Native map builds | [request](rust/map/src/project.rs), [transaction](rust/map/src/build.rs), [basic mode](rust/map/src/basic.rs), [runtime and locales](rust/map/src/embed.rs) |
| Entry points | [GUI actions](rust/map/src/startup.rs), [script-only conversion](rust/map/src/script.rs), [local mods](rust/map/src/mods.rs) |
| Recovery | [source evidence](rust/map/src/evidence.rs), [undo archive](rust/map/src/recovery.rs), [standalone export](rust/map/src/export.rs) |
| Native compiler code | [Rust core](rust/galaxy/src/lib.rs), [temporary host adapter](rust/bridge/src/lib.rs) |
| Recovery runtime | [VM and query limits](rust/recovery/src/lib.rs), [cache records](rust/map/src/cache.rs), [host adapter](rust/bridge/src/vm.rs) |
| Syntax coordinates | [source views](rust/galaxy/src/source.rs), [UTF-16 conversion](rust/galaxy/src/positions.rs), [cross-chunk checks](rust/galaxy/src/recovery.rs) |
| Call graph and waits | [call syntax](rust/galaxy/src/calls.rs), [callbacks](rust/galaxy/src/triggers.rs), [wait propagation](rust/galaxy/src/effects.rs) |
| Storage and layout | [declaration index](rust/galaxy/src/declarations.rs), [record expansion](rust/galaxy/src/storage.rs), [bank keys](rust/galaxy/src/keys.rs), [anchors](rust/galaxy/src/layout.rs), [ordering](rust/galaxy/src/schedule.rs) |
| Syntax and semantics | [Recovery queries](src/ums_scenario/frontend/recovery), [symbol analysis](src/ums_scenario/semantics) |
| Editor and libraries | [trigger graph](rust/map/src/gui.rs), [library order](rust/galaxy/src/libraries.rs), [handle inference](rust/galaxy/src/handles.rs) |
| State analysis | [type audit](rust/galaxy/src/audit.rs), [field codecs](rust/galaxy/src/codecs.rs), [UI lifetimes](rust/galaxy/src/widgets.rs), [frame signatures](rust/galaxy/src/schema.rs), [map references](rust/map/src/references.rs) |
| Ownership and planning | [object evidence](src/ums_scenario/analysis/object_registry.py), [transfer plan](src/ums_scenario/compiler/transfer_plan.py) |
| Code generation | [phase scheduling](rust/galaxy/src/transfer/phases.rs), [widget reconstruction](rust/galaxy/src/transfer/surface.rs), [field transfer](rust/galaxy/src/transfer/pipeline.rs) |
| Helper calls | [expression lowering](rust/galaxy/src/inline.rs), [recursive entry planning](rust/galaxy/src/frames/recursive.rs), [worker generation](rust/galaxy/src/frames/resume.rs) |
| Suspended locals | [statement tree](rust/galaxy/src/statements.rs), [control flow](rust/galaxy/src/liveness.rs), [locals](rust/galaxy/src/liveness/locals.rs), [slot sharing](rust/galaxy/src/frames/allocation.rs) |
| Library callbacks | [dependency ownership](rust/map/src/library/bindings.rs), [Recovery call sites](rust/recovery/src/projection/library.rs), [timer readers](rust/map/src/library/loops.rs), [start and stop rewrites](rust/map/src/library/lower.rs) |
| Frame assembly | [worker evidence](rust/map/src/gui/receipts.rs), [runtime and dispatcher](rust/map/src/gui/runtime.rs), [migration checks](docs/expanded-editor-verification.md) |
| Editor workers | [GUI actions](rust/galaxy/src/frames/gui.rs), [handler identity](rust/galaxy/src/frames/handlers.rs), [timer waits](rust/galaxy/src/frames/timers.rs), [countdown windows](rust/galaxy/src/frames/timers/countdown.rs) |
| Continuations | [event capture](rust/galaxy/src/frames/entry.rs), [suspension sites](rust/galaxy/src/frames/continuation.rs), [guarded branches](rust/galaxy/src/frames/continuation/emit.rs), [frame transfers](rust/galaxy/src/frames/slots.rs) |
| Execution and storage | [wait workers](src/ums_scenario/compiler/worker.py), [Galaxy templates](src/ums_scenario/galaxy), [runtime](src/mod) |
| Validation | [packed checks](src/ums_scenario/verification), [archive recheck](tools/recheck_archives.py), [reverse conversion](tools/check_roundtrip.py) |

The Rust map and Galaxy crates work independently of Python. The Recovery
crate embeds QuickJS and runs the vendored JavaScript language tools.
It passes Galaxy source to the parser as data. A fresh worker with a larger
stack can retry a pure query. An instrumented VM never shares query results.
Changes to the native binary invalidate cached queries, including changes to
the embedded VM. [Migration checks](docs/pre-1.0-coverage.md)

The Python wizard uses PyO3. The standalone Rust CLI also supports
experimental Expanded builds with the bundled Recovery frontend.
See the [compiler audit and static regression protocol](docs/compiler-audit.md)
for analysis boundaries, transfer proofs and runtime verification gaps.

**Migration contract.** Keep original source coordinates, field identities,
UMS12 keys and ordering stable. Compare packed maps and reports across
revisions, then remove UMS from temporary copies and compare components.
A matching report alone cannot prove that a checkpoint resumes correctly.

### Building the native compiler components

Use a Windows MSVC Rust toolchain, Cargo and the Python interpreter used
by the wizard. Run these commands from the repository root in PowerShell.

```powershell
cargo test --locked --workspace
./tools/build_native.ps1
$env:UMS_REQUIRE_RUST = '1'
Push-Location src
try {
    $env:PYTHONPATH = (Get-Location).Path
    python -B tests/test-native-lexer.py
    python -B tests/test-source-positions.py
    python -B tests/test-query-cache50.py
    python -B tests/test-generated-definitions49.py
    python -B tests/test-native-calls.py
    python -B tests/test-native-effects.py
    python -B tests/test-native-metadata.py
    python -B tests/test-native-sectors.py
    python -B tests/test-ui-order.py
    python -B tests/test-build-cache50.py
} finally {
    Pop-Location
}
```

The wizard and source CLI require the local native extension for map operations.
Differential tests compare native results with historical implementations under `src/tests`.
Close processes using the local extension before rebuilding it on Windows.
Rebuild after changing Rust code or Python interpreters. An incompatible
extension fails at import so a batch cannot mix old and new compiler APIs.
The installer build invokes the native build before freezing the wizard.

### Standalone Rust CLI

The Windows CLI analyzes Galaxy and creates basic world checkpoints. Use the expanded wizard
for mission variables, event bindings and wait continuations. The prepare command
requires an explicit `--basic` flag to prevent accidental loss of coverage.

Run the following from the repository root in PowerShell with a Windows MSVC
Rust toolchain. Choose a new output directory. The script runs a round-trip
test on both a GUI project and a script-only map before copying the files.

```powershell
./tools/build_map_cli.ps1 -Output ./dist/ums-map
./dist/ums-map/ums-map.exe --coverage ./Example.SC2Map --dependency ./Library.SC2Mod
./dist/ums-map/ums-map.exe --coverage ./Example.SC2Map --audit-all > audit.json
./dist/ums-map/ums-map.exe --prepare ./Example.SC2Map --basic
./dist/ums-map/ums-map.exe --remove ./Example_UMS.SC2Map
```

Keep `ums-map.exe`, `ums_scenario`, `packer` and `UniversalMultiSave.SC2Mod` together.
The read-only `--coverage` command accepts a packed map or component directory, follows local
includes and prints JSON to standard output. Repeat the optional `--dependency`
argument for external Galaxy source directories. The report lists functions,
suspension paths, observed calls, layout bindings and unresolved includes.
Add `--audit-all` to include linked syntax trees, the SDK and editor data classes,
the action catalog and the state dependency graph. This option can produce
large reports. Redirect the output to a file outside the map.
Coverage does not build Expanded or verify saved game state. Only use
`--compiler-data` with a trusted UMS installation containing the bundled
Recovery language tools.
The CLI publishes a separate map next to the original and stores its private
recovery ZIP and report in the wizard cache. For a different computer pass
`--backup ./recovery.zip` to `--remove`. A packed output is extracted and
checked against the staged files before publication. Use `--repack` on
a previously prepared gameplay component directory.

### Comparing expanded builds

To compare the packaged wizard with a reference build, pass the same editable
inputs and the original QA manifest. Use fresh output directories for the two build runs.
Use an absolute path for the cache. Private QA maps stay outside the repository.

```powershell
python tools/batch_recovery.py @maps --out $sourceRun --cache $cache --jobs 3
python tools/batch_recovery.py @maps --out $exeRun --cache $cache --jobs 3 --baseline "$sourceRun/manifest.csv" --executable "$PWD/src/dist/UMS-Setup.exe"
python tools/check_roundtrip.py "$exeRun/manifest.csv" $originals --jobs 2
```

Here `$maps` is an array of map paths in `$originals`. The loader starts the
EXE with its own local app data and no `PYTHONPATH` or `PYTHONHOME`. A separate
source process inspects the packed Galaxy. Compare the report and archive
digests in both manifests when testing a behavior-preserving port.

See [12-map source and packaged build results](docs/pre-1.0-coverage.md) for the scope of the
archive checks. Mixed-revision results and offline simulations cannot certify
an in-game restore or a release candidate.

## Engineering guide

The [compiler walkthrough](src/ums_scenario/README.md) follows a dialog across a
suspended handler. See the [restoration roadmap](docs/scenario-restoration-roadmap.md)
for the twelve offline scenarios and the
[development evidence](docs/verification-049.md) for what has actually been checked.

## Using 0.49

This build analyzes private asynchronous callbacks across local files,
uses typed event responses and validates generated continuation bodies
with the Recovery parser. A temporary image can be recreated for a
recognized constructor and movement loop. Unknown handle lifetimes still
require testing. Use a fresh checkpoint when rebuilding the scenario.
Checkpoints from a different worker schema may be rejected.


Windows packages include the Galaxy Trigger Recovery language core and its QuickJS runtime. For Python source builds install `python -m pip install quickjs-ng==0.18.0.2`. The `--analyze --audit-all` report includes syntax trees, trigger registrations, source ranges and parser diagnostics. Scripts with unsupported syntax can still require conservative fragment analysis. [Tree format and attribution](src/ums_scenario/frontend/recovery/README.md).

Run `python tools/view_tree.py MapScript.galaxy tree.html` from the repository root to inspect trigger registrations, function bodies and nested calls offline. Keep the report private because it embeds the input source.

The compiler supports up to 1,024 registered trigger owners with 512 simultaneous wait slots. The Windows wizard builds a separate gameplay copy. [Map results and limitations](docs/maps.md).

Format 11 banks persist across games. Start the same map with the same bank ID, version and player setup, then choose an older checkpoint before saving again. Keep the same SC2 profile and all bank parts. Expanded builds compare the stored map revision before changing the world. Older saves without a revision still need compatible field and wait layouts.

Drop the original map on the Windows wizard or its EXE. The wizard builds the playable copy and selects it in Explorer. Open **Advanced settings** before choosing a map to analyze it, customize the bank ID, player slots and local mods, or remove UMS.

For component maps run `python scenario_bind.py MyMap.SC2Map --analyze --audit-all` from `src`. The report lists each call with its file, owner, line and source offsets. Unclassified entries and SDK disagreements require review. An adapter entry alone does not establish that the action survives a load.

## Windows installer

Run [**UMS-Installer-0.49.exe**](https://github.com/VoVanRusLvSC2/UniversalMultiSave/releases/download/v0.49/UMS-Installer-0.49.exe) or use [**UMS-Setup.exe**](https://github.com/VoVanRusLvSC2/UniversalMultiSave/releases/download/v0.49/UMS-Setup.exe) directly. The installer includes the wizard, mod, library and test map. It leaves the game directory unchanged. To uninstall, use **Uninstall Universal Multi Save** in Start or remove the app in Windows Settings. Maps, banks and private recovery data stay in place.

## New in 0.37

[Download the Windows setup and release files](https://github.com/VoVanRusLvSC2/UniversalMultiSave/releases/tag/v0.49). Rebuild from the editable source to update an embedded copy.

Expanded shares 47 action adapters between GUI triggers, map functions and embedded libraries. The TSV lists Galaxy call sites and reports potential bypasses. Setup records SHA-256 digests for the Edit and Game scripts, nested local includes, trigger XML and available map metadata. Run the [call audit](src/ums_scenario/README.md#auditing-galaxy-calls) before relying on a previously generated report. External include names are listed separately. External mod contents and map assets are outside this check.

### Wave boards and team requests

Rebuild from the editable map and save a new checkpoint. Expanded tracks board creation, cell text (including headers), icons, text colors, font sizes, anchoring and observed visibility. It maps supported board variables to the restored handles. Unassigned image textures are skipped. A checkpoint made before this update contains no board cell history. The limits are 128 live boards and 2048 distinct cells per board.

Keep the editable original and the private recovery ZIP.

## Changes in 0.34

Rebuild the map from its original source. An embedded copy carries its own scripts, so installing the new mod alone leaves its old handlers intact.

Expanded now checks the wait flag on both Galaxy player transmission calls. It saves the continuation before a blocking line, remembers the bookmark and resumes after the estimated remaining time. It does not replay the line or seek its audio. Empty map text is saved as a real empty localized value. An error in the adapter now keeps its specific diagnostic. See the [verification report](ValidationReport.md).

## Checkpoint safety

Expanded checks the number of active invocations against the saved frames for each managed trigger. A known unsafe handler or an exhausted pool blocks capture and leaves the prior checkpoint available. Finish the action and retry. There is no automatic replay from the beginning. Map authors can call `UMS_SaveStage` at quiet boundaries. Players can also save anywhere the check passes.

Local Galaxy includes and matching GUI Custom Script definitions can provide resumable callbacks. Expanded checks native suspension points and tracks computed trigger registrations in editable code. An active opaque callback blocks capture. Check the TSV for `CustomWait` and inspect `CustomRisk` when the converter cannot prove a single owner or separate conditions from actions. Worker triggers are stopped after the recovery snapshot. Restored invocations follow checkpoint order even when the frame pool wraps.

Expanded also binds hand-written globals and arrays of records. A script-only components folder with one synchronous `void InitMap()` can be prepared without an existing trigger tree. The [Script Lab](UMS_ScriptLab.SC2Map) tests the return from two completed crystals to one and a delayed payout. See the [fixture source](src/build_script_lab.py).

Each map gets two new format 11 banks. Keep the 0.28 files for the previous release. Run the [Stress Lab](UMS_StressLab.SC2Map) with `-stress` to test 512 simultaneous waits and the [Cinematic Lab](UMS_CinematicLab.SC2Map) with `-fade` and `-show` to test reversing a fade. See the [generator guide](src/ums_scenario/README.md).

The checkpoint restores the playable rectangle and individual unit pauses. Expanded also tracks supported terrain switches and periodic trigger schedules. The HUD shows checkpoint time after a restore. The diagnostic window is for bug reports. See [verification](ValidationReport.md) for limits and client tests.

## First map on Windows

1. Drop the original map into UMS Setup 0.49.
2. Explorer selects the new file automatically. Share only `Name_UMS.SC2Map`.

Edit your original and rebuild after changes. The wizard keeps the report and recovery data under `%LOCALAPPDATA%\UniversalMultiSave\builds`. Use **Remove UMS** on the same PC. Older builds may require the matching recovery ZIP. Existing files are preserved.

From source use `python setup_ums.py --remove Demo_UMS.SC2Map`. Optionally pass `--backup Demo_UMS.ums-undo.zip`. Only use a trusted recovery file for the exact build. Older maps need the original editable source or a matching recovery file.

The minimap sampler skips global fog and mask overrides and players in cinematic mode. A completely explored legacy grid without a recorded fill or visibility modes can contain cinematic reveal data. When both modes are enabled, UMS clears that ambiguous history and counts it as unknown. New checkpoints distinguish a genuine full grid. Main actor animation commands preserve named channels, flags, blend, speed and time overrides. The cursor is estimated. Engine-selected locomotion and combat frames depend on restored unit state and orders. Hidden renderer state is unavailable.

For archives with missing file lists or unsupported storage, export editable components in the editor first. The wizard reads human seats from MapInfo v39. Supply a comma-separated list such as **1,3,4** in **Player slots** for other versions. Use a stable, unique ID for each mission. Keep editing the original and regenerate the copy on every update. Use **View report** for coverage limits.

## Manual installation options

| Goal | Use |
| --- | --- |
| Save the world and team through F10 | **SC2Mod** and one **load_UMS** after preparing the map banks |
| Install multiplayer bank preloads without scenario changes | Use **--banks-only** on a clean components map, or add literal preloads in the editor |
| Save specific mission values, timers or a scripted sequence | Optional GUI actions in the mod |
| Bind supported map globals, GUI records, live controls and trigger enablement automatically | Run **scenario_bind.py** once on a clean components copy |
| Resume supported game-time and real-time Wait actions, branches and loops | Add **--expanded** to that command |
| Keep buttons alive after a GUI destroy action | Add **--retain-ui** for maps with persistent choices |

Players never run Python. Authors can enter literal bank preloads manually or use the Expanded folder. Expanded includes bank preparation.

## Saving in 0.49

In **F10 → Custom Save Settings**, keep the suggested name or edit it and select **Save game**. Players can use Russian or English letters, digits, spaces and basic punctuation. Names can repeat. The limit is 32 characters. After a successful save, gameplay resumes. Open the menu again to load a checkpoint by name and mission time.

**Clear bank → Delete saves?** permanently removes your copies for this map ID and version from both banks. Cancel keeps them. Teammates retain their copies. Sort changes stage order.

Solo browsing pauses the mission. In multiplayer, any active human can request a manual save or load. The requester votes yes automatically. Everyone else has 30 seconds to accept. One decline, a timeout or a player leaving cancels the request. The mission continues during voting. Scripted saves and automatic mission loads retain their existing policy. The shared hold begins on save or when a load is approved. A failed manual save keeps the draft for the next attempt. Scripted checkpoints still use the title supplied by the author.

**SC2Mod** holds units, AI, mission clocks, cooldowns, charges, known timers and sound channels. **Expanded** also protects supported map actions, tracks direct camera moves, subtitle requests, sound commands and movie players, and preserves managed wait deadlines. Rebuild a fresh copy from the original map with the matching mod and script. Players need no Python installation.

A soundtrack can restart at the saved cue. Camera interpolation and subtitle duration are estimates. Private engine threads and unobserved events may advance. See [coverage and limitations](docs/restore-026.md).

## Preparing a map without the wizard

Run the optional preflight from a clean **components folder** containing MapScript.galaxy and Triggers. The report goes beside the source. It lists local include paths, calls, layout frames, candidate bindings and conversion risks. Use a fresh report filename on another run.

~~~powershell
python scenario_bind.py MyMap.SC2Map --analyze
python scenario_bind.py MyMap.SC2Map BeforeRelease.json --analyze --dependency MyMod.SC2Mod
python scenario_bind.py MyMap.SC2Map --expanded --retain-ui
~~~

Expanded mirrors direct writes to control size, visibility, availability, color and tooltip. It captures successful catalog mutations per player. Loading restores the pre-change baseline and applies the saved absolute values. Missing writes stay unknown. See **Restore Report → Scenario → Details** and the [support table](docs/restore-024.md).

**Blocked** identifies a handler that cannot safely resume while active. **GuardedWait** only lets the old thread exit. Review **NativeWait**, **LibraryWait**, **Unsupported** and **Unstable** before testing a public map. An external callback without an observable handle can escape the runtime check. Use --analyze and --expanded --strict on separate runs to reject known coverage risks before writing the output map.

[Scenario Lab](UMS_ScenarioLab.SC2Map) exercises a destroyed window and nested waits. [Combat Lab](UMS_CombatLab.SC2Map) exercises production, custom resources and batch spawning. Both require the matching installed mod. [Test instructions](ValidationReport.md).


**Use the matching mod and generator.** Format 10 uses a separate pair of bank files. Older checkpoints stay on disk. Prepare a new components copy for this version.

**World restoration.** UMS reads additional cost rows, shared charges, command auto-cast, behavior stacks, production progress, rally links and queued targets. Reused buildings also receive their combat state. See the [property matrix](docs/restore-024.md).

**Scenario restoration.** Expanded records known timer starts and window builders, guards missing control fades and remembers selected visual actions. The Restore Report includes Verify and a payload breakdown. Expanded starts in Extended mode. A replay can fire map events or consume resources. Use UMS_SetRestoreMode(0) after the generated binding for conservative order replay.

**Map-specific banks.** Each map ID owns two alternating files. Format 10 groups four object records per key and keeps the first behavior inside each record. A failed write now identifies the first missing key or read-back mismatch. The previous generation is retained when available. Start with a new checkpoint.

**More game-time waits.** Expanded can move eligible one-shot library startup delays into the map scheduler while retaining the original UI actions. It can also prepare an uncalled GUI helper for later invocation without launching it during initialization. In the private KSP 3 test build, all 196 source waits have generated continuation points. This is a compilation count. It does not measure live gameplay success.

## Campaign support

**Campaign attacks.** The mod saves two flags per unit that control wave recruitment and targeting. Expanded links supported game-time attack events to registered timers. It captures the remaining delay and period. On campaign maps it checks live wave membership, the main town and attack or defence goals. It only reapplies APM settings seen in generated actions. An ambiguous wave keeps its unit orders. UMS never calls the mission's wave sender to reconstruct a previous attack. Safe mode skips campaign startup, town changes, wave additions and target changes.

**Cutscenes.** Expanded can reopen a full-screen campaign movie in its own player, track parallel scenes and rejoin a supported end-of-movie wait. Open Restore Report → World → Details for controller, wave goal and movie counts. An opened movie can still differ in timing, sound or internal events.

**Nested functions.** Expanded now accepts longer direct call sequences, including simple assignments from functions with a single final return. See [the conversion rules](#how-expanded-resumes-a-trigger). Rebuild from the original map with the matching mod and script, increment the compatibility version and create a fresh checkpoint.

## Multiplayer and checkpoint selection

**Continue a four-player save with three people.** Leave the absent player's original slot open. The army, wallet and technology stay in that slot. Mutual allies get unit control. The default policy requests confirmation. Strict mode requires the saved participants. A computer occupying the missing seat or a vacant owner without an eligible ally makes that copy incompatible. A later checkpoint keeps the vacant seat and its original access rights.

**Recover the newest compatible checkpoint.** UMS tries both banks of every connected participant. A newer copy with an incompatible team no longer blocks an older valid revision. The list previews compatible metadata. Manual load verifies the contents after approval and before changing the world. Check the stage title on the prompt and the skipped-copy count in Restore Report.

**Resume more of the mission.** Expanded now recognizes nested calls to simple map helpers, timer-array matches, blocking film boundaries, live button keys and selected runtime events. Campaign maps using AICampaignStart can preserve 36 readable AI options on running computer players. See the [Russian coverage report and test procedure](docs/ru.md#что-возвращает-версия-028).

## Bank files

Use a **new checkpoint**. File names use UMS12, the case-stable map ID with each original zero encoded as 00 and each underscore as 0X, then A or B. For example, Outpost uses UMS12OutpostA and UMS12OutpostB. Keep IDs distinct even on case-insensitive file systems. The version and stage remain separate sections. Old shared banks stay untouched.

Each stage rotates between the two files. The browser presents one stage and checks each candidate's compatibility and integrity before loading. An interrupted write can fall back to another generation. Both files need free space. A single snapshot still has to fit in one bank.

For multiplayer, install literal preloads for both names for human seats only. Use the GUI Bank preload action in the map, or run this command once on a clean components folder with one literal load_UMS call.

~~~powershell
python .\scenario_bind.py ".\Outpost.SC2Map" --banks-only
~~~

Open the generated copy and check the MapBanks row in its TSV report. After changing the map ID, regenerate from the original. For full scenario support, use **--expanded** on that original instead of running the two commands in sequence. Do not mix different releases. BankSave cannot confirm disk persistence or guarantee more network capacity. Test after a client restart.

[Variable coverage and migration guide](docs/types.md) · [Test results](ValidationReport.md)

## Play the demo

1. Download the packed mod and put it in your StarCraft II Mods folder under the name UniversalMultiSave.SC2Mod.
2. Open UniversalMultiSave_Test.SC2Map in the editor and use Test Document.
3. Enter **-scenario** in game chat. During the 30-second delay, open **F10 → Custom Save Settings**, enter a name and click **Save game**.
4. Wait for the reward, reload the checkpoint and compare the remaining delay and random roll. Inspect **Restore Report → Scenario**.

## Add checkpoints to your own map

Add the mod dependency. At map initialization choose the **load_UMS** action in Trigger Editor. Use a unique map ID, a display title and a compatibility version.

~~~galaxy
load_UMS("Example01", "Landing", 1);
~~~

The example shows the GUI action. If you write Galaxy directly, call UMS_OPEN and provide the same map-specific bank preloads. Inspect BankList.xml after saving. Each name should occur once for every human slot.

~~~galaxy
UMS_SaveStageWithDescription(1, "Landing", "Choose a hero before the first wave.");
UMS_ShowLoadMenu(true, false);
~~~

Call the menu before ending a game. Players vote on a common checkpoint. Any active player can propose a save from F10. Each ID has its own pair of files, shared across compatibility versions of that map. SC2 bank storage also depends on the publisher.

## Restore a choice dialog

[Choice.galaxy](examples/Choice.galaxy) is a complete map-level example. Paste it into a Custom Script definition, then call RouteInit() once after load_UMS. Save while choosing a route, choose North and wait for arrival. Load that checkpoint and choose South. A second save during the march tests the remaining ten-second delay.

Register a persistent dialog with UMS_RegisterDialog and its buttons with UMS_RegisterControl. Prefer hiding widgets while their callbacks still reference them. Before destroying a registered widget, unregister it by passing zero with its key.

If a window can be destroyed, register **UMS_RegisterDialogBuilder** with the same dialog key. Its short trigger must rebuild missing widgets, bind click handlers and register the replacement handles. Restore the selected option, voter flags and remaining time in WorldRestored. Resume one countdown after Loaded. Stop only the old countdown that belongs to this window.

## Automatic Expanded bindings

Use Python 3.10+ and the [src folder](src/) with **scenario_bind.py** beside [ums_scenario/](src/ums_scenario/). No packages, editor plugin or runtime Python installation are required for players.

1. Add the mod and exactly one direct **load_UMS** GUI action to the map initialization trigger. Increase the compatibility version for an existing map.
2. Save a clean map as **SC2Components** in the editor. Close it. The folder must contain Triggers and MapScript.galaxy.
3. Run this command next to the script and the folder.

~~~powershell
python .\scenario_bind.py ".\Outpost.SC2Map" --expanded --retain-ui
~~~

4. Open Outpost_UMS.SC2Map/ComponentList.SC2Components, check the script, inspect Outpost_UMS.tsv and save as a packed map. The copy contains an editable custom script and one automatic call after load_UMS. Regenerate from the clean original after changes. Run the editor script test on the generated GUI. The script file alone does not establish that the editor kept all campaign dependencies.
5. Save at a choice, make a selection, load, then choose again. Check the continuation and the Restore Report.

### How Expanded resumes a trigger

The tool replaces supported GUI action lists in the copy with generated workers. It keeps the original conditions. A recognized single periodic game-time attack event is replaced by one timer subscription on the same handler. The TSV marks it as AttackClock. Real-time or ambiguous attack clocks keep their original events. At a game-time Wait, a worker records its location, deadline, loop counters and supported local values. A checkpoint 17 seconds into a 30-second delay has 13 seconds left. On successful restoration the old generation stops at the wait boundary. Each restored invocation re-enters its saved branch and runs the remaining delay once. Check **Restore Report → Scenario** and the TSV rows **ResumableWait** and **NativeWait**.

Use the original to edit your mission. Always regenerate the copy and increment the map compatibility version when changing its script. A schema mismatch prevents applying old wait locations. Up to 512 simultaneous parked invocations are supported. An active frame deficit blocks capture. This targets standard editor-generated gt_ trigger bodies. The adapter expands direct, non-recursive map helper calls, including a simple result such as lv_value = gf_ReadValue(). A value-returning helper needs a final return. Simple top-level conditional early results are supported. Each trigger gets a 128 KiB expansion budget counting call sites, generated locals and emitted statements, and a 256 KiB limit for the generated nested worker. There is no fixed eight-level cutoff. It evaluates arguments once and saves live scalar fields in the worker frame. Recursion, indirect dispatch, reference parameters, complex early exits and unsupported local types are excluded. This is a generated continuation. The Galaxy interpreter stack is inaccessible.

A **GuardedWait** exits the old timeline at the next matched GUI wait, with no resume point. **LibraryInitWait** marks a converted initial library delay. **HelperWait** marks a converted dormant action. **LibraryWait** marks an untouched library wait. **FilmContinuation** rejoins the active film before running the following action. **InlinedCall** lists specialized helpers. **BoundEvent** marks a direct custom Timer or DialogControl registration on a stable gt_ target and a global handle. The adapter replaces its own listener on reload, forwarding the current event to the original enabled endpoint. Use native handlers for code that relies on trigger identity, execution counters or several concurrent registrations at one call site. Other dynamic events remain map-owned.

Expanded stores a captured EventDialogControl by its bound field key. Recreate the window before restoration or retain it. A missing required control invalidates the continuation and fails the restore. Check the recovery result and the Issues counter. The mod also restores live widget geometry, relative offsets and panel image visibility. Unconverted real-time waits, unsupported event contexts, arbitrary blocking calls and private engine state cannot be restored exactly. A script already running outside a converted wait may continue. Recreated dialog IDs and native last-created references may change. Test custom missions in game.

**--retain-ui** replaces standard GUI dialog and control destruction with hiding in the copy. Omit it for frequently recreated windows. Destruction with unsafe lifetime can suppress automatic UI bindings. Use a builder for transient UI. For two independent exports use **--verify-export Second.galaxy** to compare paths, dimensions and types. A PinnedMember row identifies a GUI record field whose generated name was fixed in the prepared XML after the record layout matched. A conflicting second export still blocks that binding. Other ambiguous identifiers require an unambiguous GUI label or an independent export. A changed binding schema rejects the checkpoint before world reconstruction.

Expanded can restore image-only timer panels and fixed vision regions with tracked lifetimes. Regions restored this way do not clear explored terrain history. An unused vision variable has an absence check. If another script sets it, saving stops with that field's name. Review Partial entries even if strict preparation succeeds.

The scanner handles map-level gv_ and gt_ declarations, nested records, fixed numeric arrays and typed dialog assignments. It refreshes handles at startup and before save and load. Inspect Supported, Partial, Unsupported and Unstable rows together with the reason column. The adapter skips known destroyed timer windows, objectives and pings. Unknown timers preserve pause only. Use UMS_RegisterTimerEx for periods. The registry allows 512 triggers, 256 shared registrations and 64 hidden dialog overlays. Array elements use individual slots. Check large maps against bank limits.

Components mode instruments supported direct Custom Script cutscene calls. It tracks up to 15 map scenes and one full-screen campaign player, each with its audience, pause state, explicit visibility, last filter and estimated position. A named bookmark resumes at the bookmark until a numeric seek supersedes it. The player opens paused and resumes when loading finishes. The adapter does not rewind independent audio, private campaign state, or unobserved scene events. The optional generator runs before publication. Players only use the compiled map and its dependencies.

For an exported script only, run **python scenario_bind.py MapScript.galaxy Scenario.galaxy**. Add the output as a map-level Custom Script definition and call UMS_BindScenario() once after load_UMS. This mode does not rewrite scene or UI actions. Use one integration method per map.

[Validation report](ValidationReport.md) · [Previous release 0.23](https://github.com/VoVanRusLvSC2/UniversalMultiSave/releases/tag/v0.23)

Versions 0.16 and 0.16.1 have matching zero-prefixed tags. Original release links remain available.

## Scope and limits

UMS restores accessible units, player state, registered UI, managed values and sequences. It cannot rewind the Galaxy interpreter, arbitrary native Wait threads, private AI internals or callbacks for destroyed controls. Use UMS_AddWait between short sequence actions. Existing custom threads may continue while a checkpoint loads. Scenario and Log report observed state and conflicts. The optional generator cannot reconstruct an arbitrary call stack.

Format 10 leaves earlier files untouched. Bank size and network limits still apply. Back up your maps and banks before testing. The included test map uses the mod dependency. Campaign maps are not included.

## Source and verification

The src directory includes editable SC2 components, commented Galaxy modules, layout XML, generator and tests. The packed files at the root are ready for testing. The editor compiler generated the GUI function bodies. The source comparison reported zero differences. The JavaScript tests simulate Galaxy native calls. Interactive multiplayer, Battle.net persistence and actual load time need gameplay testing.

Development builds have a separate [12-map coverage report](docs/pre-1.0-coverage.md). The [batch verification guide](docs/recovery-cache.md) covers parallel suites, map preparation, inspection of existing archives and recovery of editable originals. These results apply to the development sources. The downloadable 0.49 files retain their own testing status.

Run `cargo test --locked` from the repository root for the native workspace. To run the separate reference suite, use Node.js and Python in `src`.

~~~sh
python run-tests.py
~~~

For GUI regeneration use pycparser, set NATIVE to NativeLib.TriggerLib and NAT to natives.galaxy from your SC2 installation or development data. Run layout.py and build.py from src. Compile the resulting components in the SC2 Editor, set UMS_GENERATED to the editor-generated library script, and run build.py again to compare bodies. Save as a packed mod or use SC2EditorMCP map.export. Always regenerate and verify the Galaxy script after changing the GUI.

Build the current wizard with Rust, MSVC and PowerShell using the [native instructions](#native-windows-work-in-progress). The portable folder contains UMS-Setup.exe, ums-map.exe, runtime data, the [UMS license](LICENSE) and [QuickJS notices](docs/quickjs-licenses.txt).

## Archive adapter

Rust reads packed SC2Mod dependencies using the same verified StormLib adapter as the map packer. It reads individual neutral entries, including Galaxy headers, scripts, editor metadata and UI descriptors. Both packed and folder inputs use a 16 MiB per-component limit and normalized UTF-8 text. The wizard no longer needs the Python mpyq package. Some standalone QA tools and reference tests still use it.

Uses the map.export MPQ archive adapter from SC2Editor-MCP-Codex by VoVanRusLvSC2.
https://github.com/VoVanRusLvSC2/SC2Editor-MCP-Codex
The adapter uses StormLib by Ladislav Zezula. See the accompanying licenses.

The Windows build embeds the adapter and its notices from `src/packer`. For component output with the Python CLI use `setup_ums.py --prepare MyMap.SC2Map --components`.

## License

Original Universal Multi Save code is available under the [MIT License](LICENSE).
You may use, modify and distribute it, including in commercial projects.
Keep the copyright and permission notice in copies or substantial portions.

Third-party components retain their own terms. See the [Recovery notices](src/ums_scenario/frontend/recovery/README.md),
[MPQ adapter](src/packer/mcp-license.txt), [StormLib](src/packer/stormlib-license.txt),
[mpyq](docs/mpyq-license.txt) and [QuickJS](docs/quickjs-licenses.txt).
The license does not grant rights to StarCraft II assets or other authors' maps.
