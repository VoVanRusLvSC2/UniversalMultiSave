//! Validate the final linked script before publishing any component.
use crate::components::invalid;
use std::io;
use ums_recovery::analysis::{finish, Analysis};

pub(super) fn verify(
    ast: &mut Analysis<'_>,
    compiled: &finish::Output,
    verify_placements: bool,
    verify_batches: bool,
) -> io::Result<()> {
    // Compare claims with the linked phase bodies that actually ship.
    let rows = compiled
        .review
        .lines()
        .map(String::from)
        .collect::<Vec<_>>();
    let logical = ums_galaxy::transfer::phase_parts::checked(&compiled.code).map_err(invalid)?;
    let words = ums_galaxy::tokens(logical.trim_start_matches('\u{feff}'))
        .map(|t| t.map(|t| t.text).map_err(|e| invalid(e.to_string())))
        .collect::<io::Result<Vec<_>>>()?;
    ums_galaxy::transfer::registry::packed::speed::verify(&words, &rows).map_err(invalid)?;
    ums_galaxy::transfer::provider_clock::verify(&words, &rows).map_err(invalid)?;
    ums_galaxy::transfer::banks::verify(&words, &rows).map_err(invalid)?;
    ums_galaxy::transfer::objectives::verify(&words, &rows).map_err(invalid)?;
    ums_galaxy::events::players::verify(&words, &rows).map_err(invalid)?;
    ums_galaxy::transfer::widget_graph::verify(&words, &rows).map_err(invalid)?;
    ums_galaxy::transfer::private_phase::verify(&words, &rows).map_err(invalid)?;
    ums_galaxy::transfer::region_helpers::effects::verify(&words, &rows).map_err(invalid)?;
    if verify_placements {
        ast.verify_doodad_actions(logical.trim_start_matches('\u{feff}'), &rows)
            .map_err(super::super::failed)?;
    }
    ums_galaxy::frames::panel_children::verify(&words, &rows).map_err(invalid)?;
    ums_galaxy::clicks::helpers::verify(
        &words,
        &rows,
        compiled.locals.values().map(String::as_str),
    )
    .map_err(invalid)?;
    ums_galaxy::transfer::delegated::verify(&words, &rows).map_err(invalid)?;
    ums_galaxy::transfer::seat_windows::verify(&words, &rows).map_err(invalid)?;
    ums_galaxy::transfer::cursor_copies::verify(
        &words,
        &rows,
        compiled.locals.values().map(String::as_str),
    )
    .map_err(invalid)?;
    ums_galaxy::transfer::cleanup::verify(
        &words,
        &rows,
        compiled.locals.values().map(String::as_str),
    )
    .map_err(invalid)?;
    ums_galaxy::transfer::point_actors::verify(
        &words,
        &rows,
        compiled.locals.values().map(String::as_str),
    )
    .map_err(invalid)?;
    ums_galaxy::transfer::films::verify(
        &words,
        &rows,
        compiled.locals.values().map(String::as_str),
    )
    .map_err(invalid)?;
    ums_galaxy::transfer::voices::verify(
        &words,
        &rows,
        compiled.locals.values().map(String::as_str),
    )
    .map_err(invalid)?;
    ums_galaxy::presentation::doodads::fields::verify(
        &words,
        &rows,
        compiled.locals.values().map(String::as_str),
    )
    .map_err(invalid)?;
    ums_galaxy::clicks::packed::verify_active(
        &words,
        &rows,
        compiled.locals.values().map(String::as_str),
    )
    .map_err(invalid)?;
    ums_galaxy::vision::packed::transaction_with_includes(
        &words,
        &rows,
        compiled.locals.values().map(String::as_str),
    )
    .map_err(invalid)?;
    ums_galaxy::transfer::registry::packed::builders::verify_linked(&words, &rows)
        .map_err(invalid)?;
    if verify_batches {
        ums_galaxy::transfer::listeners::packed::verify(&words, &rows, true).map_err(invalid)?;
    }
    ums_galaxy::transfer::listeners::packed::verify_delivery(
        &logical,
        compiled.locals.values().map(String::as_str),
        &rows,
    )
    .map_err(invalid)?;
    Ok(())
}
