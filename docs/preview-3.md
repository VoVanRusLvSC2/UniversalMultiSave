# Universal Multi Save 1.0 Preview 3

[Compiler snapshot](https://github.com/VoVanRusLvSC2/UniversalMultiSave/tree/3c28bfbc202af5641216f95525041e2a36ff53f6) · [MIT license](../LICENSE) · [Compiler checks](pre-1.0-coverage.md) · [Preview 2](preview-2.md)

This intermediate Windows build is for offline testing. The public release remains 0.49.

## Try it

1. Open `UMS-Setup-1.0-Preview-3.exe`. Select an original, editable `.SC2Map`.
2. Leave expanded scenario support enabled and choose **Build map**.
3. Start the new `Name_UMS.SC2Map` beside your original. Keep the original and the local recovery cache.

On a mission with a shop, save just before an upgrade, buy it and load. Check resources, level, button state and the ability to buy it again. Repeat from a new game with the same map revision. A successful build alone cannot confirm that mission logic continues after loading.

## What changed

* Rust now generates the four ordered field-transfer phases in one pass. It resolves selection aliases, linked constructors, user data fields and catalog effects.
* The compiler uses trigger ownership evidence independently of the wording of a diagnostic. Incomplete timer window evidence stays visible in the report.
* Corrected generated panel checks when a panel variable shadowed the helper name. The user data reader accepts multiline declarations.
* Data Table names such as `@FIELDS`, `$capture` and `UMS_OnLoaded(` stay literal in generated code. Automatic callbacks are wired only in owned template slots. AI rate instrumentation is scoped to the wave template.
* The assembler still uses Python and Rust. The distributed map runs Galaxy. Players do not need either development toolchain.

## Windows build

The wizard is 22,665,544 bytes. Its SHA-256 is `f36a1cf74b4ab3d0f2441d33f93eb4232bee6afec8b3d0a5a289cddd5e677720`. The embedded project license and native extension matched the build inputs.

The startup check passed. Preparing Mining Station with a Cyrillic file name containing spaces created just the original and the playable copy. **Remove UMS** generated a third, clean map. All 69 listed components matched the original, including GUI triggers. The original file hash stayed unchanged.

The packaged project Python modules contain 27,625 source lines, down from 29,682 in Preview 2. This count includes comments, blank lines, bundled checks and the wizard. It excludes third-party packages, standalone tools and tests. The Rust bridge is temporary. Line counts do not measure gameplay coverage.

## Packed map checks

R2061 built the maps through this executable. A separate process opened and verified each resulting archive. Three concurrent workers took 915.73 seconds in total. Individual timings below measure map preparation and packed verification under concurrent load. They do not measure in-game save or load times.

| Map | Supported | Partial | Build seconds | Verification seconds |
| --- | ---: | ---: | ---: | ---: |
| Star Party | 1,322 | 65 | 509.61 | 32.17 |
| Ultimate Boss Battles | 1,366 | 57 | 443.86 | 19.82 |
| Roleplaying | 1,640 | 5 | 322.92 | 40.46 |
| Mercs Episode 3 | 863 | 26 | 281.55 | 14.16 |
| Zombie Fallen | 732 | 18 | 67.66 | 4.52 |
| Unitazophobia | 649 | 28 | 254.70 | 11.35 |
| KSP 3 | 291 | 20 | 98.73 | 5.86 |
| Ice Baneling Escape 2 | 554 | 21 | 197.87 | 8.53 |
| Zombie World | 303 | 0 | 36.55 | 2.64 |
| Mining Station | 145 | 0 | 20.35 | 2.57 |
| StarCraft Fortress | 182 | 0 | 61.26 | 4.35 |
| Probes vs Zealot 2 | 944 | 22 | 268.45 | 11.15 |

All 12 archive hashes and all 12 report hashes matched Preview 2. The reports still contain 8,991 supported and 262 partial fields. Blocked, Unsupported and Unstable each have zero entries. Three ExternalSkipped and seven LibraryWait diagnostics remain separate. [Per-map checksums and counts](preview-3.csv)

The checks above cover compilation and archive structure. Native Galaxy compilation in the editor, resuming missions in StarCraft II and network synchronization still require separate testing.
