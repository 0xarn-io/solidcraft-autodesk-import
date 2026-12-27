//! Construction points (docs/fusion/MAPPING.md "Construction points").

use super::axes::{Axes, Drawn, Rod};
use super::planes::{Base, Hang, Planes};
use super::*;

/// The class of a construction point, and of the place it holds.
pub(super) const WORK_POINT: &str = "5F40832C";
pub(super) const POINT_PLACE: &str = "0E18EEF2";

/// A line a point stands on.
#[derive(Debug, Clone, PartialEq)]
pub enum Reed {
    /// A straight edge of a body: a point of it (mm) and its direction.
    Edge([[f64; 3]; 2]),
    /// A curve of a sketch, by the sketch's name and the curve's id in it.
    Curve { sketch: String, curve: String },
    /// A construction axis, by the name of its feature.
    Axis(String),
    /// An axis of the component's origin.
    World(&'static str),
}

/// What a construction point is told by.
#[derive(Debug, Clone, PartialEq)]
pub enum Spot {
    /// A corner of a body.
    Corner,
    /// A point of a sketch, by the sketch's name, the point's id in it and its place there.
    Drawn { sketch: String, id: String, at: V2 },
    /// The centre of a round edge: that centre, the direction across it and the radius (mm).
    Round([[f64; 3]; 2], f64),
    /// The centre of a circle or an arc of a sketch.
    Centre(Reed),
    /// Where two lines meet.
    Lines([Reed; 2]),
    /// Where a line goes through a plane.
    Pierce(Reed, Box<Base>),
    /// Where three planes meet.
    Planes(Box<[Base; 3]>),
    /// Something that is not read or has no like in SolidCraft: it stands where the file has it.
    Fixed,
}

impl Spot {
    fn reeds(&self) -> &[Reed] {
        match self {
            Spot::Centre(one) | Spot::Pierce(one, _) => std::slice::from_ref(one),
            Spot::Lines(both) => both,
            _ => &[],
        }
    }
}

impl History {
    fn spot(&self, place: usize) -> Option<(&Spot, [f64; 3])> {
        let Feature::Point { name, at } = &self.features[place] else { return None };
        Some((self.spots.get(name)?, *at))
    }

    /// The planes the construction point at `place` lies in.
    pub(super) fn planes_met(&self, place: usize) -> Vec<Base> {
        match self.spot(place) {
            Some((Spot::Pierce(_, plane), _)) => vec![(**plane).clone()],
            Some((Spot::Planes(all), _)) => all.to_vec(),
            _ => Vec::new(),
        }
    }

    /// Whether the edges in front of the construction point at `place` have to be known.
    pub(super) fn asks_spot(&self, place: usize) -> bool {
        let edges = |s: &Spot| matches!(s, Spot::Corner | Spot::Round(..)) || s.reeds().iter().any(|s| matches!(s, Reed::Edge(_)));
        self.spot(place).is_some_and(|(s, _)| edges(s)) && !self.grips.contains_key(&place)
    }

    /// The edges the construction point at `place` is told by, in the answer `around`: those
    /// that end in a corner, else one for each side that is an edge.
    pub(super) fn spot_grips(&self, place: usize, around: &Value) -> Option<Vec<Axle>> {
        if !self.asks_spot(place) {
            return None;
        }
        match self.spot(place)? {
            (Spot::Corner, at) => dimensions::edges_at(at, around),
            (Spot::Round(axis, radius), _) => Some(vec![dimensions::edge_about(axis, *radius, around)?]),
            (spot, _) => {
                let edge = |s: &Reed| if let Reed::Edge(line) = s { Some(dimensions::edge_along(line, around)) } else { None };
                spot.reeds().iter().filter_map(edge).collect()
            }
        }
    }

