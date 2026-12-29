# Region ownership and editor identities

R2255 rebuilt twelve original maps with the compiler at 219e95f. The frozen build tree matched all 1,189 checked non-test inputs. Three workers finished in 819.59 seconds. Each packed SC2Map and its report matched the corresponding SHA-256 from [R2211](expanded-r2211.md).

R2272 rechecked those archives using 42f2caa after the native reader and listener changes. Two workers finished in 68.73 seconds. The reports had no missing fields, new fields or lost UI bindings. This was an independent verification of existing archives, not another build.

| Map | Supported | Partial | ExternalSkipped | LibraryWait | Build seconds | Partial by type |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Star Party | 1322 | 65 | 0 | 0 | 417.25 | Control 25, actor 13, trigger 10, Dialog 9, sound 4, region 2, revealer 2 |
| Ultimate Boss Battles | 1366 | 57 | 0 | 0 | 351.73 | Control 30, Dialog 18, sound 5, Ping 2, bank 2 |
| Roleplaying | 1640 | 5 | 0 | 0 | 249.26 | Control 2, sound 2, Dialog 1 |
| Mercs Episode 3 | 863 | 26 | 0 | 0 | 264.12 | Dialog 13, Control 10, doodad 1, revealer 1, sound 1 |
| Zombie Fallen | 732 | 18 | 0 | 0 | 88.74 | Dialog 10, Control 7, bank 1 |
| Unitazophobia | 649 | 28 | 1 | 0 | 200.27 | sound 10, Control 9, Dialog 7, bank 1, string 1 |
| KSP 3 | 291 | 20 | 0 | 0 | 97.66 | Control 8, Cutscene 7, Dialog 4, actor 1 |
| Ice Baneling Escape 2 | 554 | 21 | 2 | 7 | 187.70 | trigger 7, doodad 5, Control 3, Dialog 2, bank 2, revealer 1, timer 1 |
| Zombie World | 303 | 0 | 0 | 0 | 47.70 | — |
| Mining Station | 145 | 0 | 0 | 0 | 34.07 | — |
| StarCraft Fortress | 182 | 0 | 0 | 0 | 65.65 | — |
| Probes vs Zealot 2 | 944 | 22 | 0 | 0 | 228.37 | Dialog 15, Control 5, bank 2 |

## Coverage and limits

- Across all reports, 8,991 fields were supported and 262 remained partial. No blocked, unsupported or unstable entries were reported. The external skips and library waits remain separate.
- Control 99, Dialog 79, sound 22, trigger 17, actor 14, bank 8, Cutscene 7, doodad 6, revealer 4, region 2, Ping 2, string 1, timer 1.
- The component reader matched the old inventory for all twelve sources. The listener tests compare emitted tables, source instrumentation and simulated rollback. They cannot establish delivery order in the SC2 engine. Nine Star Party trigger bindings still need that evidence.
- None of these checks ran the maps in StarCraft II or Battle.net. Zero partial fields on a map is a compiler result only.

## Why two Star Party region fields remain partial

The original main script passes the board region to RegionPlayableMapSet, CameraSetBounds and VisRevealerCreate on lines 19714–19721 and to TerrainShowRegion on line 19842. The minigame boundary also reaches VisExploreArea on line 10346 and camera and playable bounds on lines 23973–23974. These line numbers refer to the local original used for R2255.

The geometry proof checks a placed ID, rectangle bounds or null. A matching rectangle alone cannot prove the camera bounds, playable area, terrain and per-player vision returned to the earlier checkpoint. The compiler retains those consumer signatures separately. A rollback test must capture these effects before changing stages and compare them again after loading. Both fields remain partial.

## Reproduction

Use the same original maps and SDK inputs with tools/batch_recovery.py. Compare the output manifest and the SHA-256 of every report and packed map. Run tools/recheck_archives.py with the new manifest, a fresh output path and the previous manifest as --baseline. The private maps and banks are excluded from this repository.
