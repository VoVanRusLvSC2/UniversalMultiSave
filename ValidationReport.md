# Universal Multi Save 0.25 beta verification

19 December 2026. **Beta for playtesting.** The checks below cover generation, archive contents, compilation and simulated calls. No live campaign, four-client or persistence result is claimed.

## Build and static checks

| Check | Result |
| --- | --- |
| SC2EditorMCP map.export, reopen and SHA-256 | Every exported component matched in the mod (20), demo (33), Scenario Lab (35), Combat Lab (33), private KSP 3 Offline (153) and BNet (153) |
| Native editor | Mod save, reopen and native XML to Galaxy compilation passed. The demo and both labs compiled during the build before the final internal camera changes. The final mod compiled separately |
| Campaign GUI regeneration | Native compilation passed for the final Offline copy. Replacing entire GUI blocks had dropped the Swarm campaign import. The generator now binds matching localized captions in place. The regenerated script keeps that import, all 203 suspension sites, 49 bookmark registrations, 66 event guards and the Cyrillic alphabet |
| GUI source comparison | All 382 generated function bodies matched |
| Talv Galaxy 1.10.5 | Final demo, both labs and KSP 3 Offline each had zero errors and warnings. The public maps used local mod components for dependency resolution |
| BNet | MapScript, preload list and binding TSV match Offline. Talv could not resolve remote KSP_MOD_VoVan 1.2. Native online compilation and gameplay remain unchecked. Offline omits that dependency |
| SC2Layout | Verified references, textures and 31 hookups. Checked header and footer rectangles at 1280×720, 1920×1080, 2560×1440 and 3440×1440 using a viewport model. Font fit and actual rendering require the client |
| Storage | Format 9 with separate A/B preloads for slots 1–15. The private 0.25 campaign copies use a new map ID. The prior pair of banks was backed up separately |
| Script inspection | Both variants omit FullDialog and relative control reads. Four simple production orders pass through a command guard. Empty templates and empty restored dialog images have guards |

## Private campaign coverage

The generator reports 196 resumable waits, 7 film continuations, 5 campaign playback calls, 49 bookmark registrations, 66 event entry guards and 6 attack clocks in each test copy. The binding report lists 88 supported, 193 partial, 8 unsupported and 7 unstable declarations. These are counts of code sites and declarations. A bookmark registration does not establish that a scene will be playing at a given time.

An older checkpoint at 03:52 contains 805 objects and four door waits but no active movie player. A later build cannot derive an exact movie cursor from those data. The cause of the missing player remains unconfirmed. Reproduce in a new save during the same transition and compare the player records, camera, light, caption and remaining waits.

## Automated checks

Run **python run-tests.py** from **src** with Python and Node.js. All 71 checks passed. The tests use code generation and isolated Galaxy routines with simulated engine calls. Cases include Cyrillic and invalid titles, solo and team menu behavior, a failed save with the draft retained, a parked wait with 17 seconds remaining, an authored movie pause, a camera move with 11 seconds left, separate sound audiences, repeated holds, empty train data and preservation of campaign library imports. Other checks cover bank rollover, a corrupt newer generation, 4 → 3 routing, 20 repeated restores, nested functions, orders, cooldowns and effects. Packed records at 500, 1000, 2000 and 4000 are in-memory cases without a real bank quota or game thread budget.

Local simulations used generated handlers from both private variants. Each of four difficulty choices ran at entry and at four suspension points. A repeated click was rejected and one mission dispatch was observed. Missing label, delayed buttons, two drop waits and movie continuation were also exercised.

## Required client tests

Follow the [playtest checklist and support limits](docs/restore-025.md). Check Russian input after a full restart, live menu timing, silence on progress, subtitles, camera transitions, hero selection, movie skips and failure recovery. Check the client log for properties 17 and 27, empty frame templates, missing train rows and the earlier command panel overflow. Test 20 real loads, unit stress, Battle.net with four clients, one missing seat, synchronized resume and disk persistence. These checks remain open. No campaign or player banks are included in the public package.
