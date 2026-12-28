use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::ts::exports::ReExport;

#[derive(Clone, Debug, Default)]
pub(super) struct Input {
    pub entries: Vec<(String, Vec<String>)>,
    pub imports: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Clone, Debug)]
pub(super) struct Def {
    pub name: String,
    pub kind: &'static str,
    pub line: u32,
    pub reason: Option<String>,
    pub warnings: Vec<String>,
    pub mutates: bool,
    pub stdout: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SeamItem {
    pub package: String,
    pub name: String,
    pub kind: &'static str,
    pub at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub bridgeable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

type Exported = BTreeMap<String, (String, Def)>;

/// One public name can come from different definitions in different entry files of a package
/// (for example `exports: { ".": "./a.ts", "./b": "./b.ts" }`). The definition identifies the
/// export, so one definition re-exported under a name twice is still listed once.
type SeamKey = (String, String, String, String, u32);

struct Walk<'a> {
    root: &'a Path,
    input: &'a Input,
    defs: &'a mut dyn FnMut(&str) -> Vec<Def>,
    memo: BTreeMap<String, Exported>,
    visiting: BTreeSet<String>,
}

impl Walk<'_> {
    fn exported(&mut self, file: &str) -> Exported {
        if let Some(found) = self.memo.get(file) {
            return found.clone();
        }
        if !self.visiting.insert(file.to_string()) {
            return Exported::new();
        }
        let mut out = Exported::new();
        for d in (self.defs)(file) {
            out.entry(d.name.clone())
                .or_insert_with(|| (file.to_string(), d));
        }
        let code = super::read_source(&self.root.join(file))
            .map(|(text, _)| crate::ts::script_of(file, &text))
            .unwrap_or_default();
        for r in crate::ts::exports::reexports(file, &code) {
            let (spec, names) = match &r {
                ReExport::All(spec) => (spec, None),
                ReExport::Named(spec, names) => (spec, Some(names)),
            };
            let Some(target) = self
                .input
                .imports
                .get(file)
                .and_then(|m| m.get(spec))
                .cloned()
            else {
                continue;
            };
            let there = self.exported(&target);
            match names {
                None => {
                    for (name, def) in there {
                        if name != "default" {
                            out.entry(name).or_insert(def);
                        }
                    }
                }
                Some(names) => {
                    for (local, public) in names {
                        if let Some(def) = there.get(local) {
                            out.entry(public.clone()).or_insert_with(|| def.clone());
                        }
                    }
                }
            }
        }
        self.visiting.remove(file);
        self.memo.insert(file.to_string(), out.clone());
        out
    }
}

pub(super) fn items(
    root: &Path,
    input: &Input,
    unit_of: &BTreeMap<String, String>,
    defs: &mut dyn FnMut(&str) -> Vec<Def>,
) -> (Vec<SeamItem>, BTreeMap<String, usize>) {
    let mut walk = Walk {
        root,
        input,
        defs,
        memo: BTreeMap::new(),
        visiting: BTreeSet::new(),
    };
    // Count definitions, not barrel aliases. Different definitions can share a source line.
    let mut definitions = BTreeMap::<String, BTreeSet<_>>::new();
    let mut out: BTreeMap<SeamKey, SeamItem> = BTreeMap::new();
    for (package, entries) in &input.entries {
        for entry in entries {
            for (name, (file, def)) in walk.exported(entry) {
                let key = (
                    package.clone(),
                    name.clone(),
                    file.clone(),
                    def.name.clone(),
                    def.line,
                );
                out.entry(key).or_insert_with(|| {
                    let unit = unit_of.get(&file).cloned();
                    if let Some(id) = &unit
                        && def.reason.is_none()
                    {
                        definitions.entry(id.clone()).or_default().insert((
                            file.clone(),
                            def.line,
                            def.name,
                        ));
                    }
                    SeamItem {
                        package: package.clone(),
                        name,
                        kind: def.kind,
                        at: format!("{file}:{}", def.line),
                        unit,
                        bridgeable: def.reason.is_none(),
                        reason: def.reason,
                    }
                });
            }
        }
    }
    let counts = definitions
        .into_iter()
        .map(|(id, defs)| (id, defs.len()))
        .collect();
    (out.into_values().collect(), counts)
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_public_name_from_two_entry_files_lists_both_definitions() {
        let root = crate::app::temp_dir("seam-entries").unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join("package.json"),
            r#"{"name":"multi","exports":{".":"./src/a.ts","./other":"./src/b.ts"}}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("src/a.ts"),
            "export function init(n: number): number { return n }\n",
        )
        .unwrap();
        std::fs::write(
            root.join("src/b.ts"),
            "export function init(n: number): number { return n + 1 }\n",
        )
        .unwrap();
        let report =
            crate::analyze::analyze_scoped(&root, None, &crate::analyze::Scope::default()).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        let items: Vec<_> = report
            .seam
            .iter()
            .filter(|item| item.name == "init")
            .map(|item| (item.at.as_str(), item.bridgeable))
            .collect();
        assert_eq!(
            items,
            [("src/a.ts:1", true), ("src/b.ts:1", true)],
            "{:?}",
            report.seam
        );
        for unit in &report.units {
            assert_eq!(unit.seam, 1, "{unit:?}");
        }
    }
}
