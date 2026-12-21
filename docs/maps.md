# Map verification log

The test maps are private. Only the names and results are published.
A successful build means the preparation tool produced a gameplay copy, editable project and TSV report. It does not certify every mission path.

## 0.40 preparation

All eight inputs built. Counts in the first two columns are literal call sites in the original MapScript. The last column counts Blocked rows in the generated report. These paths can defer a save while active.

| Map | Wait | TriggerCreate | Blocked rows |
| --- | ---: | ---: | ---: |
| Ultimate Boss Battles | 1109 | 815 | 72 |
| STAR CRAFT: Roleplaying | 3153 | 514 | 76 |
| Unitazophobia | 388 | 195 | 17 |
| Probes vs Zealot 2 | 48 | 436 | 12 |
| Mercs: Episode 3 | 645 | 447 | 92 |
| Ice Baneling Escape 2 | 247 | 385 | 39 |
| StarCraft Fortress | 33 | 124 | 27 |
| Fallen World: Last Stand | 42 | 135 | 4 |

The editor export check for StarCraft Fortress rejects original placed object IDs outside the signed 32-bit range. No objects were renumbered.

## 0.40 offline probes

A scripted probe requests a save at mission second 8, loads slot 1 five game seconds later and samples the clock after another three seconds. A pass requires successful stage 1, no probe error, a validated bank matching the clock and a later sample showing time advancing. This tests the opening only.

| Map | Objects | Bank keys | Save / restore / later | Whole probe |
| --- | ---: | ---: | --- | ---: |
| Probes vs Zealot 2 | 1023 | 7986 | 8 / 8 / 11 | 132.41 s |
| Ice Baneling Escape 2 | 394 | 1925 | 8 / 8 / 11 | 82.32 s |

## Earlier coverage

- [KSP 3 and Zombie World](verification-038.md) used scripted game probes for two crystals and wave rollback respectively.
- City of Tempest returned from mission second 8 to 8 and reached 11 in the offline opening probe.
- [Star Party and Warships](verification-039.md) exercised three and four bank files respectively.
- The repository also includes the UMS demo, Scenario Lab, Combat Lab, Cinematic Lab, Script Lab and Stress Lab. These are fixtures. They are excluded from the count of third-party maps.

No Battle.net results are inferred from these local checks.
