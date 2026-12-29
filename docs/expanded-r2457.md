# Event and GUI startup verification

R2457 used the frozen source tree at `43278dd`. All 1,258 checked files matched Git. Three workers took 974.37 seconds. All 12 archives and all 12 reports matched [R2380](expanded-r2380.md) by SHA-256. An independent pass read 9,388 static wait sites in 60.76 seconds. The comparison found no missing or added fields and no lost UI bindings.

| Map | Supported | Partial | Wait sites | ExternalSkipped | LibraryWait | Build seconds | Partial by type |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| Star Party | 1322 | 65 | 906 | 0 | 0 | 575.56 | Control 25, actor 13, trigger 10, Dialog 9, sound 4, region 2, revealer 2 |
| Ultimate Boss Battles | 1366 | 57 | 1322 | 0 | 0 | 511.81 | Control 30, Dialog 18, sound 5, bank 2, Ping 2 |
| Roleplaying | 1640 | 5 | 4126 | 0 | 0 | 363.56 | Control 2, sound 2, Dialog 1 |
| Mercs Episode 3 | 863 | 26 | 698 | 0 | 0 | 305.07 | Dialog 13, Control 10, revealer 1, sound 1, doodad 1 |
| Zombie Fallen | 732 | 18 | 43 | 0 | 0 | 76.79 | Dialog 10, Control 7, bank 1 |
| Unitazophobia | 649 | 28 | 396 | 1 | 0 | 217.83 | sound 10, Control 9, Dialog 7, bank 1, string 1 |
| KSP 3 | 291 | 20 | 299 | 0 | 0 | 108.73 | Control 8, Cutscene 7, Dialog 4, actor 1 |
| Ice Baneling Escape 2 | 554 | 21 | 404 | 2 | 7 | 196.69 | trigger 7, doodad 5, Control 3, Dialog 2, bank 2, revealer 1, timer 1 |
| Zombie World | 303 | 0 | 129 | 0 | 0 | 38.34 | None |
| Mining Station | 145 | 0 | 108 | 0 | 0 | 25.25 | None |
| StarCraft Fortress | 182 | 0 | 854 | 0 | 0 | 65.22 | None |
| Probes vs Zealot 2 | 944 | 22 | 103 | 0 | 0 | 236.25 | Dialog 15, Control 5, bank 2 |

The 262 partial fields remain open. No entries were blocked, unsupported or unstable. Three skipped external fields and seven library waits are tracked separately. The remaining partial types are Control 99, Dialog 79, sound 22, trigger 17, actor 14, bank 8, Cutscene 7, doodad 6, revealer 4, region 2, Ping 2, string 1, timer 1.

## Failures found during migration

- A non-BMP character before a registration shifted the replacement by one character. The host discarded a converted offset list. Recovery now converts UTF-16 offsets on the actual parser input and verifies the callee and semicolon against the original Galaxy tokens. The regression includes adjacent registrations and masked block comments.
- The initial XML migration replaced the whole editor tree. Later startup edits landed in a detached trigger. This regression affected six R2440 archives without changing the coverage totals. The [Rust checker](rust-transfer.md#check-the-startup-link-in-a-delivered-expanded-map) rejected exactly those six archives and passed all 12 corrected archives in R2467. The compiler patches only affected elements and checks that the startup action survived cleanup.
- One nested Unitazophobia hookup previously included the arguments of the outer call in the analysis report. Balanced call syntax corrected that span. All 57 layout bindings remain in the inventory.
- Host checks passed across 348 Python suites and 51 JavaScript suites. Rust passed 388 tests and strict Clippy. The ignored Windows basic build and removal case ran separately in R2439. The offline tests include 100 simulated restores with 512 timers and 20 listener reloads.

## Packaged Windows checks

The local Windows preview is built from `a4d5975`. It includes a further fix for editor comments and the MIT license. Its SHA-256 is `03dd18822dee19a0a84cda6701c4daba715c2415a104123e67291b8d1cdbefa7`. The package contains 204 project Python modules with 19,652 source lines, including blank lines and comments. The previous internal build at `b4a8127` contained 206 modules with 20,480 lines. The expanded build still depends on Python. The native CLI check was added separately at `969c7ed`.

The frozen installer source passed all 399 offline suites in 167.38 seconds (R2468). The EXE started in smoke mode. Mining Station produced one game file next to the original and 192 distinct UMS12 bank and player pairs. Removal restored all 69 original components. On the modified Zombie Fallen input all 67 components and all 16 injected editor comments matched after removal. The game copy retained the 15 comments attached to surviving nodes. One commented action was also absent in the original baseline game output.

R2465 ran the packaged EXE on Mining Station, KSP 3 and the modified Zombie Fallen input. All three passed the independent startup check. The first two archives and reports matched R2380 byte for byte. Zombie Fallen had an identical MapScript. The only two changed report rows were the editor and game ScriptSnapshot entries recording different Triggers hashes. R2461 compared the XML and script retention pass on all 12 original inputs after the comment fix. Full 12-map package generation used the earlier frozen source tree listed above.

The batch checks generated artifacts. These results do not cover editor compilation, offline gameplay, restored purchases, or Battle.net.