    /// What the construction point at `place` is made from as SolidCraft saves it; `None`: it
    /// stands where the file has it.
    fn spot_told(&self, place: usize, first: u64, component: u64) -> Option<Value> {
        let (spot, _) = self.spot(place)?;
        let mut grips = self.grips.get(&place).into_iter().flatten().map(|g| json!({ "type": "edge", "at": g.at, "name": dimensions::numbered(&g.name, first) }));
        let mut side = |s: &Reed| match s {
            Reed::Edge(_) => grips.next(),
            Reed::Curve { sketch, curve } => {
                let at = self.features[..place].iter().position(|f| matches!(f, Feature::Sketch { name, .. } if name == sketch))?;
                Some(json!({ "type": "sketch_curve", "sketch": first + at as u64, "curve": curve }))
            }
            Reed::Axis(axis) => {
                let at = self.features[..place].iter().position(|f| matches!(f, Feature::Axis { name, .. } if name == axis))?;
                Some(json!({ "type": "axis", "feature": first + at as u64 }))
            }
            Reed::World(axis) => Some(json!({ "type": "world", "axis": axis })),
        };
        let plane = |k: usize, base: &Base| self.plane_told((place, k), base, first, component);
        match spot {
            Spot::Corner => {
                let edges = self.grips.get(&place)?;
                let mut names: Vec<String> = edges.iter().map(|g| dimensions::numbered(&g.name, first)).collect();
                names.sort_unstable();
                let (_, at) = self.spot(place)?;
                Some(json!({ "type": "at", "point": { "type": "vertex", "at": at.map(num), "edges": names } }))
            }
            Spot::Drawn { sketch, id, at } => {
                let k = self.point_in(place, sketch, id, at)?;
                Some(json!({ "type": "at", "point": { "type": "sketch_point", "sketch": first + k as u64, "point": id } }))
            }
            Spot::Round(..) => Some(json!({ "type": "center", "of": side(&Reed::Edge(Default::default()))? })),
            Spot::Centre(one) => Some(json!({ "type": "center", "of": side(one)? })),
            Spot::Lines([a, b]) => Some(json!({ "type": "two_edges", "a": side(a)?, "b": side(b)? })),
            Spot::Pierce(line, base) => Some(json!({ "type": "edge_and_plane", "edge": side(line)?, "plane": plane(0, base)? })),
            Spot::Planes(all) => Some(json!({ "type": "three_planes", "a": plane(0, &all[0])?, "b": plane(1, &all[1])?, "c": plane(2, &all[2])? })),
            Spot::Fixed => None,
        }
    }

    /// The plane or face `base`, the `k`th thing the feature at `place` hangs on, as SolidCraft
    /// picks one.
    pub(super) fn plane_told(&self, (place, k): (usize, usize), base: &Base, first: u64, component: u64) -> Option<Value> {
        match (&base.on, self.stands.get(&(place, k))) {
            (Some(Hang::Face(_)), stand) => stand.map(|s| json!({ "type": "face", "at": s.at, "name": dimensions::numbered(&s.name, first) })),
            (Some(Hang::Plane(_)), _) => self.followed(base, (place, k), true, first, component).map(|p| json!({ "type": "plane", "plane": p })),
            (None, _) => {
                // an origin plane, whichever way its axes run
                let n = planes::normal(&base.plane);
                let name = (0..3).find(|k| n[*k].abs() > 1.0 - 1e-9).map(|k| ["YZ", "XZ", "XY"][k]);
                name.filter(|_| dot(n, base.plane[0]).abs() < 1e-6).map(|name| json!({ "type": "plane", "plane": { "type": "origin", "name": name } }))
            }
        }
    }

    /// A construction point as SolidCraft saves it.
    pub(super) fn point_written(&self, place: usize, at: &[f64; 3], first: u64, component: u64) -> Value {
        self.spot_told(place, first, component).unwrap_or_else(|| json!({ "type": "at", "point": { "type": "point", "p": at.map(num) } }))
    }

