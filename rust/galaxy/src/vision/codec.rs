//! A single ordered inventory owns the UMS12 sparse reference keys, capacity
//! checks and live readback. A missing slot is distinct from a retired handle.
use crate::templates::{render, sections};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;

pub type Axes = Vec<(String, usize)>;
pub type Entry = (String, Axes, usize);

#[derive(Debug, PartialEq, Eq, Clone, Default)]
pub enum Rule {
    #[default]
    Dynamic,
    Owned,
    Empty,
    Entire,
    Placed(Vec<usize>),
    Adopted {
        recipe: usize,
        id: i32,
    },
}

impl Rule {
    pub fn from_codes(codes: Vec<usize>) -> Result<Self, String> {
        match codes.as_slice() {
            [0] => Ok(Self::Empty),
            [1] => Ok(Self::Entire),
            [first, ..]
                if *first >= 4 && codes.len() <= 32 && codes.windows(2).all(|a| a[0] < a[1]) =>
            {
                Ok(Self::Placed(codes))
            }
            _ => Err("Invalid vision source recipe".into()),
        }
    }

    fn reject(&self, value: &str) -> String {
        match self {
            Self::Dynamic => format!("{value}<4"),
            Self::Adopted { recipe, .. } => format!("{value}!={recipe}"),
            Self::Owned => format!("{value}<1"),
            Self::Empty => format!("{value}!=0"),
            Self::Entire => format!("{value}!=1"),
            Self::Placed(ids) if ids.len() == 1 => format!("{value}!={}", ids[0]),
            Self::Placed(ids) => format!(
                "({})",
                ids.iter()
                    .map(|n| format!("{value}!={n}"))
                    .collect::<Vec<_>>()
                    .join(" && ")
            ),
        }
    }
}

pub type Recipes = HashMap<String, Rule>;

pub fn capacity(axes: &Axes) -> Option<usize> {
    axes.iter()
        .try_fold(1usize, |n, (_, extent)| n.checked_mul(*extent))
        .filter(|&n| (1..=i32::MAX as usize).contains(&n))
}

struct Cell<'a> {
    path: &'a str,
    axes: &'a Axes,
    strict: bool,
    rule: &'a Rule,
    ordinal: usize,
    size: usize,
    prefix: String,
    witness: String,
}

impl<'a> Cell<'a> {
    fn new(
        index: usize,
        (path, axes, sites): &'a Entry,
        recipes: &'a Recipes,
    ) -> Result<Self, String> {
        let size = capacity(axes).ok_or_else(|| format!("Invalid vision grid size for {path}"))?;
        let linear = axes
            .iter()
            .fold("0".to_string(), |acc, (v, n)| format!("({acc}*{n}+{v})"));
        Ok(Self {
            path,
            axes,
            strict: *sites != 0,
            rule: recipes.get(path).unwrap_or(&Rule::Dynamic),
            ordinal: index,
            size,
            prefix: format!("\"SightRef{index}_\""),
            witness: format!("umsr50Retired{index}[{linear}]"),
        })
    }

    fn wrap(&self, body: &str) -> String {
        let mut lines = String::new();
        for (v, n) in self.axes {
            writeln!(lines, "    {v}=0; while ({v}<{n}) {{").unwrap();
        }
        lines.push_str(body);
        for (v, _) in self.axes.iter().rev() {
            write!(lines, "\n    {v}+=1; }}").unwrap();
        }
        lines
    }

    // Ordinary grids are indexed by script data. A provider explicitly
    // publishing by player needs the mapped seat on both write and readback.
    fn adopted(&self, recipe: usize, id: i32) -> Result<[String; 4], String> {
        if !self.strict
            || recipe < 4
            || id < 1
            || self.size > 16
            || !matches!(self.axes.as_slice(), [(name, _)] if name == "i0")
            || !self.path.ends_with("[i0]")
        {
            return Err(format!("Invalid provider vision binding {}", self.path));
        }
        let parts = sections(galaxy!("VisionProvider50"));
        let expand = |key: &str| {
            render(
                parts[key],
                &[
                    ("field", self.path),
                    ("prefix", &self.prefix),
                    ("size", &self.size.to_string()),
                    ("recipe", &recipe.to_string()),
                    ("area", &id.to_string()),
                ],
            )
        };
        Ok([
            expand("save"),
            expand("load"),
            expand("check"),
            expand("verify"),
        ])
    }

