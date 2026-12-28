# Universal Multi Save 1.0 Preview 2

This intermediate Windows build is for offline testing. [Compiler source](https://github.com/VoVanRusLvSC2/UniversalMultiSave/tree/fa84ea5cb76967a51f170cd1a29fd2588c975040) · [MIT license](../LICENSE) · [Migration checks](pre-1.0-coverage.md)

## Try a map

1. Open `UMS-Setup-1.0-Preview-2.exe`. Select the original editable map.
2. Keep **Expanded scenario support** selected and click **Build map**.
3. Play the new `Name_UMS.SC2Map` next to the original. Keep your original and the local recovery cache.

Save before a purchase, buy the upgrade and load the checkpoint. Compare resources, upgrade levels, button availability and the next purchase. Then repeat in a new game with the same map revision. Report the map revision and the first action that differs.

The Windows executable is 22,308,533 bytes. Its SHA-256 is `6d8ccd1d07e8097ec07b972779d8d5f5e3145c1d2aadd68a8d246b8d4ab8a261`.

## Changes since Preview 1

* Rust emits the checkpoint field codecs, sparse arrays, reference checks, phase barriers and trigger subscriptions. The wizard and parts of the expanded compiler still use Python.
* The compiler now handles names such as `k` separately in authored globals, generated locals, structure members and string literals. Timer-window styling uses call nodes and preserves localized arguments.
* A conditional library trigger could assign to an undeclared variable in the generated preflight function. The redundant assignment was removed. The trigger environment is still checked before loading.

## Evidence

* 149 Rust tests passed, one ignored. Clippy passed with warnings treated as errors. All 65 selected integration scripts passed.
* The packaged wizard passed its startup check. The executable prepared a packed copy of Mining Station using a Cyrillic file name with spaces. The source hash stayed unchanged. The folder contained exactly two maps before removal.
* The play copy includes generated trigger changes. **Remove UMS** produced a separate clean map. All 69 listed components matched the original byte for byte, including the GUI trigger data.

## Packaged compiler results

R1961 prepared all 12 maps through this executable and verified the packed output from source. Three workers took 845.17 seconds in total. The times below measure individual builds under concurrent load. They do not measure checkpoint latency in SC2.

| Map | Supported | Partial | Build seconds |
| --- | ---: | ---: | ---: |
| Star Party | 1,322 | 65 | 439.61 |
| Ultimate Boss Battles | 1,366 | 57 | 381.83 |
| Roleplaying | 1,640 | 5 | 286.68 |
| Mercs Episode 3 | 863 | 26 | 261.24 |
| Zombie Fallen | 732 | 18 | 85.54 |
| Unitazophobia | 649 | 28 | 230.98 |
| KSP 3 | 291 | 20 | 116.23 |
| Ice Baneling Escape 2 | 554 | 21 | 202.04 |
| Zombie World | 303 | 0 | 38.14 |
| Mining Station | 145 | 0 | 20.57 |
| StarCraft Fortress | 182 | 0 | 69.45 |
| Probes vs Zealot 2 | 944 | 22 | 240.10 |

The same 8,991 supported and 262 partial fields remain. The reports contain zero Blocked, Unsupported and Unstable entries. Three ExternalSkipped and seven LibraryWait diagnostics remain separate from this count.

Eleven archive and report hashes matched the [Preview 1 baseline](preview-1.md). In Ice Baneling Escape 2 the generated MapScript lost one redundant mask assignment before the environment check. The only report difference was the script snapshot. This particular map had a mask declaration. A separate library fixture reproduced the missing declaration.

Galaxy compilation by the editor, full missions and Battle.net require separate checks. No campaign files or player banks are distributed with this repository.