    /// Whether the feature at `place` is a construction point that stays where the file has it
    /// although what it was made from may move.
    pub(super) fn spot_stays(&self, place: usize) -> bool {
        self.spot(place).is_some() && self.spot_told(place, 0, 0).is_none()
    }
}

/// The place object of the construction or origin point the selection `selection` names, and
/// where it lies (mm).
pub(super) fn point_named(design: &Design, selection: u64) -> Option<(u64, [f64; 3])> {
    let name = *design.refs_of(selection, PLANE_NAME).first()?;
    let d = design.bytes(name);
    let place = Cursor { d, p: structure::header(d, name)?.1 + 2 }.u64().filter(|o| design.group(*o) == POINT_PLACE)?;
    Some((place, lies(design, place)?))
}

/// Where the place object `place` of a point lies (mm).
fn lies(design: &Design, place: u64) -> Option<[f64; 3]> {
    let object = design.bytes(place);
    let sign = b"IntrinsicMetaTypeuint64";
    let p = object.windows(sign.len()).position(|w| w == sign)? + sign.len() + 8;
    let at = f64s::<3>(&mut Cursor { d: object, p })?.map(|x| num(x * MM));
    at.iter().all(|x| x.is_finite()).then_some(at)
}

/// The construction point `f` and what it follows (docs/fusion/FORMAT.md "Construction
/// points"); `None`: where it lies is not read. `mark` finds a sketch's point by the sketch's
/// object and its number in it.
pub(super) fn read(design: &Design, shared: &Shared, component: u64, f: u64, (planes, axes): (&Planes, &Axes), drawn: Drawn, mark: &dyn Fn(u64, u64) -> Option<Seat>) -> Option<([f64; 3], Spot)> {
    let at = lies(design, *design.refs_of(f, POINT_PLACE).first()?)?;
    let d = design.bytes(f);
    let mut c = Cursor { d, p: structure::header(d, f)?.1 };
    let kind = (c.take(3)? == [0, 0, 1]).then(|| c.u32()).flatten();
    let mut picks: Vec<u64> = Vec::new();
    for r in design.refs(f) {
        if [FACES_PROFILE, PLANE_SELECTION].contains(&design.group(r)) && !picks.contains(&r) {
            picks.push(r);
        }
    }
    let side = |s: u64| match axes.rod(design, shared, s, drawn) {
        None => axes::world(design, s).map(Reed::World),
        Some(rod) => match rod {
            Rod::Edge => straight_copy(design, selection_copy(design, s, true)?).map(|(start, way)| Reed::Edge([start.map(|x| num(x * MM)), unit(way).map(num)])),
            Rod::Line { sketch, curve } => Some(Reed::Curve { sketch, curve }),
            Rod::Axis(name) => Some(Reed::Axis(name)),
            _ => None,
        },
    };
    let told = || match (kind?, &picks[..]) {
        (0, [one]) if design.group(*one) == FACES_PROFILE => Some(Spot::Corner),
        (0, [one]) => {
            let (sketch, number) = holes::point_pick(design, *one)?;
            let Seat::Point { sketch, id, at } = mark(sketch, number)? else { return None };
            Some(Spot::Drawn { sketch, id, at })
        }
        (1, [a, b]) => Some(Spot::Lines([side(*a)?, side(*b)?])),
        (2, [a, b, c]) => Some(Spot::Planes(Box::new(planes.each(design, shared, component, [*a, *b, *c])?))),
        (3, [one]) if design.group(*one) == PLANE_SELECTION => side(*one).filter(|s| matches!(s, Reed::Curve { .. })).map(Spot::Centre),
        (3, [one]) => {
            let copy = selection_copy(design, *one, true).filter(|c| design.group(*c) == CIRCULAR_EDGE)?;
            circle(design, copy).map(|(axis, radius)| Spot::Round(axis, radius))
        }
        (4, [line, plane]) => {
            let [base] = planes.each(design, shared, component, [*plane])?;
            Some(Spot::Pierce(side(*line)?, Box::new(base)))
        }
        _ => None,
    };
    Some((at, told().unwrap_or(Spot::Fixed)))
}

/// The centre and the direction across, and the radius (mm), of the copy `copy` of a round edge.
pub(super) fn circle(design: &Design, copy: u64) -> Option<([[f64; 3]; 2], f64)> {
    let (centre, radius) = axes::rim(design, copy)?;
    let d = design.bytes(copy);
    let across = f64s::<3>(&mut Cursor { d, p: structure::header(d, copy)?.1 + 2 + 24 })?;
    Some(([centre.map(num), across.map(num)], num(radius)))
}

/// The selections of construction points, for the sketch points they name.
pub(super) fn selections(design: &Design) -> Vec<u64> {
    let tips = design.of(LOFT_SECTION).into_iter().flat_map(|s| design.refs_of(s, PROFILE)).flat_map(|h| design.refs_of(h, PLANE_SELECTION));
    design.of(WORK_POINT).into_iter().flat_map(|p| design.refs_of(p, PLANE_SELECTION)).chain(tips).collect()
}

#[cfg(test)]
mod tests {
    use super::planes::tests::{feature, plain};
    use super::*;

