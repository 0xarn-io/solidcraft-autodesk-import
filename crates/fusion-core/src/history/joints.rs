//! What holds the occurrences of a design to each other (docs/fusion/FORMAT.md "Joints"): the
//! joints, as-built joints and rigid groups, the motion links between them and the grounds.
//! How they are written is `crate::joints`.

use super::*;

const JOINT: &str = "8DFDD543";
const AS_BUILT: &str = "AA8B3D40";
const GROUND: &str = "21E03EC1";
const LINK: &str = "29098FE8";
/// What a joint says: its freedoms, its kind, and a frame in an occurrence for each side.
const RELATION: &str = "7F5A0426";
/// The same of a motion link: the two joints, a freedom of each, how far each goes.
const RATIO: &str = "3A218162";
const JOINT_ORIGIN: &str = "02E8AA49";
const OCCURRENCE_OF: &str = "2E3AC990";
const OCCURRENCE_PATH: &str = "549FBB80";
/// The features that place a component, new or once more, and what names the occurrence made.
const PLACED: [&str; 2] = ["54F9ACE8", "D57B1A22"];
const CREATION: &str = "2D6E13A1";
const OCCURRENCE: &str = "CE2913AA";

type Matrix = [[f64; 4]; 4];

const SAME: Matrix = autodesk_core::design::IDENTITY;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Rigid,
    Revolute,
    Slider,
    Cylindrical,
    PinSlot,
    Planar,
    Ball,
    Group,
}

impl Kind {
    fn of(number: u32) -> Option<Kind> {
        Some(match number {
            0 => Kind::Rigid,
            1 => Kind::Revolute,
            2 => Kind::Slider,
            4 => Kind::Cylindrical,
            6 => Kind::PinSlot,
            7 => Kind::Planar,
            8 => Kind::Ball,
            11 => Kind::Group,
            _ => return None,
        })
    }
}

/// A number of a joint, and the parameter that gives it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Limit {
    /// Radians, or mm.
    pub value: f64,
    pub parameter: Option<String>,
}

/// One freedom of a joint: a turn about an axis of its frame or a slide along one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Freedom {
    pub id: u32,
    pub min: Option<Limit>,
    pub max: Option<Limit>,
}

/// A side of a joint: the occurrences from the joint's component down to the one it is on
/// (their objects' ids; none: the component itself) and the frame in that one, by rows, mm.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    pub path: Vec<u64>,
    pub frame: Matrix,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// The object that says what it does: a motion link names it.
    pub id: u64,
    /// The component whose occurrences it holds.
    pub component: u64,
    /// The user's name for it; `None`: Fusion's own, its kind and `number`.
    pub name: Option<String>,
    pub number: u32,
    pub kind: Kind,
    /// Suppressed, or behind the timeline's marker.
    pub suppressed: bool,
    /// The turns about x, y and z, then the slides along them.
    pub free: [Option<Freedom>; 6],
    /// What moves first; a group has as many as it holds.
    pub sides: Vec<Side>,
    /// The first side's frame before the joint's offset, angle and flip moved it.
    pub drawn: Option<Matrix>,
    /// Its angle about z and its offset along it, when their parameters say other than 0.
    pub angle: Option<Limit>,
    pub offset: Option<Limit>,
    /// SolidCraft's parameters for those it names, each before those that name it.
    pub parameters: Vec<Value>,
}

/// A motion link: while the freedom `free[0]` of the joint `joints[0]` goes `by[0]`, that of
/// the other goes `by[1]` (radians, mm).
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub joints: [u64; 2],
    pub free: [u32; 2],
    pub by: [f64; 2],
}

/// Everything of a design that holds its occurrences.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Joints {
    pub joints: Vec<Joint>,
    pub links: Vec<Link>,
    /// The occurrences on the ground, each with its component and as a side's path.
    pub grounded: Vec<(u64, Vec<u64>)>,
    /// How many entries of the feature list are of a kind or a form that is not read.
    pub unread: usize,
}

