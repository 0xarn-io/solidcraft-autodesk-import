//! What a design shows and hides (docs/fusion/FORMAT.md "Light bulbs").

use super::*;

/// The sketches and the construction items of a component: the objects of its folders for them.
const SKETCHES: &str = "5275CBA4";
const CONSTRUCTION: &str = "A8635B5F";

/// Behind the references to `held` that the list `id` starts with, and `skip` bytes: whether its
/// folder is shown.
fn folder(design: &Design, id: u64, held: &[&str], skip: usize) -> Option<(Vec<u64>, bool)> {
    let d = design.bytes(id);
    let ids: BTreeSet<u64> = design.refs(id).into_iter().filter(|r| held.contains(&design.group(*r))).collect();
    let (_, p) = *structure::references_at(d, &ids, design.version).first()?;
    let mut c = Cursor { d, p };
    let mut own = Vec::new();
    loop {
        let at = c.p;
        match design.reference(&mut c).and_then(Ref::id).filter(|r| ids.contains(r)) {
            Some(r) => own.push(r),
            None => {
                c.p = at;
                break;
            }
        }
    }
    c.take(skip)?;
    let shown = c.u8()?;
    // what follows is a reference
    (shown < 2 && *d.get(c.p)? == 1).then_some((own, shown == 1))
}

/// Whether the light bulb of the sketch `id` is on.
fn sketch(design: &Design, id: u64) -> Option<bool> {
    let d = design.bytes(id);
    let lists: BTreeSet<u64> = design.refs_of(id, SKETCHES).into_iter().collect();
    let (_, p) = *structure::references_at(d, &lists, design.version).first()?;
    // in front of the list: its number, a byte, the bulb
    let [zero, shown] = d[p.checked_sub(2)?..p] else { return None };
    (zero == 0 && shown < 2).then_some(shown == 1)
}

/// The bodies, solid or mesh, of a component; what hides occurrences, by the component, and one
/// that is hidden.
const BODIES: &str = "CD57BC48";
const MESH: &str = "EA90DA22";
const HIDES: &str = "F9CB8717";
const HIDDEN: &str = "2BB3BB69";
const OCCURRENCE: &str = "CE2913AA";

/// The bodies whose component has its folder of bodies hidden.
pub(super) fn closed(design: &Design) -> BTreeSet<u64> {
    let lists = design.of(BODIES).into_iter().filter_map(|l| folder(design, l, &[BODY, MESH], 0));
    lists.filter(|l| !l.1).flat_map(|l| l.0).collect()
}

/// Whether the body object `d` says that its light bulb is off: the byte in front of four f64 -1,
/// behind a 1.
fn off(d: &[u8]) -> bool {
    let mark = [-1.0f64; 4].map(f64::to_le_bytes).concat();
    d.windows(mark.len()).position(|w| w == mark).is_some_and(|p| p >= 2 && d[p - 2..p] == [1, 0])
}

/// What the design in the archive `data` hides: its solid bodies by their objects, and its
/// occurrences, each by the occurrences from the root component down to it. With them what each
/// solid body is called.
#[allow(clippy::type_complexity)]
pub fn hidden(data: &[u8]) -> (BTreeSet<u64>, Vec<Vec<u64>>, BTreeMap<u64, called::Called>) {
    let read = || {
        let (_, meta, bulk) = structure::streams(data).ok()?;
        let meta = structure::meta(&meta).ok()?;
        let design = Design::new(&meta, &bulk).ok()?;
        let mut bodies = closed(&design);
        bodies.extend(design.of(BODY).into_iter().filter(|b| off(design.bytes(*b))));
        let occurrences: BTreeSet<u64> = design.of(OCCURRENCE).into_iter().collect();
        let listed = design.of(HIDES).into_iter().flat_map(|l| design.refs_of(l, HIDDEN));
        let path = |h: u64| structure::references_at(design.bytes(h), &occurrences, design.version).into_iter().map(|r| r.0).collect::<Vec<u64>>();
        let paths = listed.map(path).filter(|p| !p.is_empty()).collect();
        let names = design.of(BODY).into_iter().filter_map(|b| Some((b, called::body(&design, b)?))).collect();
        Some((bodies, paths, names))
    };
    read().unwrap_or_default()
}

