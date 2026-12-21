# Universal Multi Save 0.38 local validation

This release includes the original race-tinted 960 × 32 SC2Layout meter with a moving highlight. Flash is not required. It still uses parts of the previous Expanded compiler, including helper expansion and text-based rewrites. The new call nodes, binding proofs, countdown lowering and lifetime diagnostics cover a subset of Galaxy.

## How to test

Open UMS-Setup.exe and drop an editable map or its components folder. Select **Analyze map** and **View report**. Review the risks before selecting **Build map**. Test the separate game copy and keep the Edit folder and .ums-undo.zip together. **Remove UMS** creates a clean sibling. Leave bank ID and player slots blank for automatic selection.

The format 11 bank pair has a UMS11 prefix and separate versioned sections. Format 10 files stay on disk. A queued manual request can be cancelled by reopening the menu. Team voting still requires all active humans within 30 seconds. A changed candidate requires a fresh request and another vote.

## Offline evidence

The final regression run exited successfully with 144 PASS lines. A new Script Lab regression covers an author function declared before the first GUI trigger. Both XML and script paths must route its calls without touching UMS library bodies.

| Check | Result |
| --- | --- |
| Editor 97563 and SDK | 2,873 common names. Eight bool versus void disagreements and two event signatures with a different leading trigger parameter. Runtime 98745 confirmation pending. |
| GUI adapter audit | 47 signatures matched. |
| Declaration ledger | 2,911 names, 2,525 linked to native GUI definitions. 2,759 effects marked Unclassified. GUI categories and restore evidence are separate. |
| Zombie World | 6,816 original call sites. 32 scoped timer waits lowered. 129 resumable sites including the countdowns. |
| KSP 3 | 192 resumable sites plus two helper and two library initialization sites. |
| Call arity | With the campaign library root, 13,631 generated Zombie World calls and 17,179 generated KSP calls resolved with no arity disagreements. The core-only audit left 56 KSP calls unresolved. One ambiguous external signature was omitted. |
| Talv Galaxy | Both final scripts passed with zero errors and warnings. Zombie World had 165 hints and KSP 3 had 629. The installed local KSP asset mod had no Galaxy files. Its DocumentInfo was used for dependency resolution. |
| Bank preloads | A/B pairs for every listed UMS player. Four slots in the demo, eight in Zombie World and four in KSP. |
| Undo | Triggers, MapScript.galaxy, DocumentInfo and ComponentList.SC2Components matched both editable inputs by SHA-256 after removal. |
| Simulated objects | Record round trips at 500, 1,000, 2,000, 4,000 and 9,000. A dense live decoration test is outstanding. |
| Simulated timers | 512 windows and timers across 100 loads with remaining and elapsed modes, pause, anchor and audience. |
| Voting | Unanimous consent, timeout, cancellation, changed fallback and invalid candidate checked in the simulated handlers. |
| Windows | PyInstaller executable smoke test and Inno Setup build passed. Interactive DPI, drag-and-drop and installer testing still required. |

The frame test uses generated Galaxy translated for a Node harness. RSS includes the JavaScript process. Timings include worker generation and 100 rewinds. These values do not measure Galaxy VM memory or game latency.

| Frames | Time in ms | RSS in MiB |
| --- | ---: | ---: |
| 512 | 4521 | 60 |
| 1024 | 4833 | 70 |
| 2048 | 9353 | 88 |
| 4096 | 18461 | 125 |

The default configuration stays at 512. Higher capacities are test overrides only.

## Native and game evidence

The mod passed native save/reopen and XML-to-Galaxy compilation. The packaged KSP 3 and Zombie World validation maps passed native XML-to-Galaxy compilation. All five lab archives were built through map.export. Their Galaxy scripts passed Talv and matched the input components byte for byte. The laboratory archives still need native editor and gameplay checks. The final Python change routes early custom functions and was exercised in Script Lab after generating the two campaign test archives.

The hidden host of Game Toolkit returned `Hidden game launch failed (7)` before handshake for Zombie World with legacy and automatic rendering and for KSP 3 with legacy rendering. Detach reported the original archive unchanged. The dev.13 switcher displayed error 5:1114 before handshake. The stock switcher on a private desktop reported an unavailable graphics device. The windowed fallback uses the toolkit Galaxy bridge and a test driver on a disposable map. It has no native host control or input forwarding.

### Windowed regression runner

Use Windows, pywin32 and a matching Game Toolkit installation. Set SC2_GAME_TOOLKIT_HOME to the directory containing app/prepare.py. Use a disposable probe map with isolated bank names. Its Galaxy driver must write a new dedicated evidence bank and a Final section after the last assertion. Supply the path SC2 will write. Existing banks and output directories are rejected.

```powershell
python tools/game_probe.py Probe.SC2Map Run01 "$HOME/Documents/StarCraft II/Banks/Probe01.SC2Bank"
```

The runner opens SC2 in a window. Only processes belonging to its Windows job are closed on completion or timeout. The result file records completion, which does not establish correctness. Compare evidence.SC2Bank values before and after the restore and inspect ScriptError.txt separately.

### SC2 98745 single-player probes

- KSP 3, 238.83 seconds including startup. The probe activated the objective using the map triggers. The first core was dead and the second alive at mission time 32.25. After both died the next objective appeared. Loading returned the mission to 32.25 and the objective to Destroy Energy Core 1/2. The second Pylon2 changed tag from 95420417 to 61341700. Killing it again produced 2/2 and the same next objective, Kill Albert’s hologram.
- Zombie World, 111.49 seconds including startup. The natural first wave was saved at mission time 46. The driver invoked the map's next wave trigger. Wave 2 at time 49 returned to wave 1 at 46 after load. The same trigger produced wave 2 at time 54. An earlier unassisted run stayed on wave 1 until mission time 180.
- Both runs used game-authored probes with isolated bank names. They exercise the scripted stage API. Normal player input, campaign pacing, rendered HUD values and multiplayer still need independent verification. Zombie World logged invalid unit, region and player arguments in scenario handlers. Their origin requires a controlled unmodified baseline.

## Open issues

- KSP reports one direct call from the generated film overlay to DialogControlSetFullDialog. The overlay creates its own cutscene control immediately before this setter. No read of that property is needed. Verify playback in SC2.
- Zombie World has zero field risks on the tested export. Two GUI IDs match unique trigger creations. The player bank is an external write-only cache. The countdown registry owns the window link and clears it on destruction. Escaped timers, arbitrary handle aliases, periodic restarts and stopped owners need more work.
- The full typed AST, general recursive frames, demand-based allocation, all new bank registries and post-load world verification are incomplete. No guarantee is made for arbitrary saves in opaque calls.
- Complete combat, AI, animation and visibility round trips, seven live test maps, unassisted wave and crystal rollback, cinematics and a four-to-three Battle.net run remain unverified in this release.
- Existing assets and campaign-specific test files stay local. The offline map requires the matching local asset mod.
