//! Pair the same Recovery session with the native event compiler. Query
//! failures stay distinct from a negative eligibility result.
use super::{input, invalid, Analysis};
use crate::{Failure, Scalar};
use std::collections::HashSet;
use ums_galaxy::{
    events::{self, clocks, EditedScripts, Output},
    recovery::Error,
};

impl Analysis<'_> {
    pub fn bind_events(
        &mut self,
        source: &str,
        actions: Vec<String>,
    ) -> Result<(Output, EditedScripts), Failure> {
        let mut snippets = Vec::with_capacity(actions.len());
        let mut active = false;
        for text in actions {
            let sites = self.binding_sites(&text, true)?;
            active |= !sites.is_empty();
            snippets.push((text, sites));
        }
        let sites = if active {
            self.binding_sites(source, false)?
        } else {
            vec![]
        };
        events::bindings(source, &sites, &snippets).map_err(Failure::Query)
    }

    pub fn bind_clocks(
        &mut self,
        source: &str,
        tree: &clocks::Tree,
        editor: clocks::Editor,
        entry: Option<String>,
    ) -> Result<clocks::Plan, Failure> {
        let startup: Option<HashSet<String>> = if let Some(name) = entry {
            let text = self
                .request(
                    "umsStartupChain",
                    &[Scalar::Text(input(source.into())), Scalar::Text(name)],
                )?
                .ok_or_else(|| invalid("Missing startup chain"))?;
            Some(serde_json::from_str(&text).map_err(|e| Failure::Query(e.to_string()))?)
        } else {
            None
        };
        clocks::plan(
            source,
            tree,
            editor,
            startup.as_ref(),
            |body, target, method| self.periodic_site(body, target, method),
        )
        .map_err(|error| match error {
            Error::Host(e) => e,
            Error::Invalid(s) => Failure::Query(s),
        })
    }
}