    fn emit(&self, parts: &HashMap<&str, &str>) -> (String, String, String) {
        let path = self.path;
        let prefix = &self.prefix;
        let mut reset = format!("    {path}=null;");
        if self.rule == &Rule::Empty {
            let capture = self.wrap(&render(galaxy!("VisionEmpty50"), &[("field", path)]));
            return (
                format!("    n=0;\n{capture}\n    UMS_SaveInt({prefix},0);"),
                format!("    n=0;\n{}", self.wrap(&reset)),
                render(galaxy!("VisionEmptyCheck50"), &[("key", prefix)]),
            );
        }
        let guard = match self.rule {
            Rule::Entire => render(galaxy!("VisionEntire50"), &[("field", path)]),
            Rule::Owned => {
                write!(reset, "\n    {}=null;", self.witness).unwrap();
                render(
                    galaxy!("VisionOwned50"),
                    &[("field", path), ("witness", &self.witness)],
                )
            }
            Rule::Placed(_) => {
                write!(reset, "\n    {}=null;", self.witness).unwrap();
                render(
                    galaxy!("VisionRetired50"),
                    &[
                        ("field", path),
                        ("witness", &self.witness),
                        ("reject", &self.rule.reject("umsr47Recipe[slot]")),
                    ],
                )
            }
            _ if self.strict => render(galaxy!("VisionRequired50"), &[("field", path)]),
            _ => String::new(),
        };
        let check = if self.strict {
            let expr = "UMS_LoadInt(\"Sight47_\"+IntToString(slot))";
            galaxy!("VisionPlacedCheck50").replace(&format!("{expr}<4"), &self.rule.reject(expr))
        } else {
            String::new()
        };
        let mut save_axes = String::new();
        let mut load_axes = String::new();
        let mut check_axes = String::new();
        for (v, n) in self.axes {
            write!(save_axes, "\n            UMS_SaveInt(key+\"{v}\",{v});").unwrap();
            let width = n.to_string();
            for (dest, part) in [(&mut load_axes, "loadAxis"), (&mut check_axes, "checkAxis")] {
                dest.push('\n');
                dest.push_str(&render(parts[part], &[("var", v), ("extent", &width)]));
            }
        }
        let expand = |key: &str, mut guard: String, axes: &str| {
            if !guard.is_empty() {
                guard.insert(0, '\n');
            }
            render(
                parts[key],
                &[
                    ("path", path),
                    ("prefix", prefix),
                    ("size", &self.size.to_string()),
                    ("axes", axes),
                    ("guard", &guard),
                ],
            )
        };
        let capture = self.wrap(&expand("write", guard, &save_axes));
        let load = expand("load", String::new(), &load_axes);
        (
            format!("    n=0;\n{capture}\n    UMS_SaveInt({prefix},n);"),
            format!("    n=0;\n{}\n{load}", self.wrap(&reset)),
            expand("check", check, &check_axes),
        )
    }

    fn readback(&self) -> String {
        let mut placed = if self.rule == &Rule::Owned {
            galaxy!("VisionOwnedReadback50").trim().to_owned()
        } else if self.strict {
            galaxy!("VisionPlaced50")
                .trim()
                .replace("recipe<4", &self.rule.reject("recipe"))
        } else {
            String::new()
        };
        if self.rule == &Rule::Entire {
            // The engine can issue a different handle for the entire map.
            placed = placed.replace(
                "umsr47Area[slot]!=UMSR47_Placed(recipe)",
                "umsr47Area[slot]==null",
            );
        }
        let begin = self
            .axes
            .iter()
            .map(|(v, n)| format!("{v}=0; while ({v}<{n}) {{"))
            .collect::<Vec<_>>()
            .join(" ");
        let end = self
            .axes
            .iter()
            .rev()
            .map(|(v, _)| format!("{v}+=1; }}"))
            .collect::<Vec<_>>()
            .join(" ");
        let indices = self
            .axes
            .iter()
            .map(|(v, _)| format!(" || UMS_LoadInt(key+\"{v}\")!={v}"))
            .collect::<String>();
        render(
            galaxy!("VisionAlias50"),
            &[
                ("field", self.path),
                ("ordinal", &self.ordinal.to_string()),
                ("begin", &begin),
                ("end", &end),
                ("indices", &indices),
                ("placed", &placed),
            ],
        )
    }
}

