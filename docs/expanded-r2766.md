# Expanded compiler and editor readback

## Scope

R2766 rebuilt the twelve local maps from the R2553 inputs using three workers in 789.86 seconds. The source snapshot contains the handler compiler from `486e1c7`, before its final test-only edit. We recomputed the archive and report hashes on disk for both R2721 and R2766. All 24 pairs matched. The unchanged outputs retain 262 partial fields. No field was dropped, upgraded or downgraded by this migration.

The follow-up R2777 comparison used the two implementations of the editor pass on the same eleven original TriggerData documents and their original scripts. All output script, XML and worker digests matched, including owner numbers, argument defaults and slot counts. Seven extra handlers with 14 sites were emitted across Boss, Roleplaying and KSP 3. The other eight inputs emitted none in this isolated pass. Star Party has no original TriggerData document.

## Packed components

The independent checker reopens each packed copy. [Editor readback](../rust/map/src/gui/readback.rs) resolves trigger ownership and standalone action order in the Triggers root, compares the full call with its Galaxy counterpart and checks each generated worker implementation in the runtime Custom Script. It ignores formatting and comments. The checks include deliberate changes to argument captures, owner references and worker bodies.

The editor calls column counts direct calls from root triggers and standalone actions. Other paths include custom callbacks, library starts and recursion. Those workers participate in the implementation comparison even when the map has no direct GUI calls. The sites column counts static waits verified by the existing archive checker.

| Map | Supported | Partial | Editor calls | Worker bodies | Wait sites |
| --- | ---: | ---: | ---: | ---: | ---: |
| Boss | 1366 | 57 | 350 | 384 | 1322 |
| Escape | 554 | 21 | 137 | 161 | 404 |
| Fallen | 732 | 18 | 26 | 26 | 43 |
| Fortress | 182 | 0 | 27 | 27 | 854 |
| KSP | 291 | 20 | 70 | 72 | 299 |
| Mercs | 863 | 26 | 176 | 219 | 698 |
| Party | 1322 | 65 | 0 | 304 | 906 |
| Roleplay | 1640 | 5 | 417 | 422 | 4126 |
| Station | 145 | 0 | 37 | 37 | 108 |
| Unitazo | 649 | 28 | 75 | 75 | 396 |
| World | 303 | 0 | 73 | 73 | 129 |
| Zealot | 944 | 22 | 35 | 36 | 103 |
| **Total** | **8,991** | **262** | **1,423** | **1,836** | **9,388** |

R2783 used the later verifier on the R2766 archives. It completed in 42.31 seconds. The source of the editor comparison approach is [Trigger Recovery](https://github.com/VoVanRusLvSC2/SC2-Galaxy-Trigger-Recovery#how-recovery-works). UMS compares the generated calls and worker tokens directly. This check covers a smaller scope than regenerating the entire map from its GUI.

## Remaining limits

The largest groups are 99 controls and 79 dialogs. The rest are sounds (22), triggers (17), actors (14), banks (8), cutscenes (7), doodads (6), revealers (4), regions (2), pings (2), one string and one timer. Reports still list seven LibraryWait and three ExternalSkipped entries. No Blocked, Unsupported or Unstable rows were found.

These runs cover offline transformation and verification. They do not measure Galaxy compilation in the game engine, in-game rollback, multiplayer continuation or Windows installation. The compiler host still requires Python for Expanded builds.
