# Expanded editor migration verification

The first run (R2945, commit `9f51d20e`) rebuilt all twelve private inputs with the native callback projection. Each output archive matched its R2928 baseline byte for byte. The second run (R2951, commit `07bbc029`) repeated four builds after moving editor dispatch and recursive child compilation into Rust. Only the four rows marked **yes** cover that later change.

| Map | Supported | Partial | ExternalSkipped | Workers | Wait sites | R2951 retest |
| --- | ---: | ---: | ---: | ---: | ---: | :---: |
| Ultimate Boss Battles | 1,366 | 57 | 0 | 384 | 1,322 | pending |
| Ice Baneling Escape 2 | 554 | 21 | 2 | 161 | 404 | pending |
| Zombie Fallen | 732 | 18 | 0 | 26 | 43 | yes |
| StarCraft Fortress | 182 | 0 | 0 | 27 | 854 | pending |
| KSP 3 | 291 | 20 | 0 | 72 | 299 | yes |
| Mercs Episode 3 | 863 | 26 | 0 | 219 | 698 | pending |
| Star Party | 1,323 | 64 | 0 | 304 | 906 | pending |
| Roleplaying | 1,640 | 5 | 0 | 422 | 4,126 | pending |
| Mining Station Rescue | 145 | 0 | 0 | 37 | 108 | yes |
| Unitazophobia | 650 | 27 | 1 | 75 | 396 | pending |
| Zombie World | 303 | 0 | 0 | 73 | 129 | yes |
| Probes vs Zealot 2 | 944 | 22 | 0 | 36 | 103 | pending |
| **R2945 total** | **8,993** | **260** | **3** | **1,836** | **9,388** | **4/12** |

## What was checked

- [Batch preparation](../tools/batch_recovery.py) ran with two jobs and an AST cache. The full run used the R2928 manifest as its baseline. Reports and archives were checked against their SHA-256 receipts.
- The multiset of status, type and field name matched the baseline on every tested map, including the three external skips and 22 persistent markers. Neither run had a Blocked or Unsupported row. The 260 Partial fields remain open.
- [Archive verification](../tools/check_compiled.py) checked the packed scripts. The [parking verifier](../rust/galaxy/src/frames/parking.rs) checks emitted wait sites against worker dispatch. Site counts do not measure simultaneous suspended instances.
- The runs used the Expanded host with the native extension. These checks cover source conversion and packing. They do not establish standalone Rust wizard parity, editor compilation, offline gameplay, network synchronization or correct gameplay after loading.

## Reproduction

Build the matching native extension, place it in the source checkout, and supply independent original maps with distinct stems. Use a fresh output directory for each run. Keep the same dependency roots and build options as the baseline. A subset requires its own reference inventory because the full baseline checks the complete map set.

```powershell
$maps = Get-ChildItem -LiteralPath $inputDirectory -Filter '*.SC2Map' | Select-Object -ExpandProperty FullName
python tools/batch_recovery.py --jobs 2 --cache $cache --out $output --baseline $baseline @maps
```

Compare the two manifests by map name and verify the actual archive digests. The test maps and player data stay outside the repository.
