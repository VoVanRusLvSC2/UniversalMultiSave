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

The [Preview 1 test matrix](preview-1.md) is the baseline. Galaxy compilation by the editor, full missions and Battle.net require separate checks. No campaign files or player banks are distributed with this repository.
