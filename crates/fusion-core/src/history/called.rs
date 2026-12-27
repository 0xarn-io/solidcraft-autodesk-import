//! The names of bodies (docs/fusion/FORMAT.md "Names of bodies and sketches",
//! docs/fusion/MAPPING.md "Names of bodies").

use super::*;

/// The box of a body, the last its object refers to in front of its name.
const BOX: &str = "702B9CD2";

/// The name the user gave the body `id`.
fn given(design: &Design, id: u64) -> Option<String> {
    let boxes = design.refs_of(id, BOX).into_iter().collect();
    let (_, p) = *structure::references_at(design.bytes(id), &boxes, design.version).last()?;
    let mut c = Cursor { d: design.bytes(id), p };
    design.reference(&mut c)?;
    c.s16().filter(|n| !n.trim().is_empty() && !n.chars().any(char::is_control))
}

/// The number the body object `d` has in its component: Fusion shows one without a name by it.
fn nth(d: &[u8]) -> Option<u32> {
    let mark = [-1.0f64; 4].map(f64::to_le_bytes).concat();
    let p = d.windows(mark.len()).position(|w| w == mark)?;
    let own = d.get(p.checked_sub(15)?..p - 7)?;
    let n = u32::from_le_bytes(own[..4].try_into().ok()?);
    (own[4..] == [1, 0, 0, 0] && (1..1_000_000).contains(&n)).then_some(n)
}

/// What a body is called in Fusion.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Called {
    pub name: String,
    /// The user gave the name; else it is `Body` with its number.
    pub given: bool,
}

/// What the body `id` is called; none: neither its name nor its number is read.
pub(super) fn body(design: &Design, id: u64) -> Option<Called> {
    let own = given(design, id).map(|name| Called { name, given: true });
    own.or_else(|| Some(Called { name: format!("Body{}", nth(design.bytes(id))?), given: false }))
}

/// The record a history names a body by: `Body 328`, and `Body 328 (1)` for a piece of it.
pub(super) fn record(name: &str) -> Option<u64> {
    name.strip_prefix("Body ")?.split(" (").next()?.parse().ok()
}

/// The bodies the features `features` name, by their records: the object of each and its name.
pub(super) fn read(design: &Design, features: &mut [Feature]) -> BTreeMap<u64, (u64, Called)> {
    let records: BTreeSet<u64> = features.iter_mut().flat_map(Feature::body_names).filter_map(|n| record(n)).collect();
    records.into_iter().filter_map(|r| body_record(design, r).and_then(|b| Some((r, (b.0, body(design, b.0)?))))).collect()
}

/// `name`, or with a number behind it as SolidCraft tells two of a name apart, when `taken` has it.
pub(crate) fn free(name: &str, taken: &mut BTreeSet<String>) -> String {
    let mut own = name.to_string();
    let mut n = 1;
    while !taken.insert(own.clone()) {
        n += 1;
        own = format!("{name} ({n})");
    }
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_and_sketches_have_the_names_of_the_file() {
        let data = std::fs::read(format!("{}/../../tests/fixtures/fusion/views/names.f3d", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let written = crate::import::read(&data, "x").unwrap().write();
        // the solids: two components have a Lid, and one body has no name but its number
        let named: Vec<&str> = written.json["features"].as_array().unwrap().iter().map(|f| f["body_names"][0].as_str().unwrap()).collect();
        assert_eq!(named, ["Lid", "Base plate", "Body3", "Lid (1)", "Lid (2)"]);
        // and the histories the same
        let mut taken = BTreeSet::new();
        let mut names = [Vec::new(), Vec::new()];
        for c in written.histories {
            let mut h = c.history.unwrap();
            h.distinct_bodies(&mut taken);
            names[0].extend(h.features.iter().filter(|f| matches!(f, Feature::Sketch { .. })).map(|f| f.name().to_string()));
            names[1].extend(h.features.iter().filter_map(|f| match f {
                Feature::Extrude { bodies, .. } => Some(bodies.concat()),
                _ => None,
            }));
        }
        assert_eq!(names[0], ["Outline", "Boceto2", "Outline 2", "Lid", "Outline"]);
        assert_eq!(names[1], named);
    }

    #[test]
    fn a_name_taken_gets_a_number() {
        let mut taken = BTreeSet::new();
        assert_eq!(["a", "a", "b", "a"].map(|n| free(n, &mut taken)), ["a", "a (2)", "b", "a (3)"]);
        assert_eq!(["Body 328", "Body 328 (1)", "Body3", "Body x"].map(record), [Some(328), Some(328), None, None]);
    }
}
