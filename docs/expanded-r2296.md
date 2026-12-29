# Vision, camera and marker transfer checks

R2296 rebuilt twelve original maps with the compiler at 6c03785. The frozen build tree matched all 1,205 checked non-test inputs. Three workers finished in 819.85 seconds. Each packed SC2Map and its report matched the corresponding SHA-256 from [R2255](expanded-r2255.md).

R2310 rechecked those archives using 06b9616 after the marker and trigger boundary changes. Two workers finished in 67.45 seconds. The reports had no missing fields, new fields or lost UI bindings. The second run checked existing archives. It did not rebuild the maps with the subsequent changes.

| Map | Supported | Partial | ExternalSkipped | LibraryWait | Build seconds | Partial by type |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Star Party | 1322 | 65 | 0 | 0 | 409.84 | Control 25, actor 13, trigger 10, Dialog 9, sound 4, region 2, revealer 2 |
| Ultimate Boss Battles | 1366 | 57 | 0 | 0 | 347.73 | Control 30, Dialog 18, sound 5, Ping 2, bank 2 |
| Roleplaying | 1640 | 5 | 0 | 0 | 278.94 | Control 2, sound 2, Dialog 1 |
| Mercs Episode 3 | 863 | 26 | 0 | 0 | 218.71 | Dialog 13, Control 10, doodad 1, revealer 1, sound 1 |
| Zombie Fallen | 732 | 18 | 0 | 0 | 65.16 | Dialog 10, Control 7, bank 1 |
| Unitazophobia | 649 | 28 | 1 | 0 | 229.91 | sound 10, Control 9, Dialog 7, bank 1, string 1 |
| KSP 3 | 291 | 20 | 0 | 0 | 96.92 | Control 8, Cutscene 7, Dialog 4, actor 1 |
| Ice Baneling Escape 2 | 554 | 21 | 2 | 7 | 199.48 | trigger 7, doodad 5, Control 3, Dialog 2, bank 2, revealer 1, timer 1 |
| Zombie World | 303 | 0 | 0 | 0 | 55.70 | — |
| Mining Station | 145 | 0 | 0 | 0 | 35.93 | — |
| StarCraft Fortress | 182 | 0 | 0 | 0 | 85.65 | — |
| Probes vs Zealot 2 | 944 | 22 | 0 | 0 | 233.15 | Dialog 15, Control 5, bank 2 |

## Coverage and limits

- Across all reports, 8,991 fields were supported and 262 remained partial. No blocked, unsupported or unstable entries were reported. The external skips and library waits remain separate.
- Control 99, Dialog 79, sound 22, trigger 17, actor 14, bank 8, Cutscene 7, doodad 6, revealer 4, region 2, Ping 2, string 1, timer 1.
- On the twelve original scripts, camera instrumentation matched at 132 sites. The marker checks covered 22 fields, including worker emission and ownership. These are compiler comparisons. They cannot establish engine timing or actual fog restoration.
- None of these checks ran the maps in StarCraft II or Battle.net. Zero partial fields on a map is a compiler result only.

## Reproduction

Use the same original maps and SDK inputs with tools/batch_recovery.py. Compare the output manifest and the SHA-256 of every report and packed map. Run tools/recheck_archives.py with the new manifest, a fresh output path and the previous manifest as --baseline. The private maps and banks are excluded from this repository.
