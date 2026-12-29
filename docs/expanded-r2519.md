# Windows build and twelve-map regression check

The local Windows executable at `91c511a` has SHA-256 `f95558b60ecc884d3f615090283af14fa69020295e0fa3b3ea9ef81f32a55ce3`. The QA run checked 1,917 source files against Git before running the standalone compiler with three workers. Input maps, user data and outputs were isolated. R2519 finished in 848.69 seconds. Every one of the 12 map archives and 12 reports matched [R2457](expanded-r2457.md) by SHA-256.

| Map | Supported | Partial | Wait sites | Build seconds |
| --- | ---: | ---: | ---: | ---: |
| Star Party | 1322 | 65 | 906 | 436.68 |
| Ultimate Boss Battles | 1366 | 57 | 1322 | 398.32 |
| Roleplaying | 1640 | 5 | 4126 | 250.28 |
| Mercs Episode 3 | 863 | 26 | 698 | 271.36 |
| Zombie Fallen | 732 | 18 | 43 | 63.11 |
| Unitazophobia | 649 | 28 | 396 | 243.15 |
| KSP 3 | 291 | 20 | 299 | 94.24 |
| Ice Baneling Escape 2 | 554 | 21 | 404 | 220.94 |
| Zombie World | 303 | 0 | 129 | 44.60 |
| Mining Station | 145 | 0 | 108 | 29.36 |
| StarCraft Fortress | 182 | 0 | 854 | 72.56 |
| Probes vs Zealot 2 | 944 | 22 | 103 | 244.02 |
| Total | 8991 | 262 | 9388 | |

Build times overlap. Wait sites count locations in the scripts. No blocked, unstable or unsupported rows were recorded. Three external skips and seven library waits remain separate. The 262 partial fields still include 99 controls and 79 dialogs.

The independent Rust startup check also found the GUI and Galaxy entry points in all 12 archives. The packaged smoke check, preparation and removal passed on a copy of Mining Station with a Cyrillic file name. Removal restored all 69 original components. The 95 game components and the report matched the prior Windows build at `a577992`.

## Independent recheck after the ownership changes

R2538 used the new Rust verifier to inspect the delivered R2519 scripts and compare them with R2457 in 80.06 seconds. No fields were missing or added. The comparison found no removed or lost UI bindings. All per-map evidence records matched the earlier inspection. The packed scripts contain 398 live control owner checks. R2539 also compared generated Galaxy and reports on 217 samples in two modes and found 434 exact matches.

The frozen executable predates the stricter verifier. A separate mutation test inserted a new storage key between calculating an indexed address and using it. The original verifier accepted that script. Tests now cover literal replacement, computed replacement and suffix assignment at preflight, save and prepare. This fixture demonstrates a missed validation error. No such overwrite was observed in the delivered archives.

These checks measure assembly, script verification and reproducibility. They do not measure gameplay, performance of save and load inside SC2, or multiplayer synchronization. Later changes to the verifier are checked separately against the assembled scripts.
