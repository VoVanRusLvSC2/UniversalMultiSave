# Wait handlers, cinematic actions and vision sources

R2350 rebuilt twelve original maps with the compiler at d372019. The frozen build tree matched all 1,224 checked non-test inputs. Three workers finished in 903.95 seconds. Eleven maps matched both archive and report hashes from [R2296](expanded-r2296.md). Star Party changed as detailed below.

R2360 rechecked those archives using 0cf4917 after adding independent checks for wait owners and step coverage. Two workers finished in 64.25 seconds. The reports had no missing fields, new fields or lost UI bindings. The second run checked existing archives. It did not rebuild the maps with the subsequent changes.

| Map | Supported | Partial | ExternalSkipped | LibraryWait | Wait sites | Build seconds | Partial by type |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Star Party | 1322 | 65 | 0 | 0 | 906 | 490.06 | Control 25, actor 13, trigger 10, Dialog 9, sound 4, region 2, revealer 2 |
| Ultimate Boss Battles | 1366 | 57 | 0 | 0 | 1322 | 428.39 | Control 30, Dialog 18, sound 5, Ping 2, bank 2 |
| Roleplaying | 1640 | 5 | 0 | 0 | 4126 | 330.22 | Control 2, sound 2, Dialog 1 |
| Mercs Episode 3 | 863 | 26 | 0 | 0 | 698 | 257.77 | Dialog 13, Control 10, doodad 1, revealer 1, sound 1 |
| Zombie Fallen | 732 | 18 | 0 | 0 | 43 | 67.23 | Dialog 10, Control 7, bank 1 |
| Unitazophobia | 649 | 28 | 1 | 0 | 396 | 238.35 | sound 10, Control 9, Dialog 7, bank 1, string 1 |
| KSP 3 | 291 | 20 | 0 | 0 | 299 | 126.47 | Control 8, Cutscene 7, Dialog 4, actor 1 |
| Ice Baneling Escape 2 | 554 | 21 | 2 | 7 | 404 | 201.61 | trigger 7, doodad 5, Control 3, Dialog 2, bank 2, revealer 1, timer 1 |
| Zombie World | 303 | 0 | 0 | 0 | 129 | 36.97 | — |
| Mining Station | 145 | 0 | 0 | 0 | 108 | 21.49 | — |
| StarCraft Fortress | 182 | 0 | 0 | 0 | 854 | 67.32 | — |
| Probes vs Zealot 2 | 944 | 22 | 0 | 0 | 103 | 248.41 | Dialog 15, Control 5, bank 2 |

## Star Party

The first batch R2340 failed comparison. The compiler skipped an editable import after nested helper bodies, losing three vision bindings. Its lower partial count (260) was a regression. The corrected token cursor no longer skips the token following a brace. The repeated build restores compiler coverage for the whole-map revealer and keeps the two unresolved fog cases partial.

In R2350 only MapScript.galaxy and Triggers changed inside this map. In both files the six changed lines are the three trigger operands passed to UMSW_Park, one generated comment and two lines with the wait schema keys. The old emitter passed a player group in place of the handler when iterating over a cinematic audience. Only the script snapshot changed in the report. The generated wait keys differ, so use a fresh checkpoint on this map. Old-bank compatibility was not demonstrated.

## Coverage and limits

- Across all reports, 8,991 fields were supported and 262 remained partial. No blocked, unsupported or unstable entries were reported. The external skips and library waits remain separate.
- Control 99, Dialog 79, sound 22, trigger 17, actor 14, bank 8, Cutscene 7, doodad 6, revealer 4, region 2, Ping 2, string 1, timer 1.
- The packed verifier checked 9,388 static wait sites against worker ranges, trigger operands and the declared step limits. It rejected the previous Star Party build at line 46,775, owner 136, step 1. This count measures generated sites, not concurrent live executions.
- None of these checks ran the maps in StarCraft II or Battle.net. Zero partial fields on a map is a compiler result only.

## Next work

The 178 UI fields include 39 dialogs and 36 controls that currently rely on a live instance. Another 29 use registered instances. To prove recreation, trace the owner and all destinations across callback retries, require a constructor and verify the binding after restore. A recognized registration alone cannot establish that the object survives a load.

For the other 84 fields, keep logical state separate from engine-owned playback, exploration and effect timing. A check of a handle or a scheduled callback cannot certify those properties.

## Reproduction

Use the same original maps and SDK inputs with tools/batch_recovery.py. Compare the output manifest and the SHA-256 of every report and packed map. Run tools/recheck_archives.py with the new manifest, a fresh output path and the previous manifest as --baseline. The private maps and banks are excluded from this repository.
