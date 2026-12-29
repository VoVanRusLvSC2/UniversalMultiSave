# Field schema and UI verifier regression

The expanded compiler from `ab6a1ae` rebuilt all twelve private maps in 999.54 seconds with three workers. R2553 used the source distribution and its release-mode Rust extension. Build durations overlap. The SHA-256 hashes for all twelve archives and all twelve reports matched the [R2519 executable run](expanded-r2519.md). Input maps and player data are excluded from this repository.

| Map | Supported | Partial | Wait sites | Build seconds |
| --- | ---: | ---: | ---: | ---: |
| Star Party | 1322 | 65 | 906 | 487.03 |
| Ultimate Boss Battles | 1366 | 57 | 1322 | 432.31 |
| Roleplaying | 1640 | 5 | 4126 | 330.95 |
| Mercs Episode 3 | 863 | 26 | 698 | 268.05 |
| Zombie Fallen | 732 | 18 | 43 | 77.34 |
| Unitazophobia | 649 | 28 | 396 | 298.42 |
| KSP 3 | 291 | 20 | 299 | 126.33 |
| Ice Baneling Escape 2 | 554 | 21 | 404 | 269.5 |
| Zombie World | 303 | 0 | 129 | 43.59 |
| Mining Station | 145 | 0 | 108 | 29.43 |
| StarCraft Fortress | 182 | 0 | 854 | 76.16 |
| Probes vs Zealot 2 | 944 | 22 | 103 | 299.85 |
| Total | 8991 | 262 | 9388 | |

The remaining partial rows are distributed across 13 types. Controls and dialogs account for 178 of 262 rows. There were no Blocked, Unsupported or Unstable rows. Three ExternalSkipped and seven LibraryWait rows remain separate.

| Type | Partial |
| --- | ---: |
| Control | 99 |
| Dialog | 79 |
| sound | 22 |
| trigger | 17 |
| actor | 14 |
| bank | 8 |
| Cutscene | 7 |
| doodad | 6 |
| revealer | 4 |
| region | 2 |
| Ping | 2 |
| string | 1 |
| timer | 1 |

## What changed

UMS12 hashes the original inventory after type resolution and publication of implicit parents. Section order follows the bank contract. A first attempt froze rows too early. Four of 434 examples changed the identifier, including three control aliases and one shared dialog. Deferring the prefix resolved all four differences. R2563 generated identical Galaxy and report bytes in both modes for all 217 examples.

Star Party was the only map with LayerRow50 and LoopRepair50 records in this batch. R2559 rebuilt it separately with the later Rust layer and journal planner in `b15153b`. Both output hashes matched R2519. That targeted run took 523.45 seconds to build. The other eleven archives were built before this later planner change.

## Packed widget checks

The previous verifier joined tokens and searched for substrings. In a damaged fixture both a string containing the expected artwork call and a different function with the same suffix passed. The new verifier reads tokens in the matching field and phase. It checks parent ownership, sibling order, construction, dynamic inputs and the child link.

The first independent recheck (R2562) rejected a valid Star Party constructor. The packer instruments certain constructors with the exact `UMSX_` prefix. The verifier now accepts the original constructor and that wrapper. The regression fixture also supplies an unrelated prefix, a string literal and a longer function name to exercise rejection.

R2565 rechecked all twelve archived scripts with the corrected verifier in 59.88 seconds. It validated 33 indexed families. The comparison detected zero missing or added fields and zero lost or removed UI bindings. Evidence for every map matched the earlier independent R2538 inspection.

## Scope of verification

Wait sites count source locations. These are build, verifier and offline simulation results. Neither SC2 gameplay nor Battle.net synchronization was tested here. Identical output preserves both the existing support and its limitations.