    #[test]
    fn points_keep_the_names_they_were_given_and_what_they_were_made_from() {
        let h = plain("points");
        let spot = |name: &str| &h.spots[name];
        assert_eq!((spot("Corner"), spot("Centre")), (&Spot::Corner, &Spot::Round([[30.0, 25.0, 20.0], [0.0, 0.0, -1.0]], 6.0)));
        let line = |at: [f64; 3], way: [f64; 3]| Reed::Edge([at, way]);
        assert_eq!(spot("Edges"), &Spot::Lines([line([10.0, 10.0, 20.0], [1.0, 0.0, 0.0]), line([50.0, 10.0, 0.0], [0.0, 0.0, 1.0])]));
        assert!(matches!(spot("Pierce"), Spot::Pierce(_, plane) if plane.on == Some(Hang::Plane("Side plane".into()))));
        assert!(!h.spots.values().any(|s| *s == Spot::Fixed));
        // the third plane of one is a face
        let place = h.features.iter().position(|f| matches!(f, Feature::Point { name, .. } if name == "Three")).unwrap();
        assert_eq!(h.faces_hung(place).iter().map(|f| f.0).collect::<Vec<_>>(), [0, 2]);
        let written = h.written(5, 1);
        let on = |plane: Value| json!({ "type": "plane", "plane": plane });
        let side = feature(&written, "Side plane")["id"].clone();
        let named = |name: &str| on(json!({ "type": "origin", "name": name }));
        assert_eq!(feature(&written, "Origins")["def"], json!({ "type": "three_planes", "a": named("XY"), "b": on(json!({ "type": "construction", "feature": side })), "c": named("XZ") }));
        // no edge named yet: where the file has it
        assert_eq!(feature(&written, "Corner")["def"], json!({ "type": "at", "point": { "type": "point", "p": [50.0, 40.0, 20.0] } }));
    }

    #[test]
    fn a_corner_is_named_by_the_edges_that_end_in_it() {
        let mut h = plain("points");
        let place = h.features.iter().position(|f| matches!(f, Feature::Point { name, .. } if name == "Corner")).unwrap();
        assert!(h.asks_spot(place) && h.spot_stays(place));
        let edge = |name: &str, start: [f64; 3], end: [f64; 3]| json!({ "name": name, "start": start, "mid": ([0, 1, 2].map(|k| (start[k] + end[k]) / 2.0)), "end": end, "length": 1.0 });
        let top = [50.0, 40.0, 20.0];
        let mut all = vec![edge("F1:side:l2|F1:top", [50.0, 10.0, 20.0], top), edge("F1:side:l2|F1:side:l3", [50.0, 40.0, 0.0], top), edge("F1:side:l3|F1:top", top, [10.0, 40.0, 20.0]), edge("F1:side:l1|F1:top", [10.0, 10.0, 20.0], [50.0, 10.0, 20.0])];
        let around = |edges: &[Value]| json!([{ "body": "Body1", "edges": edges }]);
        let grips = h.spot_grips(place, &around(&all)).unwrap();
        assert_eq!(grips.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["F1:side:l2|F1:top", "F1:side:l2|F1:side:l3", "F1:side:l3|F1:top"]);
        // a name two edges have tells none
        all.push(edge("F1:side:l3|F1:top", [0.0; 3], [1.0, 0.0, 0.0]));
        assert_eq!(h.spot_grips(place, &around(&all)), None);
        h.grips.insert(place, grips.into_iter().map(|g| Axle { name: g.name.replace("F1:", "F@1:"), ..g }).collect());
        let written = h.written(5, 1);
        let edges = ["F6:side:l2|F6:side:l3", "F6:side:l2|F6:top", "F6:side:l3|F6:top"];
        assert_eq!(feature(&written, "Corner")["def"], json!({ "type": "at", "point": { "type": "vertex", "at": top, "edges": edges } }));
        assert!(!h.spot_stays(place) && h.with_planes_fixed().spots.values().all(|s| *s == Spot::Fixed));
    }

    #[test]
    fn points_follow_sketches_axes_and_the_origin() {
        let h = plain("points2").with_dimensions().unwrap();
        let written = h.written(5, 1);
        let def = |name: &str| feature(&written, name)["def"].clone();
        let curve = |id: &str| json!({ "type": "sketch_curve", "sketch": 5, "curve": id });
        assert_eq!(def("CircleMid"), json!({ "type": "center", "of": curve("c1") }));
        assert_eq!(def("LinesMeet"), json!({ "type": "two_edges", "a": curve("l1"), "b": curve("l2") }));
        assert_eq!(def("LineEnd")["point"]["type"], "sketch_point");
        assert_eq!(def("AxisO"), json!({ "type": "two_edges", "a": { "type": "world", "axis": "X" }, "b": { "type": "world", "axis": "Y" } }));
        // an axis along an edge, which the file holds at the edge's length
        assert_eq!((&h.rods["Post"], h.spots["AxisFace"].reeds()), (&Rod::Edge, &[Reed::Axis("Post".into())][..]));
    }
}
