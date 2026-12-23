# Map verification log

The test maps are private. Only the names and results are published.
A successful build means the preparation tool produced a gameplay copy, editable project and TSV report. It does not certify every mission path.

## 0.47 offline candidate

[Staged gameplay observations, compiler checks and limitations](verification-047.md)

Gameplay observations span multiple development revisions. The final archive
checks cover preparation, generated callbacks and removal. Multiplayer has
not been validated for this build.

## 0.46 pre-release

[State coverage and offline checks](verification-046.md)

## 0.45 pre-release

[Compiler audit and offline probes](verification-045.md)

## 0.44 pre-release

[Build matrix and Station tests](verification-044.md). Eleven other maps still need in-game testing on 0.44.

## 0.42 offline checks

[Boss and cross-session checks](verification-042.md). The default wizard now writes a packed sibling map and keeps metadata in the local application data folder. Earlier test reports refer to their respective builds.

## 0.41 offline checks

[Seven maps passed three staged rollbacks each.](verification-041.md) Boss and online co-op remain unverified.

## 0.40 preparation

All eight inputs built. Counts in the first two columns are literal call sites in the original MapScript. The last column counts Blocked rows in the generated report. These paths can defer a save while active.

| Map | Wait | TriggerCreate | Blocked rows |
| --- | ---: | ---: | ---: |
| Ultimate Boss Battles | 1109 | 815 | 72 |
| STAR CRAFT: Roleplaying | 3153 | 514 | 76 |
| Unitazophobia | 388 | 195 | 17 |
| Probes vs Zealot 2 | 48 | 436 | 12 |
| Mercs: Episode 3 | 645 | 447 | 91 |
| Ice Baneling Escape 2 | 247 | 385 | 39 |
| StarCraft Fortress | 33 | 124 | 27 |
| Fallen World: Last Stand | 42 | 135 | 4 |

The editor export check for StarCraft Fortress rejects original placed object IDs outside the signed 32-bit range. No objects were renumbered.

## 0.40 offline probes

A scripted probe requests a save at mission second 8, loads slot 1 five game seconds later and samples the clock after another three seconds. A pass requires successful stage 1, no probe error, a validated bank matching the clock and a later sample showing time advancing. This tests the opening only.

| Map | Objects | Bank keys | Save / restore / later | Whole probe |
| --- | ---: | ---: | --- | ---: |
| STAR CRAFT: Roleplaying | 60 | 153784 | 8 / 8 / 11 | 337.01 s |
| Probes vs Zealot 2 | 1023 | 7986 | 8 / 8 / 11 | 132.41 s |
| Ice Baneling Escape 2 | 394 | 1925 | 8 / 8 / 11 | 82.32 s |
| Mercs: Episode 3 | 64 | 2300 | 8 / 8 / 11 | 80.35 s |
| Fallen World: Last Stand | 60 | 8896 | 8 / 8 / 11 | 749.16 s |

### Other outcomes

- Unitazophobia previously refused the opening save during a player sound wait. The second probe wrote 11,456 keys across two files for 385 objects and restored slot 1. The mission clock stayed paused at 0.0625 s during player readiness. Later progression is unverified.
- Ultimate Boss Battles uses MapInfo 34. Slot detection succeeded, but the editor export gate only preserves this version and refused to package the playable probe.
- The first STAR CRAFT: Roleplaying probe reached the eight-file limit. The new implementation has a 32-file ceiling per generation. The second run failed on a localized text array. The third used occupancy masks for large arrays and passed with 16 physical bank files. [Per-part counts and timings](offline-040.json) cover the scripted probes.
- Mercs initially refused a synchronous child during startup and then an intro music wait. The third probe passed after binding the child handle at entry and preserving the start and end offsets of the sound wait.
- Fallen World saved slot 1. Two attempts timed out before a third completed with a longer observation window. Performance remains an open issue. The original script on line 10383 uses a group lookup as the argument to a region check. Both invalid argument errors were reproduced without UMS.

### Baseline comparison

The comparison builds kept the map scripts without UMS, redirected named banks and added a completion marker at 18 game seconds. Comparing trigger names and error messages with variable argument values removed, all 17 distinct errors in the Roleplaying probe also appeared among 26 in its baseline. Both distinct Fallen World errors appeared in both runs. These are short runs with different wall times, so the counts do not measure error rates or prove full equivalence.

## Automated checks

The 0.40 candidate passed 153 offline checks, native mod save/reopen, editor XML-to-Galaxy compilation and Windows wizard smoke testing. The live probes cover several iterations of the candidate. A final transport section alone does not count as a successful rollback. Use the optional `--verify-opening` switch with `tools/game_probe.py` for the slot-1 opening protocol, then validate the physical bank with `tools/check_parts.py`.

## Earlier coverage

- [KSP 3 and Zombie World](verification-038.md) used scripted game probes for two crystals and wave rollback respectively.
- City of Tempest returned from mission second 8 to 8 and reached 11 in the offline opening probe.
- [Star Party and Warships](verification-039.md) exercised three and four bank files respectively.
- The repository also includes the UMS demo, Scenario Lab, Combat Lab, Cinematic Lab, Script Lab and Stress Lab. These are fixtures. They are excluded from the count of third-party maps.

No Battle.net results are inferred from these local checks.