/// The path of occurrence numbers in front of the reference to its component at `c`:
/// `03`, their count and numbers, two bytes, a u64 0, `01`, 1.
fn path(c: &mut Cursor) -> Option<Vec<u32>> {
    if c.u8()? != 3 {
        return None;
    }
    let n = c.count(4)?;
    let out = (0..n).map(|_| c.u32()).collect::<Option<Vec<u32>>>()?;
    c.take(2)?;
    (c.u64()? == 0 && c.u8()? == 1 && c.u32()? == 1).then_some(out)
}

struct Relation {
    /// The occurrences its paths go through, in the order of their numbers.
    occurrences: Vec<u64>,
    joint: Joint,
    /// Each side's path in numbers.
    paths: Vec<Vec<u32>>,
}

fn relation(design: &Design, id: u64) -> Option<Relation> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    if c.u8()? != 1 {
        return None;
    }
    let mut occurrences = Vec::new();
    for _ in 0..c.count(1)? {
        occurrences.push(design.reference(&mut c)?.id()?);
        c.u32()?;
    }
    match c.u8()? {
        0 => {}
        1 => {
            c.u32()?;
        }
        _ => return None,
    }
    let mut free: [Option<Freedom>; 6] = Default::default();
    for (k, slot) in free.iter_mut().enumerate() {
        match c.u32()? {
            0 => continue,
            1 => {}
            _ => return None,
        }
        if design.reference(&mut c)?.id()? != id {
            return None;
        }
        let (max, min) = (c.u8()?, c.u8()?);
        c.take(10)?;
        let [high, low, _] = f64s::<3>(&mut c)?;
        let limit = |on: u8, value: f64| (on == 1).then(|| Limit { value: if k < 3 { value } else { value * MM }, parameter: None });
        *slot = Some(Freedom { id: c.u32()?, min: limit(min, low), max: limit(max, high) });
    }
    let kind = Kind::of(c.u32()?)?;
    c.u8()?;
    let number = c.u32()?;
    c.u8()?;
    let mut sides = Vec::new();
    let mut paths = Vec::new();
    let mut component = None;
    for _ in 0..c.count(1)? {
        let frame = match c.u8()? {
            1 => SAME,
            0 => structure::matrix(&mut c)?,
            _ => return None,
        };
        if c.u32()? != 0 {
            return None;
        }
        paths.push(path(&mut c)?);
        let of = design.reference(&mut c)?.id()?;
        if *component.get_or_insert(of) != of {
            return None;
        }
        sides.push(Side { path: Vec::new(), frame });
    }
    let name = c.s16()?;
    let wanted = match kind {
        Kind::Rigid | Kind::Group => [false; 6],
        // about and along which axis
        _ => std::array::from_fn(|k| free[k].is_some()),
    };
    let turns = wanted[..3].iter().filter(|w| **w).count();
    let slides = wanted[3..].iter().filter(|w| **w).count();
    let right = match kind {
        Kind::Rigid | Kind::Group => free.iter().all(Option::is_none),
        Kind::Revolute => (turns, slides) == (1, 0),
        Kind::Slider => (turns, slides) == (0, 1),
        Kind::Cylindrical => (turns, slides) == (1, 1) && (0..3).any(|k| wanted[k] && wanted[k + 3]),
        Kind::PinSlot => (turns, slides) == (1, 1) && (0..3).any(|k| wanted[k] && !wanted[k + 3]),
        Kind::Planar => (turns, slides) == (1, 2) && (0..3).any(|k| wanted[k] && !wanted[k + 3]),
        Kind::Ball => (turns, slides) == (3, 0),
    };
    if !right || sides.len() < 2 || (sides.len() > 2 && kind != Kind::Group) {
        return None;
    }
    let joint = Joint {
        id,
        component: component?,
        name: Some(name.trim().to_string()).filter(|n| !n.is_empty()),
        number,
        kind,
        suppressed: false,
        free,
        sides,
        drawn: None,
        angle: None,
        offset: None,
        parameters: Vec::new(),
    };
    Some(Relation { occurrences, joint, paths })
}

