# Universal Multi Save 0.34 beta verification

20 December 2026. Previous reports are archived in [0.29](docs/verification-029.md) and [0.28](docs/verification-028.md).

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
