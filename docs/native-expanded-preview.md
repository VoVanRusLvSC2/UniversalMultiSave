# Native Expanded preview

This is a local Windows build from the pre-1.0 branch. It adds a Rust host for an Expanded build, including the GUI and CLI entry points. The reference Python host remains in the repository. The native executable loads the bundled Recovery JavaScript through QuickJS. The player runs Galaxy.

## Offline build experiment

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

## Packed script checks

| Map | Workers | Wait sites | Placed listeners | Partial |
|---|---:|---:|---:|---:|
| Fortress | 27 | 854 | 0 | 11 |
| Station | 37 | 108 | 9 | 32 |
| World | 73 | 129 | 31 | 2 |

The verifier compared packed handlers to a separate manifest and checked the current vision report. The wizard smoke test analyzed Zombie World from a freshly unpacked ZIP. The reverse operation produced a clean sibling for each successful map. Triggers, MapScript.galaxy and DocumentInfo matched the originals byte for byte. The original source inputs stayed unchanged.

The Station report flags 22 controls, four pings, three dialogs and three objectives. Fortress flags eight integer fields, a timer, a timer window and an objective. Zombie World flags two integer fields. The conservative native report needs more evidence from the existing per-property checks.

Static inspection of the three generated scripts against the reference R3055 scripts found the same named function sets for void, bool, int, fixed, string, trigger and unit results. The schema signature, map ID and report counts differ. The Station script also uses the tracked unit-region event wrapper and different helper ordering. Zombie World schedules startup panel checks earlier in preflight.

These checks do not exercise script compilation in the Blizzard editor, a live save and restore, or multiplayer. Advanced dialog families, lifecycle hooks and external library waits still need work. Keep using separate test bank IDs.
