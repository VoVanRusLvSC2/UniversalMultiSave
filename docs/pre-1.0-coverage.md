# Pre-1.0 coverage check

The local R1062 batch used compiler revision `a138d1a`. All 12 maps built, and the packed Galaxy checks passed on all 12. This is a static inventory. No claim of successful gameplay follows from these counts.

| Map | Supported | Partial | External skipped |
| --- | ---: | ---: | ---: |
| Star Party | 1264 | 118 | 0 |
| Ultimate Boss Battles | 1329 | 89 | 0 |
| Roleplaying | 1629 | 16 | 0 |
| Mercs Episode 3 | 853 | 34 | 0 |
| Zombie Fallen | 707 | 43 | 0 |
| Unitazophobia | 617 | 60 | 1 |
| KSP 3 | 277 | 34 | 0 |
| Ice Baneling Escape 2 | 549 | 24 | 2 |
| Zombie World | 302 | 1 | 0 |
| Mining Station Rescue | 143 | 2 | 0 |
| StarCraft Fortress | 181 | 1 | 0 |
| Probes vs Zealot 2 | 912 | 54 | 0 |
| **Total** | **8,763** | **476** | **3** |

Against the previous per-map reports (R1055–R1057), seven fields gained support. Two Roleplaying windows now use staged image slots. Four Unitazophobia controls retain their player-specific owner across progress updates. One Zombie Fallen window now restores its five labels in creation order and retires the family together on an early rollback. No fields or tracked UI bindings disappeared. No fields were classified as Blocked, Unsupported or Unstable.

## Remaining work

- 242 controls and 118 dialogs still need evidence for lifetime, properties or references. The largest map inventories are Star Party and Ultimate Boss Battles.
- 116 other partial fields include 23 triggers, 22 sounds and 14 actors. The three external omissions need separate review.
- A timed ping now checks duration data and readback. The remaining lifetime of a finite marker still requires an engine test.
- The later runtime revision `8ea8aa8` was embedded and checked separately on Roleplaying, Unitazophobia and Mercs. All 3,210 field verdicts matched R1062. The SC2 editor reopened and compiled the mod, with 437 function bodies compared and zero differences.
- The Station offline probe exited during graphics device creation before any evidence bank was written. Purchases, marker behavior and continued gameplay remain unverified. No Battle.net run was performed.

## Targeted follow-up builds

The following comparisons use R1062 as the baseline. Each packaged map passed inspection. No field or UI binding evidence disappeared.

| Build | Map | Partial before | Partial after | New evidence |
| --- | --- | ---: | ---: | --- |
| R1065 | Ultimate Boss Battles | 89 | 86 | Voting controls retain their parent through synchronous portrait setup |
| R1065 | Probes vs Zealot 2 | 54 | 54 | Regression check |
| R1065 | Zombie Fallen | 43 | 43 | Regression check |
| R1066 | Unitazophobia | 60 | 59 | The final shared window in a startup callback can be retired safely |

R1065 includes `b7c4302`. R1066 includes `d4e334e`. The latter checks that each script consumer replaces the engine cursor before reading it. A conditional allocation alone does not establish ownership. The regression run completed 149 scripts with 525 PASS messages, including simulations of repeated retirement and recreation.

## R1067 full rebuild

All twelve maps built from `f65e468` and passed packed-script inspection. Against R1062 the same four fields changed to Supported, with zero missing fields and zero lost UI evidence. The inventory contains 8,767 Supported, 472 Partial, 3 ExternalSkipped, zero Blocked and zero Unsupported. This measures compiler coverage. In-game verification is still outstanding.

| Map | Partial |
| --- | ---: |
| Star Party | 118 |
| Ultimate Boss Battles | 86 |
| Unitazophobia | 59 |
| Probes vs Zealot 2 | 54 |
| Zombie Fallen | 43 |
| KSP 3 | 34 |
| Mercs | 34 |
| Ice Baneling Escape 2 | 24 |
| Roleplaying | 16 |
| Mining Station | 2 |
| Zombie World | 1 |
| StarCraft Fortress | 1 |

## R1069 chained animation workers

Star Party, Ultimate Boss Battles and Unitazophobia passed packed inspection with the compiler changes in `7c77cc2`. Against R1067 the counts were 117, 86 and 59 partial fields respectively. The combined inventory with the nine unchanged R1067 reports is 471. No field or UI evidence was lost in the three comparisons.

The new evidence covers a repeated image with explicit rotation. Both creation sites have an owned reconstruction route. The compiler checks the trigger handles, callbacks and nested arguments leading to each next allocation. It excludes the original animation workers from the reconstruction code. The regression fixture also rejects an earlier cursor read in a worker. Actual animation timing remains unverified in SC2.

Star Party still has 46 registered fields without a reconstruction route, comprising 36 controls and 10 dialogs. Matching their report paths against the Recovery tree found 29 fields with one registration site, 16 with multiple sites and one without a direct registration. Twenty-seven of the 46 are indexed. Site counts alone do not prove stable ownership or safe replay. In particular, the character selection loop interleaves controls belonging to different windows and uses live record fields for artwork and labels.

## Reproduction

Use a CSV manifest with columns `map,revision,report,sha256` for each run. Each report path is relative to its manifest. Keep map identifiers stable and use one revision for the candidate run.

```sh
python tools/compare_scenario_reports.py previous.csv candidate.csv changes.json --require-full
python tools/partial_audit.py candidate.csv remaining
```

The full-coverage check is expected to fail until the partial and external inventories are resolved. Preserve the reports and compiled copies locally for further testing.
