//! Borrow the Recovery call records once for each shared UI family pass.
use pyo3::prelude::*;
use ums_galaxy::transfer::shared_factory::{emit, Constructor, Parent};
use ums_galaxy::transfer::shared_routes::{Evidence, Registration, Routes};

pub(super) fn evidence(
    info: &Bound<'_, PyAny>,
    effects: Vec<String>,
    parent: Vec<String>,
) -> PyResult<Evidence> {
    Ok(Evidence {
        raw: info.get_item("create")?.extract::<String>()? == "DialogControlCreate",
        args: info.get_item("arguments")?.extract()?,
        // Recovery JSON produces lists. PyO3's tuple extractor only accepts tuples.
        setters: info
            .get_item("setters")?
            .try_iter()?
            .map(|pair| {
                let pair = pair?;
                Ok((pair.get_item(0)?.extract()?, pair.get_item(1)?.extract()?))
            })
            .collect::<PyResult<_>>()?,
        effects,
        parent,
    })
}

#[pyclass(frozen, module = "_ums_native")]
pub(super) struct SharedRoutes(pub(super) Routes);
#[pymethods]
impl SharedRoutes {
    #[new]
    #[pyo3(signature=(tree, attached=false))]
    fn new(tree: &Bound<'_, PyAny>, attached: bool) -> PyResult<Self> {
        let mut checks = vec![];
        for pair in tree
            .call_method1("get", ("sharedChecks", Vec::<String>::new()))?
            .try_iter()?
        {
            let pair = pair?;
            checks.push((pair.get_item(0)?.extract()?, pair.get_item(1)?.extract()?));
        }
        let used = !checks.is_empty();
        let mut routes = Routes::new(
            tree.call_method1("get", ("sharedStartup",))?.is_truthy()?,
            checks,
        );
        if used {
            for item in tree.get_item("triggers")?.try_iter()? {
                let r = item?;
                routes.add(Registration {
                    owner: r.get_item("owner")?.extract()?,
                    handle: r.get_item("handle")?.extract()?,
                    callback: r.call_method1("get", ("callback",))?.extract()?,
                    name: r.get_item("name")?.extract()?,
                    args: r.get_item("args")?.extract()?,
                });
            }
        }
        if used && attached {
            for item in tree.get_item("sharedComparisons")?.try_iter()? {
                let r = item?;
                routes.compare(
                    r.get_item(0)?.extract()?,
                    (
                        r.get_item(1)?.extract()?,
                        r.get_item(2)?.extract()?,
                        r.get_item(3)?.extract()?,
                        r.get_item(4)?.extract()?,
                    ),
                );
            }
            for item in tree
                .get_item("widgets")?
                .get_item("localClicks")?
                .try_iter()?
            {
                let r = item?;
                routes.alias(
                    r.get_item(0)?.extract()?,
                    r.get_item(1)?.extract()?,
                    r.get_item(2)?.extract()?,
                );
            }
        }
        Ok(Self(routes))
    }
    fn attached(&self, field: &str, uses: Vec<String>) -> Option<(String, String, String)> {
        self.0.attached(field, &uses)
    }
}
#[pyfunction]
fn attached_button(
    path: &str,
    parent: &str,
    first: &str,
    args: Vec<String>,
) -> (String, String, usize) {
    let ctor = Constructor {
        name: "libNtve_gf_CreateDialogItemButton".into(),
        args,
        setters: vec![],
    };
    let recipe = emit(
        path,
        "Control",
        ctor,
        Some(Parent::Attached {
            path: parent,
            first,
        }),
    );
    (recipe.body, recipe.guard, 0)
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(attached_button, module)?)?;
    module.add_class::<SharedRoutes>()
}
