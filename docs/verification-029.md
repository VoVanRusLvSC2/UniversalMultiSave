# Universal Multi Save 0.29 beta verification

20 December 2026. Local test build. Previous results are in docs/verification-028.md.

## What was checked

| Check | Result |
|---|---|
| Offline regression suite | 108 PASS lines from python run-tests.py, exit 0 |
| Python organization | 1,174 lines in the largest source file. The build test rejects 1,500 or more. |
| Editor | Native save and reopen of the mod, XML generation and compile, 384 function bodies compared with 0 differences |
| Native map compilation | Demo, Scenario Lab, Combat Lab, Cinematic Lab, Stress Lab, Script Lab, private Local Lab and private KSP 3 Offline passed |
| SC2EditorMCP | Ten archives packed and reopened. Every component checked against its SHA-256 manifest. |
| Talv Galaxy | Eight map scripts and the wizard campaign copy, zero errors and warnings. Hints remain, including 604 on the private campaign. |
| Layout | Core references, textures and 32 hookups checked, four modeled viewport sizes |
| Windows wizard | Four local map preparations completed. A map with UMS already installed returned exit code 2 in unattended mode. The prepared campaign passed the bounds and objective rewind simulations. |
| Portable Expanded | Extracted package produced byte-identical MapScript, Triggers, BankList and TSV for both KSP variants in isolation |
| Online campaign copy | Local packaging and script, bank and TSV parity with Offline. Battle.net assets and gameplay untested. |

## Custom Galaxy checks

The script fixtures exercise a callback inside a GUI definition, a local include, an event registered by computed name and a project with no Triggers file. The editor initially truncated unindented lines of a rewritten callback. Padding each changed XML block before export fixed the issue. A missing Triggers.version descriptor on the script-only fixture also triggered editor warnings. The generated copy now includes the same descriptor as the mod.

After those fixes the native editor generated and compiled Script Lab, Local Lab, the dynamic callback fixture and a script-only map with clean editor diagnostics. A token comparison of 111 worker and adapter function bodies across these four outputs found zero differences. The wizard reproduced all components of the script-only fixture. Talv reported zero errors and warnings on those four maps and on the script-only standalone adapter.

The original 0.29 campaign comparison remains unchanged. Exporting both variants from the current portable distribution reproduced their script, Triggers XML, bank manifest and coverage TSV byte for byte. Additional custom fields change the binding schema of affected maps. Create fresh checkpoints for those maps.

## Simulator results

These are deterministic tests of generated Galaxy or its modeled native calls. They do not measure StarCraft II thread limits or disk capacity.

- The generated field readers and writers restored a custom crystal count from two to one in 20 simulated rewinds, including its completion flag, text, nested record arrays and globals named like compiler temporaries. A guarded event did not evaluate its initializer during a hold.
- The same wait site held 512 live invocations. At 13 seconds into a 30 second delay, the snapshot retained 17 seconds. After 20 rewinds the last timeline completed 512 times. The 513th request caused an active-count mismatch and blocked capture.
- Pre-load cancellation stopped prior worker instances. Slot reuse kept invocation order. Duplicate and out-of-order frame IDs were rejected.
- A local Galaxy callback registered after startup ran through a game-time delay and a real-time delay. It resumed twice with player reassignment and credited the final reward once. The local lab also passed the native compiler.
- Wait capture checked unit references and group sizes against the active registry. A dead reference or a lost group member blocked capture. Null and empty player groups stayed distinct. The loader rejected a partial group.
- Malformed frame metadata was rejected. An incompatible schema caused a fallback to an older compatible bank. With no valid candidate the loader refused the restore.
- Native wait detection covered 15 wait functions plus synchronous and computed TriggerExecute flags. Detection does not imply resumability. Unmanaged waits block capture on observed active handles. A computed registration was tracked through destruction. The separate registry refused capture on overflow.
- The parser followed local calls, protected comments and quoted strings and handled multiline control flow. A test generated 81 nested helpers. A separate simulation executed 17 nested calls with a single initial argument evaluation. A nested suspending argument was lowered in source order.
- Fades were checked at 0, 25, 50, 75 and 99 percent. An 11 second range saved four seconds in retained seven seconds. A dialog movie moved to a replacement control using its stable key.
- Changed unit life, currency and upgrade level each changed the diagnostic sample and produced a first mismatch. A separate reference run compared the sequence of actions, timestamps, sampled world state and hashes against nine interrupted runs, including waits with one tick remaining. The generated Galaxy worker and the diagnostic hash ran with modeled world storage. No live client comparisons were possible.
- Campaign fixtures covered four difficulty choices and four wait positions, stale clicks, transitions between map bounds, task counters, the drop action and the movie tail. Bounds and objective simulations each ran 20 rewinds on both variants.
- Dictionary tests exercised 500 to 4,000 objects. A separate pause test modeled 9,000 units. Neither establishes the capacity of an actual bank.

## Coverage and limits

The private KSP 3 fixture has 196 prepared wait sites. Of these, 192 are in map handlers, two in library initialization and two in a dormant helper. Seven film boundaries are counted separately. Five campaign play calls and 49 bookmark registrations were identified. The report lists 148 handlers stopped on load, 83 guarded event entry points and seven placed-unit listener bindings.

The TSV has 93 Supported and 203 Partial fields. Both campaign copies passed strict preparation against a second export. The check without a second export produced the same TSV. Ten anonymous-looking record members are pinned to GUI identities. The cinematic flag and timer background handles now participate in snapshots. Actor and objective pointer recipes are partial. Two bridge regions use observed lifetimes. Three unused vision fields accept only null handles and block capture on unexpected values. The test does not establish that explored fog is reversible.

The previous build rejected 13 risks. New tests reject changed record shapes, unsafe panel helpers, unobserved releases, invalid mapped players and incompatible binding schemas. The two campaign scripts and the wizard output ran 20 modeled bridge rewinds across eight owner slots. Both the attack and respawn image builders produced their expected texture calls.

A supported call path is specialized at generation time. The runtime cannot serialize an arbitrary native stack, recursively suspended functions, external private state or opaque dynamic callbacks. A wait with no observable trigger can evade the active-count guard. Missing world bindings may require recovery. A bookmark range without exact seeking, cursor timing and a fade with an unknown initial value remain estimates.

## Required client tests

Four client launches failed during Direct3D device creation before a playable session opened, including a 1920 × 1080 run in the display mode previously used by the editor. Neither disk persistence nor client performance nor multiplayer synchronization was measured. Test a new format 10 checkpoint during hero selection, during a movie and before an attack. Advance the mission, load it and compare the objective count, playable area, timer background, music, unit selection and next wave. Verify the Stress Lab actually reaches 512 live threads before saving. Repeat after a full restart and with four clients, including four to three seats. Validate performance, input, disk writes, engine limits and multiplayer synchrony separately. Keep the 0.28 files for their matching release.
