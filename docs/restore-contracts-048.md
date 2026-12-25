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

## Following one button through a checkpoint

Consider a menu whose author creates buttons in cells 1 and 3. Empty
cell 2 can contain a stale numeric handle after another build of the
menu. Checking that a button exists does not establish that it belongs
to cell 2.

1. [Recovery](../src/ums_scenario/frontend/recovery/ui_ownership.js) collects typed targets,
   assignment coordinates and possible competing writers. An expression
   such as `NextIndex()` must never be evaluated twice.
2. [Assignment analysis](../src/ums_scenario/analysis/widget_claims.py)
   places a stamp where the creator actually ran. For conditional
   factories this is inside the branch. A trailing `LastCreated()`
   can still refer to a previous control if every condition was false.
3. [Slot selection](../src/ums_scenario/compiler/widget_slots.py)
   resolves the field once. Save, preparation and animation use its
   ownership predicate. A worker borrowing a control uses the same
   coordinates when resuming. A guarded parent also has to match the
   current native owner and generation.
4. [Fixed families](../src/ums_scenario/compiler/dialogs.py) visit
   literal cells separately. The remaining loop writes explicit absence
   and clears only the reference during preparation. It never reads,
   destroys or animates a widget through cell 2. A competing writer
   disqualifies this optimization.
5. [Package checks](../src/ums_scenario/verification) independently
   examine the emitted tokens. Changing a destination, host, coordinate,
   branch stamp or vacancy flag must invalidate the corresponding check.
   An audit of an old archive only covers mechanisms recorded by that
   compiler version.

A stamp protects a surviving instance. Reconstructing a destroyed
instance also requires a verified factory, parent, properties and event
bindings. These are separate capabilities in the report. A field can
gain a stamp and remain Partial.

## Recycled controls and visible predecessors

An author can replace an array cell without deleting the old button.
While the older button is visible, the history writer gives it its own
anchor key. When an observed constructor reuses the number, the
[reset routine](../src/ums_scenario/galaxy/ForgetControl.galaxy) retires
the old aliases. It clears visibility, enabled state and fade curves for
every recipient of group writes, including non-user slots.

The [history reader](../src/ums_scenario/galaxy/DisplacedControls48.galaxy)
checks the forward key before touching a native handle. The following
rules apply to these predecessor slots only.

| Current binding | Saved record | Action |
|---|---|---|
| Retired | Vacant | Leave the slot vacant |
| Retired | Present | Recreate under the verified owner |
| Matches handle, parent and kind | Vacant | Release the owned predecessor |
| Matches handle, parent and kind | Present | Restore its properties |
| Conflicting handle, parent or kind | Either | Report the conflict before replay |

Vacant positions keep their ordinal so later relative anchors resolve to
the same sibling. The history count includes holes. An unobserved external
factory that recycles an ID without retiring aliases remains a risk.
The regression covers an observed reset in the same parent with the same
control kind, a sparse history and a foreign binding.

## Deferred placement

The child can be restored before its anchor. Queue its placement until
the refresh pass has published the parent keys. A per-ID pending count
covers both the first 4096 entries and the overflow table. Reset negates
an outstanding count. A subsequent enqueue preserves the sign, so reusing
a number cannot authorize the retired placement. A failed or superseded
pass still consumes every row and removes the per-ID counter at zero.

[Preparation](../src/ums_scenario/galaxy/PrepareUI.galaxy) skips refresh
after an error. Draining skips writes on failure and precedes readback.
The [package check](../src/ums_scenario/verification/layout.py) compares
the executable prefix to the template, ignoring comments and generated
local declarations. The independent [behavioral test](../src/tests/test-stock-position47.py)
injects errors at preparation, refresh and drain.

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

## Relative control identity

A relative setter records the current parent generation for each affected
player. Retirement invalidates that generation. Sampling the same numeric
ID again cannot prove that the relationship survived. An explicit writer
can establish a new relationship. For a stale binding on a standard child,
capture can also observe detachment or a different registered parent. It
defers ambiguous reuse and template reads without a safe getter. This
requires observed retirement. The generation stays local to the session.

The snapshot stores a logical parent key. A fifth word R on a position
with relative anchor zero requires that key, so losing it cannot turn a
top-left relative position into absolute placement. Earlier four-word
positions remain readable. An old zero-anchor record already missing its
key is ambiguous. Earlier readers may reject the new tagged position.