/// What `document` hides, counted for the report; `missed`: the hidden bodies that were not found in it.
pub fn counted(document: &Value, missed: &Value) -> Value {
    let n = |key: &str| document["visibility"][key].as_array().map_or(0, Vec::len);
    json!({ "bodies": n("hidden_bodies"), "occurrences": n("hidden_occurrences"), "sketches": n("hidden_sketches"), "construction": n("hidden_origin"), "missed": missed.as_u64().unwrap_or(0) })
}

/// The report items of what [`counted`] returned: severity, title, subject, message, code.
pub fn items(about: &Value) -> Vec<(&'static str, &'static str, String, String, &'static str)> {
    let mut out = Vec::new();
    let said = |key: &str, one: &str, many: &str| match about[key].as_u64().unwrap_or(0) {
        0 => None,
        n => Some(format!("{n} {}", if n == 1 { one } else { many })),
    };
    let all: Vec<String> = [("bodies", "body", "bodies"), ("occurrences", "component", "components"), ("sketches", "sketch", "sketches"), ("construction", "construction item", "construction items")].iter().filter_map(|k| said(k.0, k.1, k.2)).collect();
    if !all.is_empty() {
        out.push(("info", "Hidden, as in Fusion", all.join(", "), "These are in the design and not shown: the eye in the Browser shows them".to_string(), "hidden"));
    }
    if let Some(n) = said("missed", "body", "bodies") {
        out.push(("degraded", "Hidden in Fusion, shown here", n, "These are not found among the bodies of the design by their place and volume".to_string(), "hidden-shown"));
    }
    out
}

/// The name the user gave the sketch `id`, behind the folder it is in.
pub(super) fn sketch_name(design: &Design, id: u64) -> Option<String> {
    let lists: BTreeSet<u64> = design.refs_of(id, SKETCHES).into_iter().collect();
    let (_, p) = *structure::references_at(design.bytes(id), &lists, design.version).first()?;
    let mut c = Cursor { d: design.bytes(id), p };
    design.reference(&mut c)?;
    c.s16().filter(|n| !n.trim().is_empty() && !n.chars().any(char::is_control))
}

/// The objects of the sketches and construction items of the design with whether each is shown.
pub(super) fn bulbs(design: &Design) -> HashMap<u64, bool> {
    let items = [ORIGIN_PLANE, axes::AXIS_LINE, points::POINT_PLACE];
    let mut out = HashMap::new();
    for list in design.of(SKETCHES) {
        let (own, open) = folder(design, list, &[SKETCH], 4).unwrap_or((design.refs_of(list, SKETCH), true));
        out.extend(own.into_iter().filter_map(|s| Some((s, sketch(design, s)? && open))));
    }
    for list in design.of(CONSTRUCTION) {
        let (own, open) = folder(design, list, &items, 16).unwrap_or((items.iter().flat_map(|i| design.refs_of(list, i)).collect(), true));
        out.extend(own.into_iter().filter_map(|i| Some((i, given(design, i)?.1? && open))));
    }
    out
}

/// A sketch or construction item of a history whose light bulb SolidCraft would have the other way.
#[derive(Debug, Clone, PartialEq)]
pub struct Bulb {
    /// Its feature.
    pub name: String,
    pub shown: bool,
}