/// The first side's frame as the joint's own object has it: behind the first reference to a
/// joint origin, six bytes of 0 and the frame.
fn drawn(design: &Design, joint: u64) -> Option<Matrix> {
    let d = design.bytes(joint);
    let refs = structure::references_at(d, &design.ids, design.version);
    let at = refs.iter().find(|r| design.group(r.0) == JOINT_ORIGIN)?.1;
    let mut c = Cursor { d, p: at };
    design.reference(&mut c)?;
    if c.take(6)?.iter().any(|b| *b != 0) {
        return None;
    }
    match c.u8()? {
        1 => Some(SAME),
        0 => structure::matrix(&mut c),
        _ => None,
    }
}

/// The path (in numbers) that an occurrence path object holds and the component it is in.
fn occurrence_path(design: &Design, id: u64) -> Option<(u64, Vec<u32>)> {
    let d = design.bytes(id);
    let (at, component) = structure::references_at(d, &design.ids, design.version).into_iter().map(|(to, at)| (at, to)).find(|r| design.group(r.1) == COMPONENT)?;
    // read backwards: the count stands in front of so many numbers
    (0..32usize).find_map(|n| {
        let mut c = Cursor { d, p: at.checked_sub(1 + 4 + 4 * n + 2 + 8 + 1 + 4)? };
        let read = path(&mut c)?;
        (c.p == at && read.len() == n).then_some((component, read))
    })
}

/// The numbers of the occurrences that the relations name: the occurrences of a relation stand
/// in the order of the numbers its paths hold. `made`: those told by the features.
fn numbered(relations: &[Relation], made: &[(u32, u64)]) -> HashMap<u32, u64> {
    let mut out: HashMap<u32, u64> = HashMap::new();
    let mut twice: BTreeSet<u32> = BTreeSet::new();
    for (number, occurrence) in made {
        if *out.entry(*number).or_insert(*occurrence) != *occurrence {
            twice.insert(*number);
        }
    }
    for r in relations {
        let numbers: BTreeSet<u32> = r.paths.iter().flatten().copied().collect();
        if numbers.len() != r.occurrences.len() {
            continue;
        }
        for (number, occurrence) in numbers.into_iter().zip(&r.occurrences) {
            if *out.entry(number).or_insert(*occurrence) != *occurrence {
                twice.insert(number);
            }
        }
    }
    out.retain(|n, _| !twice.contains(n));
    out
}

/// The numbers of the occurrences right in the design's root: the feature that a path of one
/// number refers to made that occurrence.
fn made(design: &Design) -> Vec<(u32, u64)> {
    let mut by: HashMap<u64, Vec<u64>> = HashMap::new();
    for creation in design.of(CREATION) {
        for feature in PLACED.iter().flat_map(|g| design.refs_of(creation, g)) {
            by.entry(feature).or_default().extend(design.refs_of(creation, OCCURRENCE));
        }
    }
    let read = |id: u64| {
        let (_, path) = occurrence_path(design, id)?;
        let feature = PLACED.iter().flat_map(|g| design.refs_of(id, g)).next()?;
        match (&path[..], &by.get(&feature)?[..]) {
            ([number], [occurrence]) => Some((*number, *occurrence)),
            _ => None,
        }
    };
    design.of(OCCURRENCE_PATH).into_iter().filter_map(read).collect()
}

fn link(design: &Design, id: u64) -> Option<Link> {
    let d = design.bytes(id);
    let (_, p) = structure::header(d, id)?;
    let mut c = Cursor { d, p };
    if c.u8()? != 1 {
        return None;
    }
    for _ in 0..c.count(1)? {
        design.reference(&mut c)?;
        c.u32()?;
    }
    c.u8()?;
    c.u32()?;
    let joints = [design.reference(&mut c)?.id()?, design.reference(&mut c)?.id()?];
    let free = [c.u32()?, c.u32()?];
    c.take(8)?;
    let reversed = c.u8()?;
    c.take(5)?;
    let [a, b] = f64s::<2>(&mut c)?;
    // the ids of the slides are 6 to 8
    let by = |id: u32, value: f64| if id >= 6 { value * MM } else { value };
    let (a, b) = (by(free[0], a), by(free[1], b));
    (reversed < 2 && a != 0.0 && b != 0.0).then_some(Link { joints, free, by: [a, if reversed == 1 { -b } else { b }] })
}

