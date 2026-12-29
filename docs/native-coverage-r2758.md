# Native source coverage on twelve maps

R2754 ran the packaged Windows CLI on eleven original MPQ files and one
component tree (KSP 3). The command returned the same decoded JSON as
the host at `30f6a1d` for every input. The read-only run took 117.98 s
in total, including the archive adapter and process startup.

R2758 repeated the comparison with the linked semantic project, type
catalogs, action ledger and state dependency graph. The packaged tool
ran with an invalid `PYTHONHOME` and no `PYTHONPATH`. Python launched
the test processes and compared the reference data. The CLI runs
Rust and the bundled Recovery JavaScript through QuickJS. The tests
checked source file hashes before and after each run.

```powershell
./ums-map.exe --coverage ./Example.SC2Map --audit-all > audit.json
```

The timing columns show single runs in seconds. Other build and test
jobs shared the machine. Do not treat these as gameplay load times.
The short and detailed comparisons both passed for each row below.

| Map | Functions | Calls | Triggers | Uncertain dispatch or target | Source | Detailed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Ultimate Boss Battles | 1,818 | 36,619 | 815 | 401 | 20.23 | 37.74 |
| Ice Baneling Escape 2 | 914 | 19,150 | 385 | 186 | 8.31 | 18.16 |
| Zombie Fallen | 329 | 9,044 | 135 | 24 | 5.48 | 11.55 |
| StarCraft Fortress | 379 | 10,149 | 124 | 26 | 4.90 | 10.64 |
| KSP 3 | 341 | 8,441 | 162 | 126 | 3.66 | 7.57 |
| Mercs Episode 3 | 989 | 17,732 | 447 | 262 | 11.63 | 26.10 |
| Star Party | 1,084 | 23,037 | 458 | 353 | 16.18 | 31.80 |
| Roleplaying | 1,079 | 24,419 | 514 | 5 | 15.85 | 29.49 |
| Mining Station Rescue | 204 | 2,450 | 100 | 0 | 1.45 | 5.85 |
| Unitazophobia | 413 | 25,016 | 195 | 211 | 12.32 | 28.02 |
| Zombie World | 423 | 6,816 | 206 | 42 | 2.85 | 11.83 |
| Probes vs Zealot 2 | 999 | 21,130 | 436 | 72 | 15.12 | 30.42 |
| **Total** | **8,972** | **204,003** | **3,977** | **1,708** | **117.98** | **249.17** |

## Interpreting the results

All twelve linked projects parsed without a syntax diagnostic. Of 1,708
uncertain entries, 1,333 have trigger callback candidates, 40 use a dynamic
trigger handle without known candidates and 335 have an unknown target.
A candidate edge helps propagate potential writes. It cannot prove which
trigger instance will be live at the checkpoint. These are call sites in the
dependency report. The [last full Expanded comparison](expanded-r2721.md)
counts 262 partially supported fields in a separate inventory.

The new audit reproduced the [declaration comparison](native-catalog-check.md).
The only direct site matching the ten conflicting names was a standalone
`UnitAbilityAdd` call in Unitazophobia at line 9299. Both declarations take
the same arguments and the script discards the result. The public
[Galaxy reference](https://mapster.talv.space/galaxy/reference/unit-ability-add)
uses the SDK result type. The recorded client and editor agree with each other.

The unit may still need an ability added or removed after a load. The
[combat](../src/mod/Combat.galaxy) and [advanced](../src/mod/Advanced.galaxy)
passes iterate the current ability list. To verify membership, compare the
ability IDs on the same logical unit before granting the ability, after granting
it and after returning to each checkpoint. Repeat on a recreated unit and in
a new game. These source checks establish no gameplay result.

## Separate checks

The Windows package test prepared, inspected, packed, unpacked and removed
UMS on GUI and script-only fixtures. Packed and component reports matched.
A dedicated worker reserves native stack space for Recovery. See the
[Rust thread stack documentation](https://doc.rust-lang.org/std/thread/index.html#stack-size)
and [QuickJS runtime limits](https://bellard.org/quickjs/quickjs.html).
The package uses basic world checkpoints for preparation. The Expanded
compiler still uses host orchestration.

No SC2 Editor, live offline mission or Battle.net run is included here.
