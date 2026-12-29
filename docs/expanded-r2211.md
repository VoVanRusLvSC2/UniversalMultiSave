# Expanded UI compiler validation

R2211 rebuilt the original inputs at 053d6ee. All 1,170 non-test source inputs checked against Git matched. The batch ran three workers in 991.47 seconds. Both the packed SC2Map and report SHA-256 matched [R2182](expanded-r2182.md) for each row.

| Map | Supported | Partial | ExternalSkipped | LibraryWait | Build seconds |
| --- | ---: | ---: | ---: | ---: | ---: |
| Star Party | 1322 | 65 | 0 | 0 | 532.04 |
| Ultimate Boss Battles | 1366 | 57 | 0 | 0 | 429.01 |
| Roleplaying | 1640 | 5 | 0 | 0 | 309.47 |
| Mercs Episode 3 | 863 | 26 | 0 | 0 | 299.36 |
| Zombie Fallen | 732 | 18 | 0 | 0 | 86.17 |
| Unitazophobia | 649 | 28 | 1 | 0 | 261.97 |
| KSP 3 | 291 | 20 | 0 | 0 | 128.69 |
| Ice Baneling Escape 2 | 554 | 21 | 2 | 7 | 214.80 |
| Zombie World | 303 | 0 | 0 | 0 | 56.87 |
| Mining Station | 145 | 0 | 0 | 0 | 50.75 |
| StarCraft Fortress | 182 | 0 | 0 | 0 | 104.06 |
| Probes vs Zealot 2 | 944 | 22 | 0 | 0 | 290.43 |

The reports contain 8,991 supported fields, 262 partial fields, three external skips and seven library waits. No blocked, unsupported or unstable entries were reported. No partial status was relaxed during this migration.

## Later compiler changes

R2228 independently verified the same 12 archived copies with the newer compiler at b91847c. The frozen tree matched 1,175 non-test inputs. The check took 100.89 seconds. No fields were missing or added and no UI bindings were lost compared to R2182.

Only Star Party reported scalar widget factories or indexed widget constructors. Its 176 scalar factory rows correspond to 118 distinct field paths after collapsing array indices. The 33 indexed recipes include 25 anonymous controls.

### Star Party checks

R2220 initially compared the number of array families with the number of expanded rows. R2225 matched all 205 control names and types and isolated a difference in the insertion order of two guarded fields. R2226 replaced hash iteration with the first source position. R2227 ran two fresh compiler processes with different hash seeds on the original script. Both produced the same field order and the same rewritten script, recipes, ownership evidence and warnings. The original bindings were preserved. R2229 and R2230 included timing probes with different cache states and concurrent workloads. They cannot establish an end-to-end speedup.

## Scope

R2211 is a build comparison. R2228 uses existing archives. Neither run tested a checkpoint in StarCraft II or Battle.net. A release build still requires a full batch on its own revision and separate gameplay tests.
