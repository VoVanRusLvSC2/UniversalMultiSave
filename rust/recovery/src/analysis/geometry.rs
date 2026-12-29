//! Match shape constructor sites in the source and final executable worker.
//! Calls in a different component or a shadowed local cannot establish ownership.
use super::{input, invalid, optional, triggers::Startup, Analysis};
use crate::{query::Session, Failure, Scalar};
use std::collections::{BTreeMap, HashSet};
use ums_galaxy::transfer::listeners::{
    circles,
    observation::{EVENT, WRAPPED},
};

type Edits = BTreeMap<usize, (usize, String)>;
impl Analysis<'_> {
    pub fn rectangles(
        &mut self,
        source: &str,
        runtime: &str,
        path: &str,
        occupied: HashSet<usize>,
    ) -> Result<Edits, Failure> {
        let bundle = self
            .frontend
            .bundle("rectangle_sites")
            .map_err(Failure::Query)?;
        let mut session = Session::new(bundle, false);
        let mut query = |text: &str| -> Result<Vec<(usize, usize)>, Failure> {
            let raw = optional(session.query(
                self.cache,
                self.policy,
                "umsRectangleSites",
                &[Scalar::Text(text.into()), Scalar::Text(path.into())],
            )?)?
            .ok_or_else(|| invalid("Missing rectangle site response"))?;
            serde_json::from_str(&raw).map_err(|e| Failure::Query(e.to_string()))
        };
        let script = input(runtime.into());
        let sites = query(&script)?;
        let edits = Edits::new();
        if sites.is_empty()
            || (source != runtime && query(&input(source.into()))?.len() != sites.len())
        {
            return Ok(edits);
        }
        Ok(ums_galaxy::transfer::region_helpers::rectangle_edits(
            &script, runtime, path, sites, occupied,
        ))
    }

    pub fn circles(
        &mut self,
        source: &str,
        runtime: &str,
        clocks: Vec<String>,
        mut inputs: circles::Inputs,
    ) -> Result<Option<circles::Changes>, Failure> {
        if !circles::eligible(source, runtime) {
            return Ok(None);
        }
        let startup = self.startup(
            source.to_owned(),
            Startup {
                clocks,
                dynamic_circles: true,
                ..Default::default()
            },
        )?;
        let plans = startup["triggers"]
            .as_object()
            .ok_or_else(|| invalid("Missing circle ownership facts"))?;
        if plans.is_empty() {
            return Ok(None);
        }
        for (key, row) in plans {
            let callback = row[0]
                .as_str()
                .ok_or_else(|| invalid("Missing circle callback"))?;
            let records = serde_json::from_value(row[1].clone())
                .map_err(|e| Failure::Query(e.to_string()))?;
            inputs
                .plans
                .insert(key.clone(), (callback.to_string(), records));
        }
        let calls = self.calls(
            runtime.to_owned(),
            vec![EVENT.into(), WRAPPED.into()],
            false,
        )?;
        let Some(sites) = calls.as_array() else {
            return Ok(None);
        };
        if sites.is_empty() {
            return Ok(None);
        }
        for site in sites {
            let start = site[0]
                .as_u64()
                .and_then(|v| usize::try_from(v).ok())
                .ok_or_else(|| invalid("Bad circle site"))?;
            if !inputs.calls.insert(start) {
                return Ok(None);
            }
        }
        inputs
            .instrument(runtime, |text, key, callback| {
                match self.worker.analyze(
                    self.cache,
                    self.policy,
                    "umsCircleOwner",
                    &[
                        Scalar::Text(input(text.to_string())),
                        Scalar::Text(key.into()),
                        Scalar::Text(callback.into()),
                    ],
                ) {
                    Ok(Scalar::Boolean(ok)) => Ok(ok),
                    Ok(_) => Err("Invalid circle ownership result".into()),
                    Err(e) => Err(format!("{e:?}")),
                }
            })
            .map_err(Failure::Query)
    }
}
