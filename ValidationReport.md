# Universal Multi Save 0.24 beta verification

19 December 2026. **Beta for playtesting.** The editor compiled the offline test maps. No live campaign, four-client or persistence result is claimed.

## Build and static checks

| Check | Result |
| --- | --- |
| SC2EditorMCP map.export, reopen and SHA-256 | Matched every exported entry in the mod (20), demo (33), Scenario Lab (35), Combat Lab (33), private KSP 3 Offline (153) and BNet (153) |
| Native editor | Mod save and reopen passed. Native XML to Galaxy compilation passed for the mod, demo, both labs and KSP 3 Offline |
| GUI source comparison | All 381 generated function bodies matched |
| Talv Galaxy 1.10.5 | Zero errors and warnings on the demo, both labs and KSP 3 Offline. The three public maps used the local mod components for dependency resolution |
| BNet | MapScript, preload list and binding TSV match Offline. Talv could not resolve remote KSP_MOD_VoVan 1.2. Native online compilation and gameplay remain unchecked. Offline omits that dependency |
| SC2Layout | Verified references, textures and 30 hookups. Checked header and footer rectangles and modeled the window at 1280×720, 1920×1080, 2560×1440 and 3440×1440. No screenshots or font-fit measurement in the client |
| Analysis | SHA-256 and paths matched for all 153 source files before and after the private map preflight |
| Campaign events | Both worker creation registrations use a null creator filter. The owner and SCV type checks run inside the handlers. The final regenerated GUI script retained the campaign mission dependency |
| Control errors | The regenerated KSP script contains no width, height, visible or enabled probes or direct reads of the six reported properties. The current build still needs a client log check |

The private KSP 3 build has 196 covered source waits, seven additional film boundaries, five campaign playback calls, 49 guarded bookmark registrations, six attack clocks, five window builder recipes and two standard panel recipes. Of the field declarations checked against a second export, 88 were supported, 193 partial, 8 unsupported and 7 unstable. The eight skips comprise five revealers, one ping and two objectives with unsafe lifetimes. Counts refer to code sites or declarations. They do not predict the number of active callbacks in a real match.

## Automated checks

Run **python run-tests.py** from **src** with Python and Node.js. The 62 passing checks cover generator output and Galaxy routines run with simulated engine calls. Cases include bank rollover, a corrupt newer generation, a failed writer, 4 → 3 routing, 20 repeated loads, typed arrays, nested results, early exits, real-time continuation generation, context-free restart eligibility, selection bounds, recipient remapping, control writes, two production slots, ten orders, linked units, effects, cooldowns, AI and film filters. Packed-record round trips passed for 500, 1000, 2000 and 4000 records. Those are in-memory sizes, without SC2 bank quotas or game-thread limits.

Separate local simulations executed the generated KSP handlers in both variants. Each of four difficulty choices was exercised at entry and at four suspension points. Repeated clicks were rejected and one mission dispatch was observed. Missing label, delayed buttons, two drop waits and movie continuation were also exercised. These tests do not verify a real mouse click, actual hero replacement, movie rendering or sound.

## Reproduction and open tests

1. Install the matching mod for the three public test maps. Use fresh format 9 saves. Check F10 → Custom Save Settings → Save checkpoint, close the browser, restart the game and load from disk.
2. In **Scenario Lab**, save before pressing the choice button. Click, save again during the 15-second game wait and during the 4-second real wait. The first checkpoint should rebuild the window. The other checkpoints should finish the pending choice once. Use **-open** to open the window again.
3. In **Combat Lab**, check the fractional custom balance, supply, two barracks jobs and controller orders. Request **-500**, **-1000**, **-2000** or **-4000** in separate sessions. Let each batch finish. Compare actual counts, progress, bank space and frame time after loading.
4. In the private campaign copy, repeat a checkpoint before difficulty, midway through the button animation, after a hero choice, before an attack and while a movie is playing. Try a different hero. Compare generators, timings, skips, subtitles, command rows and rewards through 20 loads.
5. The reported **No rows available to add** message names SimpleCommandRow. It did not occur in the supplied script log and has no corresponding row definition in the map layouts. The cause remains open. Check the stock command panel with the same unit selection, hotkeys and tutorial settings in a clean mission and the Expanded copy.
6. Verify fresh sessions on Battle.net, actual bank persistence, player replacement and four players dropping to three. Test corruption only on disposable copies of both bank files. Compare gameplay speed, state and desync logs across clients.

See the [property matrix](docs/restore-024.md) for conditional operations. The test campaign is private and is excluded from release assets.
