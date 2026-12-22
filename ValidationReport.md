# Universal Multi Save 0.46 verification

[Type inventory, bank probes and known gaps](docs/verification-046.md)

# Universal Multi Save 0.45 verification

[Compiler checks, offline results and limitations](docs/verification-045.md)

# Universal Multi Save 0.44 verification

[Offline game probes and open checks](docs/verification-044.md) · [Results](docs/verification-044.json)

# Universal Multi Save 0.42 verification

See [offline tests and limitations](docs/verification-042.md). Earlier results below cover older builds.

# Universal Multi Save 0.37 verification

## Editor and offline checks

SC2 Editor compiled the library and a private custom map. The library comparison matched all 394 function bodies. The editor regenerated the map with all three wave header updates routed through the adapter. Talv reported zero errors and zero warnings. The layout audit checked 34 bindings and four logical viewport sizes.

The local SDK index contained 3,354 declarations. All 47 adapter signatures matched. The call audit checked 6,816 direct calls in the source map, 13,808 in the game copy and 13,811 in the editor output. No unresolved names or argument count mismatches appeared in these samples. This does not measure restoration coverage.

Simulations covered board rollback over 20 cycles, missing texture reads, player remapping and unanimous F10 requests. Live multiplayer, in-game wave progression and complete custom campaign playthroughs remain unverified. An older save cannot supply board cells it never recorded.

## Previous checks for 0.34

20 December 2026. Previous reports are archived in [0.29](docs/verification-029.md) and [0.28](docs/verification-028.md).

## Edit and restore hotfix

The wizard passed its startup check and rebuilt the private offline test map from the Edit project. The original and editing projects had identical SHA-256 digests for every component apart from DocumentInfo, which links the selected local art mod. This includes all 187 trigger definitions and the original map script. The playable copy has one UMS initialization. The eight bank preloads target slots 1 through 4. Both field and wait schema identifiers matched all three available checkpoint records. No player bank was edited.

- The native editor saved, reopened and compiled the mod and compiled the final offline map from XML. The normalized comparison covered 392 GUI functions without mismatches. SC2EditorMCP verified 21 mod components and 154 offline map components. Talv reported zero errors, zero warnings and 629 hints for the playable copy.
- The generator reported 192 resumable wait sites, two library initialization waits, two helper waits, 49 bookmark registrations in the generated script and 212 partial records. Active continuation capacity is 512.
- The offline runner passed with 131 PASS lines. Tests include 20 animation rewinds, named channels, blend, loop, expiry, property changes and a recreated unit. The fog fixture distinguishes legacy full-map samples from genuine exploration in a new checkpoint. The menu fixture verifies zero catalog rebuilds on opening. Checking 1,000 static controls used 1,000 fade marker lookups. Four viewport models and 32 UI bindings passed the layout audit.
- Setup removed UMS from the packed offline build. All 152 restored component hashes matched the editing project, including the 187 source triggers. Repacking the clean project and extracting it again preserved those hashes. Basic and Expanded reversal tests cover later asset changes, changed managed triggers, wrong recovery files and damaged original data.
- The Windows executable rebuilt the packed Edit map into an identical 154-component game tree and reversed it again. Talv reported zero errors and warnings on the clean tree. The additional native check for the clean archive stopped before opening the document. The hidden editor failed to become ready on legacy graphics and exited on automatic graphics selection. The clean archive has no native compiler verdict.
- This build has no fresh client or Battle.net run. On-screen timer backgrounds, mask appearance at the crystal objective, native animation frames, in-game F10 latency and multiplayer styling remain unverified. Earlier in-game results below refer to the preceding build.

## Offline SC2 client

The baseline reproduced two independent failures on a private KSP 3 7.1 test copy. One trigger was waiting for a transmission with no continuation. A separate save failed because SC2 omitted the key for an uninitialized text variable. A control experiment wrote the empty and normalized text keys while the untreated variable produced no key.

The final run used an instrumented copy of the wizard output, separate bank IDs, accelerated attack and night timers and scripted calls to UMS_SaveStage and UMS_LoadStage. The test recorded the actual client state in a separate bank. The distribution map retains the campaign timings and contains no test driver.

| Measurement | Saved | Loaded | After resume |
|---|---|---|---|
| Before the attack | 1.56 s left, UMS clock 8.50 s | 1.56 s left, clock 8.50 s, zero active instances of handler 68 | One instance and one frame after expiry |
| Before dawn, during speech | 1.56 s left, clock 14.00 s, speech step 1 | 1.56 s left, clock 14.00 s, step 1, one frame | Step 2 and one new dawn callback |
| Snapshot size | 806 world objects in each | Both checkpoints loaded | No save or load error recorded |

The run crossed dawn once, rewound to before dawn, crossed it again, then rewound to before the attack. The final attack handler reached its alliance change once and released its frame. An earlier diagnostic run also restored an 8.06 s pre-attack timer and a 417.06 s night timer. Engine mission time continues monotonically. UMS exposes checkpoint time through UMS_GetMissionTime.

These checks exercise the scenario API in a real client. They do not establish complete campaign correctness, manual menu behavior, cold-start bank persistence or Battle.net synchronization. The client also logged missing campaign models, including Gestalt_CommandCenter.m3 and SupplyDepot_Umojan.m3. The local skin dependency was present. Asset resolution remains unverified.

## Build and simulation

- The stock editor saved and reopened the mod, compiled its GUI library and compiled the private offline map from XML. The first hidden editor launch failed during graphics startup. The retry after closing the test client passed.
- SC2EditorMCP exported and reopened the private archive. All 154 component hashes matched. The installed mod matched 21 manifest entries.
- Talv Galaxy reported zero errors, zero warnings and 629 hints on the prepared script.
- The converter emitted 274 suspension sites, including 196 ordinary waits, 69 transmission waits, seven cinematic boundaries and two joins. The editor-generated script has the same site counts. The subtitle handler has 49 bookmark registrations. No blocked handler was listed in this map's conversion report. The report still lists 212 partially supported entries.
- The frame simulation round-tripped 265 timed sites and seven film sites. It skipped both joins. The offline test runner exited successfully with 127 PASS lines, including a simulated 512 concurrent frames across 20 restores. The longest Python module is 1,441 lines.

The engine provides no exact speech playhead through this path. Restored logic uses the remaining duration estimate and skips resending the current line. Unsupported active code, exhausted capacity and failed writes retain their safety checks. Rebuild from source when the continuation schema changes.