/// The parameters of the joint `feature`: those its values are given by, and SolidCraft's
/// parameters for them with the user parameters they name.
fn parameters_of(design: &Design, feature: u64, all: &[Parameter], joint: &mut Joint) {
    let mut own: Vec<&Parameter> = Vec::new();
    for p in all {
        let Some(item) = p.item else { continue };
        let d = design.bytes(item);
        let refs = structure::references_at(d, &design.ids, design.version);
        let Some(&(_, first)) = refs.first().filter(|r| r.0 == feature) else { continue };
        let mut c = Cursor { d, p: first };
        let mut read = || -> Option<(u32, u32)> {
            design.reference(&mut c)?;
            let place = c.u32()?;
            c.u8()?;
            c.f64()?;
            design.reference(&mut c)?;
            Some((place, c.u32()?))
        };
        let Some((place, role)) = read() else { continue };
        let name = || Some(p.name.clone()).filter(|n| valid_name(n));
        let plain = p.value == 0.0 && words(&p.expression).iter().all(|w| UNITS.contains(w));
        match place {
            _ if plain => continue,
            2 => joint.angle = Some(Limit { value: p.value, parameter: name() }),
            5 => joint.offset = Some(Limit { value: p.value * MM, parameter: name() }),
            0..=5 => continue,
            _ => {
                let of = joint.free.iter_mut().enumerate().filter_map(|(k, f)| Some((k, f.as_mut()?)));
                let Some((k, f)) = of.into_iter().find(|(_, f)| f.id == role % 100) else { continue };
                let limit = if role >= 100 { f.max.as_mut() } else { f.min.as_mut() };
                let value = p.value * if k < 3 { 1.0 } else { MM };
                let Some(limit) = limit.filter(|l| (l.value - value).abs() < 1e-9) else { continue };
                limit.parameter = name();
            }
        }
        own.push(p);
    }
    if own.is_empty() {
        return;
    }
    let mut users: Vec<&Parameter> = Vec::new();
    let mut ask = own.clone();
    while let Some(p) = ask.pop() {
        for word in words(&p.expression) {
            if let Some(user) = all.iter().find(|u| u.name == word).filter(|u| !users.iter().chain(&own).any(|x| std::ptr::eq(*x, *u))) {
                users.push(user);
                ask.push(user);
            }
        }
    }
    let named = |p: &&Parameter| users.iter().any(|u| std::ptr::eq(*u, *p));
    let wanted: Vec<&Parameter> = all.iter().filter(named).chain(own).collect();
    joint.parameters = parameters(&wanted, &mut Vec::new()).0;
}

