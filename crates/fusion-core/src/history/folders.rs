//! The timeline's groups as folders of SolidCraft's timeline (docs/fusion/MAPPING.md "Timeline
//! groups").

use super::*;

/// A group as the file has it: its name and its members, features and other groups.
struct Group {
    name: String,
    members: Vec<u64>,
}

/// The group `id` (docs/fusion/FORMAT.md "Timeline group").
fn group(design: &Design, id: u64) -> Option<Group> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    match (c.u8()?, c.u8()?) {
        (0, 0) => {}
        (0, 1) if c.u32()? == 0 => {}
        _ => return None,
    }
    c.u32()?;
    c.u8()?;
    let n = c.count(1)?;
    let members = (0..n).map(|_| design.reference(&mut c)?.id()).collect::<Option<_>>()?;
    // newer files have two zero bytes in front of the name
    let at = c.p;
    let name = c.s16().filter(|n| !n.is_empty()).or_else(|| {
        c.p = at;
        (c.take(2)? == [0, 0]).then(|| c.s16())?
    });
    Some(Group { name: name?, members })
}

/// A group of the timeline by its object, with the names of the features of one history in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Grouped {
    pub object: u64,
    pub name: String,
    pub features: Vec<String>,
}

/// The groups of the timeline that hold features of one history. `written`: by an object of the timeline the names of the features written
/// for it.
pub(super) fn read(design: &Design, written: &HashMap<u64, Vec<String>>) -> Vec<Grouped> {
    let groups: BTreeMap<u64, Group> = design.of(GROUP).into_iter().filter_map(|id| Some((id, group(design, id)?))).collect();
    let within = |top: &Group| {
        let (mut names, mut open, mut seen) = (Vec::new(), top.members.clone(), BTreeSet::new());
        while let Some(member) = open.pop() {
            match groups.get(&member) {
                Some(inner) if seen.insert(member) => open.extend(&inner.members),
                Some(_) => {}
                None => names.extend(written.get(&member).into_iter().flatten().cloned()),
            }
        }
        names
    };
    groups.iter().map(|(&object, g)| Grouped { object, name: g.name.clone(), features: within(g) }).filter(|g| !g.features.is_empty()).collect()
}

/// The folders the groups of the histories `each` make of their features `features` as they are
/// written, one history behind the other (`each`: its groups and how many features it has), with ids
/// from `next` on. A group with features of components that stand side by side is one. SolidCraft refuses a design with a folder that is not contiguous: each runs from its first
/// feature to its last, one that lies in another is that one's, and one that only overlaps another
/// is left out.
pub(crate) fn written<'a>(each: impl IntoIterator<Item = (&'a [Grouped], usize)>, features: &[Value], next: &mut u64) -> Vec<Value> {
    let mut found: Vec<(u64, usize, usize, &str)> = Vec::new();
    let mut start = 0;
    for (groups, count) in each {
        // the names are a history's own
        let own = features.get(start..start + count).unwrap_or_default();
        for g in groups {
            let at: Vec<usize> = g.features.iter().filter_map(|name| Some(start + own.iter().position(|f| f["name"].as_str() == Some(name))?)).collect();
            let (Some(&first), Some(&last)) = (at.iter().min(), at.iter().max()) else { continue };
            match found.iter_mut().find(|f| f.0 == g.object && f.2 + 1 == first) {
                Some(before) => before.2 = last,
                None => found.push((g.object, first, last, &g.name)),
            }
        }
        start += count;
    }
    let mut runs: Vec<(usize, usize, &str)> = found.into_iter().map(|f| (f.1, f.2, f.3)).collect();
    // the outer ones first
    runs.sort_by_key(|r| (r.0, std::cmp::Reverse(r.1)));
    let mut kept: Vec<(usize, usize, &str, Option<usize>, u64)> = Vec::new();
    for (first, last, name) in runs {
        if kept.iter().any(|k| k.0 < first && first <= k.1 && k.1 < last) {
            continue;
        }
        let parent = kept.iter().rposition(|k| k.0 <= first && last <= k.1);
        kept.push((first, last, name, parent, *next));
        *next += 1;
    }
    let own = |k: usize| (kept[k].0..=kept[k].1).filter(|at| !kept.iter().any(|o| o.3 == Some(k) && (o.0..=o.1).contains(at))).map(|at| features[at]["id"].clone()).collect::<Vec<_>>();
    kept.iter().enumerate().map(|(k, f)| json!({ "id": f.4, "name": f.2, "features": own(k), "parent": f.3.map(|p| kept[p].4) })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_a_closed_run_and_one_inside_another_is_its_child() {
        let features: Vec<Value> = ["a", "b", "c", "d", "e"].iter().zip(4..).map(|(n, id)| json!({ "id": id, "name": n })).collect();
        let group = |name: &str, members: &[&str]| Grouped { object: name.len() as u64, name: name.to_string(), features: members.iter().map(|m| m.to_string()).collect() };
        let folders = |groups: &[Grouped]| written([(groups, 5)], &features, &mut 20);
        assert_eq!(folders(&[group("G", &["b", "d"])]), [json!({ "id": 20, "name": "G", "features": [5, 6, 7], "parent": null })]);
        assert_eq!(
            folders(&[group("In", &["b", "c"]), group("G", &["a", "b", "c", "d"])]),
            [json!({ "id": 20, "name": "G", "features": [4, 7], "parent": null }), json!({ "id": 21, "name": "In", "features": [5, 6], "parent": 20 })]
        );
        // one that only overlaps another, and one whose features are gone
        assert_eq!(folders(&[group("G", &["a", "c"]), group("H", &["b", "d"]), group("I", &["x"])]).len(), 1);
        // of two histories side by side
        let two = written([(&[group("G", &["b"])][..], 2), (&[group("G", &["c", "d"])][..], 3)], &features, &mut 20);
        assert_eq!(two, [json!({ "id": 20, "name": "G", "features": [5, 6, 7], "parent": null })]);
    }
}
