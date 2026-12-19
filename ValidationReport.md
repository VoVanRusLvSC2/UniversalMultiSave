# Universal Multi Save 0.26 beta verification

19 December 2026. **Beta for playtesting.** The checks below cover generation, archive contents, compilation and simulated calls. No live campaign, four-client or persistence result is claimed.

## Build and static checks

| Check | Result |
| --- | --- |
| SC2EditorMCP map.export, reopen and SHA-256 | Every exported component matched in the mod (21), demo (33), Scenario Lab (35), Combat Lab (33), private KSP 3 Offline (153) and BNet (153) |
| Native editor | Mod save, reopen and native XML to Galaxy compilation passed. The final demo, both labs and a wizard-prepared small map passed native compilation |
| Campaign GUI regeneration | Native compilation passed for the final Offline copy. Replacing entire GUI blocks had dropped the Swarm campaign import. The generator now binds matching localized captions in place. The regenerated script keeps that import, all 203 suspension sites, 49 bookmark registrations, 66 event guards and the Cyrillic alphabet |
| GUI source comparison | All 384 generated function bodies matched |
| Talv Galaxy 1.10.5 | Final demo, both labs, KSP 3 Offline and both wizard outputs each had zero errors and warnings. The public maps used local mod components for dependency resolution |
| BNet | MapScript, preload list and binding TSV match Offline. Talv could not resolve remote KSP_MOD_VoVan 1.2. Native online compilation and gameplay remain unchecked. Offline omits that dependency |
| SC2Layout | Verified references, textures and 32 hookups. Checked header and footer rectangles at 1280×720, 1920×1080, 2560×1440 and 3440×1440 using a viewport model. Font fit and actual rendering require the client |
| Storage | Format 9 with separate A/B preloads for human slots only. KSP uses slots 1–4 with eight preloads. The private 0.26 campaign copies use a new map ID. Existing banks were not migrated |
| Script inspection | Both variants omit FullDialog and relative control reads. Four simple production orders pass through a command guard. Empty templates and empty restored dialog images have guards |

## Windows wizard

The bundled executable passed a headless Tk window smoke test. It processed an editable MPQ test map and a separate campaign components fixture with the old UMS integration removed. Both outputs passed Talv. The campaign output kept 66 event guards, 49 bookmark hooks and 203 suspension sites. Fixture tests cover source preservation, independent output paths, sparse human seats 2 and 5, refusal of unknown MapInfo versions without explicit seats, and rejection of repeat installation. The wizard and the independently verified two-export build produced identical campaign TSV rows except for the bank ID. The three 16-letter labels for the difficulty UI use a unique GUI name match. Seven ambiguous fields remain excluded. No interactive first-run test on a separate PC is claimed.

The additional native editor run for the wizard campaign did not reach compilation. Two isolated workers timed out during editor startup and the alternate renderer exited on startup. A structural check matched all 6,544 top-level GUI elements and libraries from the final wizard campaign after normalizing the map and bank literals. Of these, 6,538 matched the compiled private Offline variant and six matched the compiled small wizard map. This comparison does not certify native compilation of the combined wizard output.

## Private campaign coverage

The generator reports 196 resumable waits, 7 film continuations, 5 campaign playback calls, 49 bookmark registrations, 66 event entry guards and 6 attack clocks in each test copy. The binding report lists 88 supported, 193 partial, 8 unsupported and 7 unstable declarations. These are counts of code sites and declarations. A bookmark registration does not establish that a scene will be playing at a given time.

An older checkpoint at 03:52 contains 805 objects and four door waits but no active movie player. A later build cannot derive an exact movie cursor from those data. The cause of the missing player remains unconfirmed. Reproduce in a new save during the same transition and compare the player records, camera, light, caption and remaining waits.

## Automated checks

Run **python run-tests.py** from **src** with Python and Node.js. All 78 checks passed. The tests use code generation and isolated Galaxy routines with simulated engine calls. Cases include Cyrillic and invalid titles, solo and team menu behavior, a failed save with the draft retained, a parked wait with 17 seconds remaining, an authored movie pause, a camera move with 11 seconds left, separate sound audiences, repeated holds, empty train data and preservation of campaign library imports. Other checks cover bank rollover, a corrupt newer generation, 4 → 3 routing, 20 repeated restores, nested functions, orders, cooldowns and effects. Packed records at 500, 1000, 2000 and 4000 are in-memory cases without a real bank quota or game thread budget.

Local simulations used generated handlers from both private variants and the wizard copy. Each of four difficulty choices ran at entry and at four suspension points. A repeated click was rejected and one mission dispatch was observed. Missing label, delayed buttons, two drop waits and movie continuation were also exercised.

A separate read-only simulation passed the string and localized text values from six local campaign checkpoint sections through the temporary recovery store. All 32,736 keys round-tripped and the store was empty after each pass. The original files had identical SHA-256 digests before and after the check. This exercises the storage routines, not engine scheduling or live world restoration.

## Regression checks for 0.26

| Symptom | Change and evidence | Still needs the client |
| --- | --- | --- |
| Recovery check failed close to a wave | A volatile recovery store completed 20 cycles of 6,300 keys plus localized text without writing to a live bank. The six campaign clock periods were each restored five times at both 7 and 17 seconds remaining | The original error was generic. Bank capacity is a possible cause. Exact reproduction and a live rollback under real map load remain open |
| SCVHarvest return order with an invalid target | Simulated return and instant orders lose implicit targets. Gather retains its mineral target | Test custom command indices and repeated loads while harvesting |
| Missing heroes, empty AI target groups and oversized playable bounds | Guards skip absent subjects and limit the playable extent to 255. Tests use the corresponding Galaxy routines | Verify map-specific terrain, camera and AI choices |
| Empty edit field, stage sorting and deletion | The input is seeded on open. The menu simulation checked draft retention and confirmed or cancelled personal clearing without changing other players or maps | Check the first keypress, actual font fit and persistence after restarting SC2 |
| Gray return to the mission | Simulated known, unknown and interrupted lighting transitions. The packed mod includes LightData.xml | Check rendering with each race and custom lighting |

## Required client tests

Follow the [playtest checklist and support limits](docs/restore-026.md). Check Russian input after a full restart, live menu timing, silence on progress, subtitles, camera transitions, hero selection, movie skips and failure recovery. Check the client log for properties 17 and 27, empty frame templates, missing train rows and the earlier command panel overflow. Test 20 real loads, unit stress, Battle.net with four clients, one missing seat, synchronized resume and disk persistence. These checks remain open. No campaign or player banks are included in the public package.
