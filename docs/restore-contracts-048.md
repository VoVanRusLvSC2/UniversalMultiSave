# How to review a checkpoint change

A field can keep the same name and type while its target changes. For
example, a click handler hides one button and places a new button in a
different array cell. Two buttons may still be visible even though only
one is reachable by that cell. Saving just the array value loses the other
button. A correct restore must also preserve which click the scenario accepts.

## Trace through the implementation

| Stage | Responsibility | Start here |
|---|---|---|
| Source | Identify constructors, ownership, indexing, escapes and replacement sites | [Recovery UI analysis](../src/ums_scenario/frontend/recovery/ui_ownership.js) |
| Selection | Choose one strategy per field. Exclude specialized routes before selecting a generic owner | [Live owners](../src/ums_scenario/compiler/live_owners.py) |
| Placement | Match every writer after expansion. Preserve evaluation order and original indices | [Executable handoffs](../src/ums_scenario/compiler/displaced.py) |
| Persistence | Save presence separately from value. Validate owner and kind before mutation. Recreate with fresh handles | [Button history](../src/ums_scenario/galaxy/DisplacedControls48.galaxy) |
| Integration | Include the same mechanism in preflight, capture, preparation and final checks | [Field emission](../src/ums_scenario/field_emit.py) |
| Evidence | Compare actual assignments and phase arguments against reported routes | [Packed audit](../src/ums_scenario/verification/displaced.py) |
| Regression | Test a second seat, a future replacement, fresh IDs and a damaged record | [Executable example](../src/tests/test-displaced48.py) |

The observer may already wrap the producer when expansion moves it into a
worker. Match that call on the executable tree. Keep the original tree as
the authority for ownership. Never use a report string or fixture name to
select this strategy. A missing executable writer invalidates the entire
family. Updating the matcher requires a negative test with the same button
name but a different index or parent.

## Next subsystem reviews after UI

Apply the same separation of ownership, storage, reconstruction and evidence.
These are acceptance tests still needed, including on fresh sessions.

| Subsystem | First comparison after load | Next action to verify |
|---|---|---|
| Dialogs and timer windows | Parent generation, per-seat flags, children, binding and background | Reopen, select the next option and receive exactly one click |
| Regions and revealers | Placed identity or construction recipe, offsets, owner and explored area | Move a unit across the boundary and verify one event and correct vision |
| Triggers and clocks | Listener target, parent frame, deadline and cancellation generation | Advance past the deadline and check for a single reward |
| Objectives and markers | Progress, target, audience and remaining lifetime | Complete the objective again and remove the marker |
| Actors, sounds and scenes | Host, playback state, cursor accuracy and pending completion callback | Finish or skip and verify the next story action |
| External references and data | Separate session-owned state from persistent external data and fresh handles | Reopen with a changed external value and check the documented ownership rule |

For every case compare uninterrupted play with save, mutate, load and
repeat. Exercise both directions including a previously empty slot.
Preserve separate evidence for static analysis, packed script checks,
simulation, editor compilation and actual play. Report comparisons must
use one compiler revision for the candidate set. A changed assignment
count needs review even when the field inventory is unchanged.
