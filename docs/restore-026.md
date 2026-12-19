# Universal Multi Save 0.26 beta

## Save and resume

The solo menu holds the mission on entry. In multiplayer, opening the browser does not interrupt the team. The leader accepts or edits the proposed title, then Save checkpoint starts a shared transaction. A team load holds the mission after approval. Voting, progress and the fade use real time.

Titles allow Russian and English letters, digits, spaces and simple punctuation. The limit is 32 characters. Leading and trailing spaces are trimmed. Identical names occupy distinct stages. A saved title is a value in the format 9 section and never becomes a bank name. The draft stays in the input control if a save fails.

## Transition and recovery

Expanded remembers map calls to GameSetLighting. The curtain reveals the world under UMSResumeGray and blends back to the known profile over 0.8 seconds. An unknown profile keeps the ordinary fade. A new light cue takes priority during the transition.

Recovery uses temporary UMS.ram and UMS.ridx entries in the global Data Table. Keep these prefixes reserved. Both A/B banks retain their space for saved stages. The transaction discards the temporary entries on exit. A failed preflight keeps the running world. Normal checkpoint writes still need enough room and BankSave cannot certify disk persistence.

Choose **Clear bank** and then **Delete saves?** to clear personal checkpoints of this map ID and version. Check Cancel before testing deletion on a disposable map. A shared team entry can remain visible from a teammate’s bank.

## Coverage

| Component | Capture and restore | Limit |
| --- | --- | --- |
| SC2Mod | Hold units, AI, daylight, mission time, charges, cooldowns and sounds. Preserve known timer pauses, including repeated handles | The engine has no universal pause getter. Independent native systems and unbound callbacks may advance |
| Expanded waits | Recheck a parked invocation's deadline after a hold. Pause the managed real clock and reject obsolete generations | A guarded or restarted fallback has less context than a converted wait |
| Camera | Current target, pitch, yaw and distance. Expanded adds the destination and remaining duration of direct CameraApplyInfo and CameraPan calls | Interpolation restarts from the restored view. Shake, individual lens changes and private camera controllers can differ |
| Music | Keep a per-player music and ambience request, cue, index and default flag. Resume paused channels on return to live play | After loading, tracked music restarts at a cue. No seek exists for a Soundtrack |
| Sounds | Track up to 32 simultaneous direct SoundPlayForPlayer calls. Retire completed handles. Pause live sounds and restart eligible sounds at an estimated offset | Spatial or external sounds have no such cursor. Audio variants and localized clip lengths may differ |
| Subtitles | Keep the latest supported non-blocking TransmissionSendForPlayerSelect caption with positive duration for each viewer | Timed text is approximate. No automatic replay of a completed conversation or its voice |
| Movies | Freeze active slots before yielding. Save the original playing flag separately. Restore known times, named bookmarks, filter sequences and the saved continuation | A named bookmark without an absolute time resumes at the bookmark. A missing player cannot be inferred from time alone |
| Dialogs | Track full-dialog and placement writes. Resolve parent fields after rebuilding. Leave unknown layout to the template | Control IDs are session-local. Missing parents and unobserved values cannot be reconstructed |
| Training | Exclude production from auto-cast probes. Check the requested train row before issuing a simple order | Custom ability data and map AI still require gameplay validation |

The mod keeps separate A and B files. Format 9 remains in use. Audio and transition fields are optional. A different map ID uses different files. Use the same version of Expanded and the mod, and regenerate from the original components. Incompatible scenario frames cannot be inferred from an old schema.

## Playtest

1. Open the solo browser during a timer or movie. Wait 30 seconds. Cancel and check the remaining time and sound.
2. Enter a Cyrillic name. Save twice using the same name. Reopen the list and compare the two times. Restart the client before loading the older one.
3. Save before a hero click, during a button transition and at each movie boundary. Load, change the choice and skip a movie. Check for a single completion and one reward.
4. Save six seconds into a seventeen-second camera move. Check the remaining move, lighting and subtitles. Repeat during a scene without a movie player.
5. Exercise a failed save, a corrupted copy and twenty restores. Confirm that each exit clears the curtain and returns the sound and controls.
6. On four clients, check that typing does not pause other players. Confirm synchronized resume, then retest with one seat missing and inspect the client logs.


Also save at seven seconds before an attack while workers return cargo. Load twice. Check for one wave, a full next interval and no invalid target messages. Repeat with nearly full banks, map lighting changes and a missing hero. Check the gray transition under all races and verify ordinary fades for maps without a known lighting cue.
