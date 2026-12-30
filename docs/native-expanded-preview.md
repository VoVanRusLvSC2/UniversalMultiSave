# Native Expanded preview

This is a local Windows build from the pre-1.0 branch. It adds a Rust host for an Expanded build, including the GUI and CLI entry points. The reference Python host remains in the repository. The native executable loads the bundled Recovery JavaScript through QuickJS. The player runs Galaxy.

## Native Windows batch R3370

The portable package at commit `19a4d54e` builds and removes UMS through Rust. Both Windows entry points share the same compiler. The offline test used private copies, one working directory per map and a process search path limited to Windows and System32. The source copies matched the input files after the run. The release executable produced 11 game maps from 12 inputs.

| Map | Partial R3364 | Partial R3370 | Resolved | Workers | Wait sites | Restored files | Seconds |
|---|---:|---:|---:|---:|---:|---:|---:|
| Ultimate Boss Battles | 74 | 57 | 17 | 384 | 1,322 | 391 | 361 |
| Ice Baneling Escape 2 | — | — | — | — | — | — | 192 |
| Zombie Fallen | 20 | 18 | 2 | 26 | 43 | 67 | 108 |
| StarCraft Fortress | 0 | 0 | 0 | 27 | 854 | 102 | 63 |
| KSP 3 | 26 | 20 | 6 | 72 | 299 | 152 | 29 |
| Mercs | 31 | 26 | 5 | 219 | 698 | 161 | 245 |
| Star Party | 73 | 66 | 7 | 304 | 906 | 132 | 396 |
| Roleplaying | 41 | 5 | 36 | 422 | 4,126 | 224 | 279 |
| Mining Station | 0 | 0 | 0 | 37 | 108 | 69 | 12 |
| Unitazophobia | 42 | 27 | 15 | 75 | 396 | 118 | 346 |
| Zombie World | 0 | 0 | 0 | 73 | 129 | 74 | 21 |
| Probes vs Zealot 2 | 36 | 22 | 14 | 36 | 103 | 467 | 215 |
| Paired totals | 343 | 241 | 102 | 1,675 | 8,984 | 1,957 | — |

Seconds measure map preparation and static startup checks under varying concurrent load. Escape stopped during preparation. These timings do not measure checkpoint latency in SC2. The independent handler verifier checked the packed scripts against a separate inventory. After removal, all 1,957 restored components matched the originals. The 751 Rust tests passed. The standalone build and removal test and both packaged round trips passed separately. The packaged tests used a Cyrillic file name and checked all 69 components of the test map with each binary.

The portable ZIP contained 165 files, all checked against the source distribution and extracted folder. The Rust application dependency tree and the ZIP were checked for Python. The wizard analyzed Zombie World from the ZIP. A separate Inno smoke build used an isolated application ID, verified the portable files, analyzed Mining Station and uninstalled. No installer was published.

### Field coverage and limitations

Both native runs contained the same 8,705 field identities across the 11 paired maps. The 102 improvements comprise 59 controls, 38 dialogs, four sound slots and a timer window. The sound and timer improvements concern proven empty slots. Every previous Supported verdict survived. The remaining fields comprise 97 controls, 75 dialogs, 22 sounds, 15 actors, ten triggers, seven cutscenes, six banks, three revealers, two pings, two regions, one doodad and one string. No field in a completed report had a Blocked, Unsupported or Unstable verdict.

The same maps in Python reference run R3055 contained 8,678 fields with 239 Partial. All shared field verdicts matched that reference. Rust recorded 27 additional fields, including two Partial in Star Party. One is an intro control with incomplete evidence. The other is an invocation-owned actor with estimated animation phase. This comparison measures field-level parity. An engine test must still verify restored values and subsequent actions.

The compiler emitted author-side diagnostics for 86 surviving-handle cases. An existing window or control can still lack a proven recreation path after destruction. Other limitations include external bank contents, event delivery order, engine-owned vision history and playback offsets. Five controls still have only a generic transfer description.

Escape has four unresolved external library continuations in difficulty voting, difficulty application, delayed restart and a revive-circle click handler. Reconstructing these executions requires preserving their original event, caller and object references. No gameplay map was emitted. Escape is excluded from paired field totals.

To compare new runs, use one immediate subdirectory per map key under each run directory. Each subdirectory should contain at most one `report.tsv`. The [batch comparison tool](../tools/compare-native-runs.ps1) writes a summary and one JSON change list per paired map. It distinguishes missing reports from zero Partial.

```powershell
.\tools\compare-native-runs.ps1 -Cli .\dist\native\ums-map.exe -Reference .\before -Candidate .\after -Destination .\comparison
```

These checks do not include native compilation in the Blizzard editor, mission playthroughs or multiplayer.

## Earlier offline build experiment

R3346 used the portable Windows binaries, separate staging directories and a process search path limited to Windows and System32. The source maps are private QA inputs. The build used two parallel jobs. The comparison baseline R3335 was the first native linking pass in the same experiment. These counts describe the native compiler and do not measure changes to the field report from the Python release.

| Source | Unlinked fields before | Unlinked fields after | Build result | Seconds |
|---|---:|---:|---|---:|
| Boss | 277 | 216 | Missing field transfer | 36 |
| Escape | 31 | 0 | 7 library wait risks | 44 |
| Fallen | 103 | 90 | Missing field transfer | 8 |
| Fortress | 0 | 0 | Packed, startup verified | 19 |
| KSP | 37 | 24 | Missing field transfer | 12 |
| Mercs | 53 | 42 | Missing field transfer | 16 |
| Party | 301 | 209 | Missing field transfer | 13 |
| Roleplay | 122 | 100 | Missing field transfer | 25 |
| Station | 0 | 0 | Packed, startup verified | 12 |
| Unitazo | 202 | 145 | Missing field transfer | 16 |
| World | 13 | 0 | Packed, startup verified | 16 |
| Zealot | 114 | 99 | Missing field transfer | 19 |

Unlinked fields have no selected native transfer. A zero in this column can still leave waiting library callbacks unresolved. The build fails before publishing the game copy in those cases. A Partial in a completed field report means the application has a transfer but lacks evidence for full restoration.

### Earlier packed script checks

| Map | Workers | Wait sites | Placed listeners | Partial |
|---|---:|---:|---:|---:|
| Fortress | 27 | 854 | 0 | 11 |
| Station | 37 | 108 | 9 | 32 |
| World | 73 | 129 | 31 | 2 |

The verifier compared packed handlers to a separate manifest and checked the current vision report. The wizard smoke test analyzed Zombie World from a freshly unpacked ZIP. The reverse operation produced a clean sibling for each successful map. Triggers, MapScript.galaxy and DocumentInfo matched the originals byte for byte. The original source inputs stayed unchanged.

The Station report flags 22 controls, four pings, three dialogs and three objectives. Fortress flags eight integer fields, a timer, a timer window and an objective. Zombie World flags two integer fields. The conservative native report needs more evidence from the existing per-property checks.

Static inspection of the three generated scripts against the reference R3055 scripts found the same named function sets for void, bool, int, fixed, string, trigger and unit results. The schema signature, map ID and report counts differ. The Station script also uses the tracked unit-region event wrapper and different helper ordering. Zombie World schedules startup panel checks earlier in preflight.

These checks do not exercise script compilation in the Blizzard editor, a live save and restore, or multiplayer. Advanced dialog families, lifecycle hooks and external library waits still need work. Keep using separate test bank IDs.