/// The features of `features` that show what the timeline's object it was written for shows.
/// `made`: by an object of the timeline the names of the features written for it.
pub(super) fn read(design: &Design, made: &HashMap<u64, Vec<String>>, features: &[Feature]) -> Vec<Bulb> {
    let bulbs = bulbs(design);
    let mut out = Vec::new();
    for (&object, names) in made {
        let of: &[&str] = match design.group(object) {
            SKETCH_FEATURE => &[SKETCH],
            SKETCH => &[],
            planes::WORK_PLANE => &[ORIGIN_PLANE],
            axes::WORK_AXIS => &[axes::AXIS_LINE],
            points::WORK_POINT => &[points::POINT_PLACE],
            _ => continue,
        };
        let told = match of {
            [] => bulbs.get(&object),
            _ => design.refs(object).iter().filter(|r| of.contains(&design.group(**r))).find_map(|r| bulbs.get(r)),
        };
        let Some(&shown) = told else { continue };
        let seen = |n: &&String| features.iter().any(|f| f.name() == n.as_str() && matches!(f, Feature::Sketch { .. } | Feature::Plane { .. } | Feature::Axis { .. } | Feature::Point { .. }));
        out.extend(names.iter().filter(seen).map(|name| Bulb { name: name.clone(), shown }));
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Every sketch id `v` names.
fn used(v: &Value, out: &mut BTreeSet<u64>) {
    match v {
        Value::Object(o) => {
            for (key, v) in o {
                match v {
                    Value::Number(n) if key.contains("sketch") => out.extend(n.as_u64()),
                    Value::Array(a) if key.contains("sketch") => {
                        out.extend(a.iter().filter_map(Value::as_u64));
                        used(v, out);
                    }
                    _ => used(v, out),
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|v| used(v, out)),
        _ => {}
    }
}

/// Says in `document` which of the features `written` of histories one behind the other (`each`: its
/// bulbs and how many features it has) are shown otherwise than SolidCraft does: it hides a sketch a
/// feature uses and shows everything else.
pub(crate) fn write<'a>(document: &mut Value, each: impl IntoIterator<Item = (&'a [Bulb], usize)>, written: &[Value]) {
    let mut using = BTreeSet::new();
    written.iter().filter(|f| f["type"] != "sketch").for_each(|f| used(f, &mut using));
    let (mut hidden, mut shown, mut items, mut start) = (Vec::new(), Vec::new(), Vec::new(), 0);
    for (bulbs, count) in each {
        let own = written.get(start..start + count).unwrap_or_default();
        start += count;
        for b in bulbs {
            let Some(f) = own.iter().find(|f| f["name"] == b.name.as_str()) else { continue };
            if f["type"] == "sketch" {
                let Some(id) = f["id"].as_u64() else { continue };
                match (b.shown, using.contains(&id)) {
                    (true, true) => shown.push(id),
                    (false, false) => hidden.push(id),
                    _ => {}
                }
            // these are hidden by name, wherever they are
            } else if !b.shown && written.iter().filter(|f| f["name"] == b.name.as_str() && f["type"] != "sketch").count() == 1 {
                items.push(json!(b.name));
            }
        }
    }
    for (key, list) in [("hidden_sketches", json!(hidden)), ("shown_sketches", json!(shown)), ("hidden_origin", Value::Array(items))] {
        add(document, key, list);
    }
}

/// What SolidCraft puts behind the name of a body of `component` in each placement of it in
/// `document`: nothing in the first one listed, whose parents are the first ones too, and the way
/// down in the others.
fn placements(document: &Value, component: u64) -> Vec<String> {
    let occurrences: Vec<(u64, u64, &str)> = document["occurrences"].as_array().into_iter().flatten().filter_map(|o| Some((o["component"].as_u64()?, o["parent"].as_u64()?, o["name"].as_str()?))).collect();
    // each way down from the design, as the places of its occurrences in the list
    fn ways(all: &[(u64, u64, &str)], component: u64, depth: usize) -> Vec<Vec<usize>> {
        let mut out = Vec::new();
        for (k, o) in all.iter().enumerate().filter(|(_, o)| o.0 == component && depth < 64) {
            let above = if o.1 == 0 { vec![Vec::new()] } else { ways(all, o.1, depth + 1) };
            out.extend(above.into_iter().map(|w| w.into_iter().chain([k]).collect()));
        }
        out
    }
    let all = ways(&occurrences, component, 0);
    let first = all.iter().min_by(|a, b| a.iter().rev().cmp(b.iter().rev())).cloned();
    all.iter().map(|w| if Some(w) == first.as_ref() { String::new() } else { format!(" ({})", w.iter().map(|k| occurrences[*k].2).collect::<Vec<_>>().join("/")) }).collect()
}

/// Hides the bodies `named` of `component` in every placement: SolidCraft hides them one by one.
pub(crate) fn hide(document: &mut Value, component: u64, named: &[&str]) {
    let all = placements(document, component);
    let bodies: Vec<String> = named.iter().flat_map(|n| all.iter().map(move |p| format!("{n}{p}"))).collect();
    add(document, "hidden_bodies", json!(bodies));
}

/// Adds `list` to the list `key` of what `document` hides or shows.
pub(crate) fn add(document: &mut Value, key: &str, list: Value) {
    let Value::Array(mut list) = list else { return };
    if list.is_empty() {
        return;
    }
    if !document["visibility"].is_object() {
        document["visibility"] = json!({});
    }
    match document["visibility"][key].as_array_mut() {
        Some(there) => there.append(&mut list),
        None => document["visibility"][key] = Value::Array(list),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!("{}/../../tests/fixtures/fusion/views/{name}.f3d", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn a_design_hides_what_its_file_hides() {
        // the root's folder of bodies is off, a body of the component too, and one of its placements
        let (bodies, paths, _) = hidden(&fixture("bodies"));
        assert_eq!((bodies.len(), paths.iter().map(Vec::len).collect::<Vec<_>>()), (4, vec![1]));
        let written = crate::import::read(&fixture("bodies"), "x").unwrap().write();
        let occurrences = written.json["visibility"]["hidden_occurrences"].as_array().unwrap();
        assert_eq!((occurrences.len(), occurrences[0].as_array().unwrap().len()), (1, 2));
        // one two levels down
        let written = crate::import::read(&fixture("items"), "x").unwrap().write();
        let named = |id: &Value| written.json["occurrences"].as_array().unwrap().iter().find(|o| o["id"] == *id).unwrap()["name"].clone();
        let path: Vec<Value> = written.json["visibility"]["hidden_occurrences"][0].as_array().unwrap().iter().skip(1).map(named).collect();
        assert_eq!(path, ["Uno:1", "Dos:1"]);
        assert_eq!(hidden(b"no archive"), Default::default());
        // a body is hidden by its name in each placement; the plain one is of the first in the list
        let o = |component: u64, parent: u64, name: &str| json!({"component": component, "parent": parent, "name": name});
        let mut d = json!({"occurrences": [o(5, 0, "T:1"), o(7, 6, "D:1"), o(6, 5, "U:2"), o(7, 5, "D:9"), o(6, 5, "U:1")]});
        hide(&mut d, 7, &["B"]);
        assert_eq!(d["visibility"]["hidden_bodies"], json!(["B", "B (T:1/U:1/D:1)", "B (T:1/D:9)"]));
    }

    #[test]
    fn sketches_and_construction_items_keep_their_light_bulbs() {
        // the folder of sketches and that of the construction items are off
        let read = crate::import::read(&fixture("items"), "x").unwrap();
        let h = read.history[&0].as_ref().unwrap();
        assert!(h.bulbs.len() > 3 && h.bulbs.iter().all(|b| !b.shown), "{:?}", h.bulbs);
        // SolidCraft hides a sketch a feature uses and shows any other
        let bulb = |name: &str, shown| Bulb { name: name.into(), shown };
        let features = [json!({"id": 1, "type": "sketch", "name": "a"}), json!({"id": 2, "type": "extrude", "name": "b", "sketch": 1}), json!({"id": 3, "type": "sketch", "name": "c"}), json!({"id": 4, "type": "plane", "name": "p"}), json!({"id": 5, "type": "axis", "name": "q"})];
        let said = |bulbs: &[Bulb]| {
            let mut d = json!({});
            write(&mut d, [(bulbs, 5)], &features);
            d
        };
        assert_eq!(said(&[bulb("a", false), bulb("c", true), bulb("p", true)]), json!({}));
        assert_eq!(said(&[bulb("a", true), bulb("c", false), bulb("p", false)]), json!({"visibility": {"shown_sketches": [1], "hidden_sketches": [3], "hidden_origin": ["p"]}}));
        assert_eq!(items(&counted(&said(&[bulb("c", false), bulb("p", false)]), &json!(1))).iter().map(|i| (i.2.as_str(), i.4)).collect::<Vec<_>>(), [("1 sketch, 1 construction item", "hidden"), ("1 body", "hidden-shown")]);
    }
}