#[derive(Default)]
pub struct Codec {
    pub capture: String,
    pub load: String,
    pub validate: String,
    pub readback: String,
    pub release: String,
}

impl Codec {
    pub fn build(entries: &[Entry], recipes: &Recipes) -> Result<Self, String> {
        let parts = sections(galaxy!("VisionGrid50"));
        let (mut capture, mut load, mut check, mut verify) = (vec![], vec![], vec![], vec![]);
        let mut arrays = vec![];
        let mut retired = vec![];
        let mut vars = BTreeSet::new();
        for (i, entry) in entries.iter().enumerate() {
            let cell = Cell::new(i, entry, recipes)?;
            if let Rule::Adopted { recipe, id } = cell.rule {
                let [save, restore, validate, readback] = cell.adopted(*recipe, *id)?;
                capture.push(save);
                load.push(restore);
                check.push(validate);
                verify.push(readback);
                continue;
            }
            let (save, restore, validate) = cell.emit(&parts);
            capture.push(save);
            load.push(restore);
            check.push(validate);
            verify.push(cell.readback());
            if matches!(cell.rule, Rule::Placed(_) | Rule::Owned) {
                arrays.push(format!("revealer[{}] umsr50Retired{i};", cell.size));
                vars.extend(cell.axes.iter().map(|(v, _)| v));
                retired.push(cell.wrap(&format!(
                    "    if ({}==h) {{ {}=h; }}",
                    cell.path, cell.witness
                )));
            }
        }
        let release = if retired.is_empty() {
            String::new()
        } else {
            let locals = vars
                .iter()
                .map(|v| format!("    int {v};"))
                .collect::<Vec<_>>()
                .join("\n");
            render(
                galaxy!("VisionRelease50"),
                &[
                    ("locals", &locals),
                    ("arrays", &arrays.join("\n")),
                    ("cells", &retired.join("\n")),
                ],
            )
        };
        Ok(Self {
            capture: capture.join("\n"),
            load: load.join("\n"),
            validate: check.join("\n"),
            readback: verify.join("\n"),
            release,
        })
    }
}

pub fn describe(entries: &[Entry], recipes: &Recipes) -> Vec<String> {
    let mut report = vec![];
    for (i, (path, axes, sites)) in entries.iter().enumerate() {
        match recipes.get(path) {
            Some(Rule::Adopted { recipe, id }) => {
                report.push(format!("VisionProvider50\t{path}\t{recipe}\t{id}"))
            }
            Some(Rule::Empty) => report.push(format!("VisionEmpty50\t{path}")),
            Some(Rule::Owned) => report.push(format!("VisionOwned50\t{path}")),
            Some(Rule::Entire) => report.push(format!("VisionEntire50\t{path}")),
            Some(Rule::Placed(options)) => report.push(format!(
                "VisionRetired50\t{path}\t{}",
                options
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            )),
            _ => {}
        }
        let widths = if axes.is_empty() {
            "-".into()
        } else {
            axes.iter()
                .map(|(_, n)| n.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        report.push(format!("VisionGrid50\t{path}\t{i}\t{widths}\t{sites}"));
    }
    if !entries.is_empty() {
        report.push("Estimated\tVisibility.Exploration\tPlayer fog\tEmitter identity is checked separately from terrain exploration.".into());
    }
    report
}