/// The joints of the design whose streams are `meta` and `bulk`, in the timeline's order.
pub(crate) fn read(meta: &Meta, bulk: &[u8]) -> Joints {
    let mut out = Joints::default();
    let Ok(design) = Design::new(meta, bulk) else { return out };
    let list = entries(&design).unwrap_or_default();
    let of = |group: &str| -> Vec<u64> { list.iter().copied().filter(|f| design.group(*f) == group).collect() };
    let holding: Vec<u64> = list.iter().copied().filter(|f| [JOINT, AS_BUILT].contains(&design.group(*f))).collect();
    let (links, grounds) = (of(LINK), of(GROUND));
    out.unread = list.iter().filter(|f| JOINTS.contains(&design.group(**f))).count() - holding.len() - links.len() - grounds.len();
    if holding.is_empty() && links.is_empty() && grounds.is_empty() {
        return out;
    }
    let states: BTreeSet<u64> = design.of(STATE).into_iter().collect();
    let off = |f: u64| structure::out_of_effect(design.bytes(f), &states, design.version).is_some();
    let read = |f: &u64| match design.refs_of(*f, RELATION)[..] {
        [id] => relation(&design, id),
        _ => None,
    };
    let relations: Vec<Option<Relation>> = holding.iter().map(read).collect();
    out.unread += relations.iter().filter(|r| r.is_none()).count();
    let (features, relations): (Vec<u64>, Vec<Relation>) = holding.into_iter().zip(relations).filter_map(|(f, r)| Some((f, r?))).unzip();
    let numbers = numbered(&relations, &made(&design));
    let all: Vec<Parameter> = design.of(PARAMETER).into_iter().filter_map(|id| parameter(&design, id)).collect();
    let ids = |path: &[u32]| path.iter().map(|n| numbers.get(n).copied()).collect::<Option<Vec<u64>>>();
    for (feature, Relation { mut joint, paths, .. }) in features.into_iter().zip(relations) {
        let Some(paths) = paths.iter().map(|p| ids(p)).collect::<Option<Vec<_>>>() else {
            out.unread += 1;
            continue;
        };
        joint.sides.iter_mut().zip(paths).for_each(|(s, p)| s.path = p);
        joint.suppressed = off(feature);
        if design.group(feature) == JOINT {
            joint.drawn = drawn(&design, feature);
        }
        parameters_of(&design, feature, &all, &mut joint);
        out.joints.push(joint);
    }
    for f in links.into_iter().filter(|f| !off(*f)) {
        match design.refs_of(f, RATIO)[..] {
            [id] => match link(&design, id) {
                Some(l) => out.links.push(l),
                None => out.unread += 1,
            },
            _ => out.unread += 1,
        }
    }
    for f in grounds.into_iter().filter(|f| !off(*f)) {
        let mut sides = design.refs_of(f, OCCURRENCE_OF).into_iter().flat_map(|s| design.refs_of(s, OCCURRENCE_PATH));
        let read = sides.next().and_then(|p| occurrence_path(&design, p)).and_then(|(c, p)| Some((c, ids(&p)?)));
        match read {
            Some(g) if !g.1.is_empty() => out.grounded.push(g),
            _ => out.unread += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(v: u32) -> Vec<u8> {
        v.to_le_bytes().to_vec()
    }

    #[test]
    fn a_path_is_its_numbers_and_ends_at_its_component() {
        let of = |numbers: &[u32]| [vec![3], number(numbers.len() as u32), numbers.iter().flat_map(|n| number(*n)).collect(), vec![1, 2], vec![0; 8], vec![1], number(1)].concat();
        for numbers in [vec![], vec![4], vec![5, 3]] {
            let d = of(&numbers);
            let mut c = Cursor { d: &d, p: 0 };
            assert_eq!(path(&mut c), Some(numbers));
            assert_eq!(c.p, d.len());
        }
        let mut other = of(&[4]);
        other[0] = 2;
        assert_eq!(path(&mut Cursor { d: &other, p: 0 }), None);
    }

    #[test]
    fn the_occurrences_of_a_relation_are_in_the_order_of_their_numbers() {
        let relation = |occurrences: &[u64], paths: &[&[u32]]| Relation {
            occurrences: occurrences.to_vec(),
            joint: Joint { id: 1, component: 7, name: None, number: 1, kind: Kind::Rigid, suppressed: false, free: Default::default(), sides: Vec::new(), drawn: None, angle: None, offset: None, parameters: Vec::new() },
            paths: paths.iter().map(|p| p.to_vec()).collect(),
        };
        // an occurrence that was deleted (2) leaves its number unused
        let all = [relation(&[253, 459, 745], &[&[5, 3], &[1]]), relation(&[253, 600], &[&[4], &[1]]), relation(&[1, 2], &[&[9]])];
        assert_eq!(numbered(&all, &[]), HashMap::from([(1, 253), (3, 459), (5, 745), (4, 600)]));
        // one number for two occurrences is no number
        let odd = [relation(&[253], &[&[1]]), relation(&[254], &[&[1]])];
        assert!(numbered(&odd, &[]).is_empty());
        assert_eq!(numbered(&[], &[(4, 600), (1, 253), (1, 254)]), HashMap::from([(4, 600)]));
    }
}
