# Universal Multi Save 1.0 Preview 1

This Windows preview is for offline testing. The [source snapshot](https://github.com/VoVanRusLvSC2/UniversalMultiSave/tree/a94d42d749a6149cfe5864daa9699396f8b22035) identifies the exact compiler used for the test. Later commits on main can contain changes to the compiler.

## Try the wizard

1. Open `UMS-Setup-1.0-Preview-1.exe` and drop in an original editable map.
2. Keep **Expanded scenario support** enabled and click **Build map**.
3. Start the new `Name_UMS.SC2Map` next to the original. Keep your original map and existing game banks.
4. Save before an action, take the action, load and verify the previous state. Repeat the action and check that its reward occurs once. Try loading from a new session on the same map revision.

The tested executable is 22,142,132 bytes. Its SHA-256 is `0233253d631e63b8dbfc65460a4a0bba45e96536b3dee0842a6ab6bcee234608`.

## What the batch established

R1920 ran three local workers for 979.10 seconds. All 12 archive hashes and all 12 report hashes matched R1847. The compiler reported zero Blocked and zero Unsupported rows. No campaign files or player banks are included in this repository.

| Input | Supported | Partial | Suggested gameplay check |
| --- | ---: | ---: | --- |
| Star Party | 1,322 | 65 | Resume a turn with a delayed item effect and verify the next turn |
| Ultimate Boss Battles | 1,366 | 57 | Switch hero categories and confirm all buttons return |
| Roleplaying | 1,640 | 5 | Load a large bank twice and compare inventories |
| Mercs Episode 3 | 863 | 26 | Continue a line of dialogue and return camera control |
| Zombie Fallen | 732 | 18 | Restore selection, hero tint and the respawn timer |
| Unitazophobia | 649 | 28 | Resume a scenario event and interact with its dialog |
| KSP 3 | 291 | 20 | Go from two crystals to one and complete the objective again |
| Ice Baneling Escape 2 | 554 | 21 | Resume voting, gate movement and the countdown |
| Zombie World | 303 | 0 | Roll back a wave and verify its board and next spawn |
| Mining Station | 145 | 0 | Buy, roll back and rebuy an upgrade. Check ownership and fog |
| StarCraft Fortress | 182 | 0 | Resume a wave with construction in progress |
| Probes vs Zealot 2 | 944 | 22 | Compare production queues and upgrade levels |
| **Total** | **8,991** | **262** | |

The 262 partial fields include 99 controls and 79 dialogs. The reports also list three ExternalSkipped entries. One is an unverified debug record in Unitazophobia. Two are external UI handles in Ice Baneling Escape 2 whose lifetimes can end. That map has seven additional LibraryWait diagnostics about external trigger execution. Neither category is included in the partial count.

This run checked map preparation and static output. SC2 Editor compilation, gameplay, loading from another session and Battle.net have no result for this executable. Identical artifacts can preserve an existing bug.

## Code review

Start with the [architecture diagram](../README.md#project-architecture) and the [migration checks](pre-1.0-coverage.md). Rust owns the map I/O, Recovery VM host, statement analysis, helper specialization and generation of continuation workers. Python still drives the wizard, parts of analysis, field transfer and validation. The game runs Galaxy.

Review the ability to recreate destroyed controls, the order of restoring parent dialogs and the handling of event responses across recursive calls. A field should retain its partial status if its lifetime, dependencies or readback are unproven.
