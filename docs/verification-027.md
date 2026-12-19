# Universal Multi Save 0.27 beta verification

19 December 2026. Local playtest build. [Previous results](verification-026.md)

## Reproduction and checks

| Check | Result | Evidence and limits |
|---|---|---|
| Automated suite | Passed | 84 PASS lines from run-tests.py, including the menu, pause state, timer window, bounds and clock. The layout audit also checked 32 hookups and four logical viewport sizes. |
| Scenario rewind | Simulated | The generated stage handlers and presentation replay ran against a terrain and doodad model. The second stage was blocked during hold. After each of 20 rewinds from the third stage only the first region remained visible. |
| Timer remaining | Simulated | Six attack schedules with 7, 17 and 40 seconds remaining. Five restores per case, then a check of the next period and a map-owned restart. |
| Load | Simulated | 9,000 synthetic records, dictionary round trips and mixed paused/running unit states across 20 restores. Real static doodads are handled by known region actions. A 9,000-unit bank can still exceed storage or script budgets. |
| Campaign generation | Static | 196 waits, seven film boundaries and 49 bookmark guards. The adapter tracks four terrain changes and five playable-area calls. Seven fields have unstable declaration names. Their persistence across editor regeneration is uncertain. |
| Editor | Passed | SC2EditorMCP archive checks and native library save, reopen and compilation. Demo, both labs and local Offline campaign compiled. |
| Talv Galaxy | Passed locally | Demo, labs and Offline script. The Battle.net variant requires the remote campaign dependency. It shares the Offline script and preload list. |

## What remains to test in the client

1. Save with 40 seconds until the attack. Note the HUD clock, building and unit state, attack timer frame and playable limits.
2. Survive the attack, reveal the next section, then restore. Check bounds, terrain and decorations separately from fog exploration. Verify the attack starts exactly once.
3. Issue a second order to a survivor. Verify scripted pauses remain active and ordinary units move. Repeat after a failed save.
4. Inspect the progress panel, grayscale on a known lighting profile, timer frame, race-specific buttons and diagnostic report. Confirm the command to clear personal saves requires a fresh confirmation after viewing diagnostics.
5. Check bank persistence after a full restart and play a four-client game. Verify recovery with one participant absent.

The HUD uses a checkpoint clock. Raw engine time, unknown lighting profiles, unmanaged scripts, unexplored fog history, external assets and native AI internals remain engine-dependent. The automated tests do not establish client rendering or Battle.net stability.
