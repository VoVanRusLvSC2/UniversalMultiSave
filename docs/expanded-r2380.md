# External library and call graph migration

R2380 built twelve original maps from a frozen checkout of `83d0af2`. All 1,234 checked inputs matched Git. Three workers took 910.52 seconds. SHA-256 matched [R2350](expanded-r2350.md) for all 12 archives and all 12 reports. R2390 independently read the packed files in 78.64 seconds. No fields were missing or added and no UI bindings were lost.

| Map | Supported | Partial | ExternalSkipped | LibraryWait | Build seconds | Partial by type |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Star Party | 1322 | 65 | 0 | 0 | 448.12 | Control 25, actor 13, trigger 10, Dialog 9, sound 4, region 2, revealer 2 |
| Ultimate Boss Battles | 1366 | 57 | 0 | 0 | 413.01 | Control 30, Dialog 18, sound 5, Ping 2, bank 2 |
| Roleplaying | 1640 | 5 | 0 | 0 | 289.24 | Control 2, sound 2, Dialog 1 |
| Mercs Episode 3 | 863 | 26 | 0 | 0 | 277.34 | Dialog 13, Control 10, doodad 1, revealer 1, sound 1 |
| Zombie Fallen | 732 | 18 | 0 | 0 | 82.62 | Dialog 10, Control 7, bank 1 |
| Unitazophobia | 649 | 28 | 1 | 0 | 240.42 | sound 10, Control 9, Dialog 7, bank 1, string 1 |
| KSP 3 | 291 | 20 | 0 | 0 | 117.44 | Control 8, Cutscene 7, Dialog 4, actor 1 |
| Ice Baneling Escape 2 | 554 | 21 | 2 | 7 | 192.26 | trigger 7, doodad 5, Control 3, Dialog 2, bank 2, revealer 1, timer 1 |
| Zombie World | 303 | 0 | 0 | 0 | 40.66 | — |
| Mining Station | 145 | 0 | 0 | 0 | 25.60 | — |
| StarCraft Fortress | 182 | 0 | 0 | 0 | 81.02 | — |
| Probes vs Zealot 2 | 944 | 22 | 0 | 0 | 258.07 | Dialog 15, Control 5, bank 2 |

## Scope

- 8,991 supported fields, 262 partial. No blocked, unsupported or unstable entries. The counts of skipped external fields and library waits remain separate.
- Control 99, Dialog 79, sound 22, trigger 17, actor 14, bank 8, Cutscene 7, doodad 6, revealer 4, region 2, Ping 2, string 1, timer 1.
- The packed verifier checked 9,388 static wait sites. This measures the generated script. It does not measure simultaneous instances.
- A failed provider used to leave partial call edges when another installed library was selected. A two-provider fixture reproduced the error. The compiler now commits its callback graph, age arrays and helper ownership together.
- On the same twelve original MapScript inputs, R2385 compared edits, site counts and residual calls. R2393 compared linked consequences for 8,972 functions and 3,977 trigger records. The 1,708 diagnostics also matched. R2396 checked the new SDK ledger at 204,003 call sites. Ten SDK and editor signature differences remain unconfirmed in game. These are isolated compiler comparisons after R2380.
- The independent comparison uses SHA-256 of report and archive contents, with the original baseline manifest. Reproduce with tools/batch_recovery.py and tools/recheck_archives.py. Original maps and banks stay local.
- No StarCraft II playthrough, editor compilation or Battle.net run is included. This work preserves coverage. It closes no partial fields.

## Local Windows build

The private R2400 test executable uses `b4a8127`. This includes the later changes to observer routing, the consequence graph and the SDK audit. Its 1,240 checked inputs matched Git. The executable contains the project MIT license and the intended native module. The local executable is 24,351,774 bytes with SHA-256 `6c8781e82f505b57a67139a3b4b370f1d9134d162be7b7715c1c57d43b28e08e`.

R2402 ran the wizard smoke test in 3.68 seconds. On Mining Station with a Cyrillic file name containing a space, preparing the map took 22.97 seconds. Only the original and the playable copy appeared in the maps folder. The original stayed byte-identical. The audit listed 145 supported fields and zero partial fields. Removing UMS took 5.06 seconds. The resulting clean map matched all 69 original components including editable triggers. Changing the file name affected the title and generated bank ID on the startup line.

R2403 repeated preparation with the same input file name and bank ID as R2380. The archive and detailed report both matched byte for byte. This executable was tested on Mining Station. The twelve-map batch used the earlier frozen source tree.

The PyInstaller module lists for Preview 3 and R2400 contain 223 and 206 project Python modules including the entry point. Their source snapshots contain 27,793 and 20,480 lines respectively, including blanks and comments. R2400 still ships 3,412 lines of Python verification and 417 lines of wizard code. These counts exclude development tools and third-party packages. They are not a functional completion estimate.
