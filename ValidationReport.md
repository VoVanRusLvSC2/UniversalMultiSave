# Universal Multi Save 0.28 beta verification

19 December 2026. Local playtest build. [Previous results](docs/verification-027.md)

## Scope

This is a local beta. Keep the Python package and its 13 Galaxy files together. Rebuild a fresh map from its original components. New checkpoints include managed objectives and stage bindings. Old campaign banks remain separate.

## Reproduction and checks

| Check | Result | Evidence and limits |
|---|---|---|
| Automated suite | Passed | 86 PASS lines from run-tests.py, including the menu, pause state, timer window, bounds and clock. The layout audit also checked 32 hookups and four logical viewport sizes. |
| Objectives | Simulated | The actual counter increment, title expression, generated save/load assignments and mod objective routine ran with mock SC2 APIs. Across 20 cycles the counter and title returned to 1/2, the later objective disappeared and a destroyed objective was recreated. |
| Event lifetime | Simulated | Only the active test trigger stopped. The same unit did not accumulate new listeners through 20 passes. Replacing a unit added one listener. |
| Reproduction | Passed | A second export of the campaign produced identical Triggers, MapScript.galaxy, BankList.xml and coverage TSV. Ruff and the automated suite passed. |
| Source package | Passed | The packaged Windows wizard prepared a packed test map and editable campaign components. The resulting campaign retained GUI calls needed to import the Swarm and Void campaign libraries. |
| Scenario rewind | Simulated | The generated stage handlers and presentation replay ran against a terrain and doodad model. The second stage was blocked during hold. After each of 20 rewinds from the third stage only the first region remained visible. Camera and player bounds returned to stage one for slots 1 through 4. |
| Timer remaining | Simulated | Six attack schedules with 7, 17 and 40 seconds remaining. Five restores per case, then a check of the next period and a map-owned restart. |
| Load | Simulated | 9,000 synthetic records, dictionary round trips and mixed paused/running unit states across 20 restores. Real static doodads are handled by known region actions. A 9,000-unit bank can still exceed storage or script budgets. |
| Campaign generation | Static | 196 wait sites, seven film boundaries, 49 bookmark guards, 148 registered handlers checked on load, 71 editor unit IDs, seven unit event bindings and six persistent marker recipes. The adapter tracks four terrain changes and five playable-area calls. Seven fields have unstable declaration names. Their persistence across editor regeneration is uncertain. |
| Editor | Passed | SC2EditorMCP archive checks and native library save, reopen and compilation. Demo, both labs and local Offline campaign compiled. |
| Talv Galaxy | Passed locally | Demo, labs and Offline script. The Battle.net variant requires the remote campaign dependency. It shares the Offline script and preload list. |

The initial campaign compile failed because generated custom actions removed the last GUI references to required libraries. The generator now retains native GUI nodes when only placed arguments or top-level transmissions change. The final editor result above applies to the regenerated build.

## What remains to test in the client

1. Save after destroying one crystal, destroy the second, restore and finish the objective again. Check for duplicate rewards.
2. Save with 40 seconds until the attack. Note the HUD clock, building and unit state, attack timer frame and playable limits.
3. Survive the attack, reveal the next section, then restore. Check bounds, terrain and decorations separately from fog exploration. Verify the attack starts exactly once.
4. Issue a second order to a survivor. Verify scripted pauses remain active and ordinary units move. Repeat after a failed save.
5. Inspect the progress panel, grayscale on a known lighting profile, timer frame, race-specific buttons and diagnostic report. Confirm the command to clear personal saves requires a fresh confirmation after viewing diagnostics.
6. Check bank persistence after a full restart and play a four-client game. Verify recovery with one participant absent.

The HUD uses a checkpoint clock. Raw engine time, unknown lighting profiles, unmanaged scripts, unexplored fog history, external assets and native AI internals remain engine-dependent. The automated tests do not establish client rendering or Battle.net stability.
