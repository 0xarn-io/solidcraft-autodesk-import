//! What a revolve and a circular pattern turn about, and construction axes
//! (docs/fusion/MAPPING.md "Axes").

use super::planes::{along, custom, normal, origin, Base};
use super::picks::{Known, Pick};
use super::*;

/// The class of a construction axis, and of the line it holds, as that of an origin axis.
pub(super) const WORK_AXIS: &str = "803DEC43";
pub(super) const AXIS_LINE: &str = "19031004";

/// A line: a point of it (mm) and its direction.
pub type Line = [[f64; 3]; 2];

/// What a line is told by.
#[derive(Debug, Clone, PartialEq)]
pub enum Rod {
    /// A construction axis, by the name of its feature.
    Axis(String),
    /// The axis of a cylinder of this radius (mm).
    Face(f64),
    /// A straight edge along it.
    Edge,
    /// A round edge about it: its centre and radius (mm).
    Rim([f64; 3], f64),
    /// A line of a sketch, by the sketch's name and the curve's id in it.
    Line { sketch: String, curve: String },
    /// Two planes that meet in it: a construction axis only.
    Planes(Box<[Base; 2]>),
    /// Square to a plane or face, through a point: a construction axis only.
    Normal(Box<Base>, Pick),
    /// From one point to another: a construction axis only.
    Points(Box<[Pick; 2]>),
    /// Something that is not read or has no like in SolidCraft: it stands where the file has it.
    Fixed,
}

/// The edge or face a feature turns about, as SolidCraft has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Axle {
    /// A point of it.
    pub at: [f64; 3],
    pub name: String,
    /// An edge's way from its start to its end, a cylinder's axis.
    pub way: [f64; 3],
}

/// The way SolidCraft turns about an edge, a face or a sketch line of the direction `d`: its
/// longest part is more than 0. `None`: which part that is hangs on rounding.
pub(super) fn upward(d: [f64; 3]) -> Option<[f64; 3]> {
    let mut parts = d.map(|c| (c.abs(), c.signum()));
    parts.sort_by(|a, b| b.0.total_cmp(&a.0));
    let clear = parts[0].0 - parts[1].0 > 1e-6 || parts[0].1 == parts[1].1 && parts[0].0 - parts[2].0 > 1e-6;
    clear.then(|| d.map(|c| c * parts[0].1))
}

/// Whether the point `p` lies on the line `l`.
fn on(l: &Line, p: [f64; 3]) -> bool {
    let off = cross(along(p, -1.0, l[0]), l[1]);
    dot(off, off).sqrt() < 1e-5
}

fn same_line(a: &Line, b: &Line) -> bool {
    on(a, b[0]) && dot(a[1], b[1]).abs() > 1.0 - 1e-9
}

impl History {
    /// The feature at `place` that turns about a line, or is one: its name and the line.
    fn turning(&self, place: usize) -> Option<(&str, Line)> {
        match &self.features[place] {
            Feature::Axis { name, line } => Some((name, *line)),
            Feature::Revolve { name, origin, direction, .. } | Feature::Circular { name, origin, direction, .. } => Some((name, [*origin, *direction])),
            Feature::Move { name, .. } => match self.steers.get(name)? {
                Steer::Turn(line, _) => Some((name, *line)),
                Steer::Shift(_) | Steer::Points(_) => None,
            },
            _ => None,
        }
    }

    fn rod(&self, place: usize) -> Option<(&Rod, Line)> {
        let (name, line) = self.turning(place)?;
        Some((self.rods.get(name)?, line))
    }

    /// Whether the edges, and whether the faces, in front of the feature at `place` have to be
    /// known for what it turns about.
    pub(super) fn asks_axle(&self, place: usize) -> (bool, bool) {
        match self.rod(place).filter(|_| !self.axles.contains_key(&place)) {
            Some((Rod::Edge | Rod::Rim(..), _)) => (true, false),
            Some((Rod::Face(_), _)) => (false, true),
            _ => (false, false),
        }
    }

    /// The edge or face the feature at `place` turns about in the answer `around`.
    pub(super) fn axle_in(&self, place: usize, around: &Value) -> Option<Axle> {
        if self.axles.contains_key(&place) {
            return None;
        }
        match self.rod(place)? {
            (Rod::Edge, line) => dimensions::edge_along(&line, around),
            (Rod::Rim(centre, radius), line) => dimensions::edge_about(&[*centre, line[1]], *radius, around),
            (Rod::Face(radius), line) => names::face_about(&line, *radius, around),
            _ => None,
        }
    }

    /// What the feature at `place` turns about, as SolidCraft names it, and the way it turns
    /// about it there; `None`: it stands where the file has it.
    fn told(&self, place: usize, first: u64) -> Option<(Value, [f64; 3])> {
        let (rod, line) = self.rod(place)?;
        let geo = |kind: &str| self.axles.get(&place).map(|a| json!({ "type": kind, "at": a.at, "name": dimensions::numbered(&a.name, first) }));
        match rod {
            Rod::Axis(name) => {
                let is = |f: &Feature| matches!(f, Feature::Axis { name: n, line: own } if n == name && same_line(own, &line));
                let at = self.features[..place].iter().position(is)?;
                let (_, own) = self.turning(at)?;
                let way = self.axles.get(&at).map_or(own[1], |a| a.way);
                Some((json!({ "type": "construction", "feature": first + at as u64 }), way))
            }
            Rod::Face(_) => Some((geo("face")?, upward(line[1])?)),
            Rod::Edge | Rod::Rim(..) => Some((geo("edge")?, upward(line[1])?)),
            Rod::Line { sketch, curve } => {
                let at = self.features[..place].iter().position(|f| matches!(f, Feature::Sketch { name, .. } if name == sketch))?;
                Some((json!({ "type": "sketch_curve", "sketch": first + at as u64, "curve": curve }), upward(line[1])?))
            }
            Rod::Planes(_) | Rod::Normal(..) | Rod::Points(_) | Rod::Fixed => None,
        }
    }

    /// A construction axis as SolidCraft saves it.
    pub(super) fn axis_written(&self, place: usize, line: &Line, first: u64, component: u64) -> Value {
        let def = match self.rod(place) {
            Some((Rod::Planes(both), _)) => {
                let side = |k: usize| {
                    let base = &both[k];
                    let plane = self.followed(base, (place, k), true, first, component).unwrap_or_else(|| match origin(&base.plane) {
                        Some(name) if base.on.is_none() => json!({ "type": "origin", "name": name }),
                        _ => custom(&base.plane),
                    });
                    json!({ "type": "plane", "plane": plane })
                };
                Some(json!({ "type": "two_planes", "a": side(0), "b": side(1) }))
            }
            Some((Rod::Normal(base, through), _)) => (|| Some(json!({ "type": "normal_to_face", "face": self.plane_told((place, 0), base, first, component)?, "point": self.pick_told((place, 0), through, first)? })))(),
            Some((Rod::Points(both), _)) => (|| Some(json!({ "type": "two_points", "a": self.pick_told((place, 0), &both[0], first)?, "b": self.pick_told((place, 1), &both[1], first)? })))(),
            Some((Rod::Face(_), _)) => self.told(place, first).map(|(face, _)| json!({ "type": "through_face", "face": face })),
            Some((Rod::Edge | Rod::Line { .. }, _)) => self.told(place, first).map(|(edge, _)| json!({ "type": "edge", "edge": edge })),
            _ => None,
        };
        let point = |p: [f64; 3]| json!({ "type": "point", "p": p.map(num) });
        def.unwrap_or_else(|| json!({ "type": "two_points", "a": point(line[0]), "b": point(along(line[0], 10.0, line[1])) }))
    }

    /// Writes what the revolves and circular patterns turn about into `out`, the features
    /// written so far.
    pub(super) fn write_axles(&self, out: &mut [Value], first: u64) {
        for place in 0..self.features.len() {
            let Some((geo, way)) = self.told(place, first) else { continue };
            match &self.features[place] {
                Feature::Revolve { sketch, .. } => {
                    out[place]["axis"] = match self.rod(place) {
                        Some((Rod::Axis(_), _)) => geo,
                        Some((Rod::Line { curve, .. }, _)) if geo["sketch"] == json!(first + *sketch as u64) => json!({ "type": "sketch_line", "curve": curve }),
                        _ => json!({ "type": "model", "geo": geo }),
                    };
                }
                Feature::Circular { direction, angle, .. } => {
                    let pattern = &mut out[place]["pattern"];
                    match geo["type"] == "construction" {
                        true => pattern["axis_feature"] = geo["feature"].clone(),
                        false => pattern["axis_ref"] = geo,
                    }
                    if dot(way, *direction) < 0.0 {
                        pattern["axis"] = json!(way.map(num));
                        pattern["angle"] = json!(format!("-({angle})"));
                    }
                }
                // the turn's own axis says the way it turns
                Feature::Move { .. } if geo["type"] != "construction" => out[place]["rotate_about"] = geo,
                _ => {}
            }
        }
    }

    /// Whether the feature at `place` turns about, or is, a line that stays where the file has it
    /// although what it was taken from may move.
    pub(super) fn axis_stays(&self, place: usize) -> bool {
        self.rod(place).is_some_and(|(rod, _)| match rod {
            Rod::Planes(_) => false,
            Rod::Normal(base, through) => self.plane_told((place, 0), base, 0, 0).is_none() || self.pick_told((place, 0), through, 0).is_none(),
            Rod::Points(both) => (0..2).any(|k| self.pick_told((place, k), &both[k], 0).is_none()),
            _ => self.told(place, 0).is_none(),
        })
    }
}

/// The line the axis object `id` is of, an origin axis's or a construction axis's
/// (docs/fusion/FORMAT.md "Construction axes"): mm.
fn axis_object(design: &Design, id: u64) -> Option<Line> {
    let d = design.bytes(id);
    let mark = b"IntrinsicMetaTypeuint64";
    let at = d.windows(mark.len()).position(|w| w == mark)? + mark.len();
    let mut c = Cursor { d, p: at + 8 };
    let [p, way] = [f64s::<3>(&mut c)?, f64s::<3>(&mut c)?];
    // one along an edge has the edge's length
    let right = dot(way, way) > 1e-12 && p.iter().all(|x| x.is_finite());
    right.then(|| [p.map(|x| num(x * MM)), unit(way).map(num)])
}

/// The axis or line object the selection `selection` names.
fn axis_named(design: &Design, selection: u64) -> Option<u64> {
    let name = *design.refs_of(selection, PLANE_NAME).first()?;
    let d = design.bytes(name);
    Cursor { d, p: structure::header(d, name)?.1 + 2 }.u64().filter(|o| design.group(*o) == AXIS_LINE)
}

/// The origin axis the selection `selection` names, for which [`Axes::rod`] says `None`.
pub(super) fn world(design: &Design, selection: u64) -> Option<&'static str> {
    let [at, way] = axis_object(design, axis_named(design, selection)?)?;
    let k = (0..3).find(|k| way[*k].abs() > 1.0 - 1e-9)?;
    at.iter().all(|x| x.abs() < 1e-6).then(|| ["X", "Y", "Z"][k])
}

/// The radius of the cylinder the selection `selection` names; `None`: another face, or not found.
fn cylinder(design: &Design, shared: &Shared, selection: u64) -> Option<f64> {
    let [recipe] = design.refs_of(selection, RECIPE)[..] else { return None };
    let tags = recipe_whole_face(design, recipe)?;
    let stored = shared.stored.get_or_init(|| (shared.faces)());
    let same = |f: &&StoredFace| f.face.tags.len() == tags.len() && tags.iter().all(|t| f.face.tags.contains(t));
    stored.iter().filter(same).find_map(|f| match &f.face.surface {
        Some(Surface::Cone { radius, ratio, sine, .. }) if *sine == 0.0 && *ratio == 1.0 => Some(radius.abs()),
        _ => None,
    })
}

/// The centre and the radius (mm) of the copy `id` of a round edge.
pub(super) fn rim(design: &Design, id: u64) -> Option<([f64; 3], f64)> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    c.take(2)?;
    let [centre, _, _] = [f64s::<3>(&mut c)?, f64s::<3>(&mut c)?, f64s::<3>(&mut c)?];
    let [radius] = f64s::<1>(&mut c)?;
    Some((centre.map(|x| x * MM), radius * MM))
}

/// The construction axes of a component as they are read: each written one's name, by its axis
/// object.
#[derive(Default)]
pub(super) struct Axes {
    names: HashMap<u64, String>,
}

/// Finds a sketch curve by its sketch's object and its number in it: the sketch's name and the
/// curve's id as they are written.
pub(super) type Drawn<'a> = &'a dyn Fn(u64, u64) -> Option<(String, String)>;

impl Axes {
    /// What the selection `selection` says a line follows, in the coordinates it is in; `None`: an
    /// origin axis.
    pub fn rod(&self, design: &Design, shared: &Shared, selection: u64, drawn: Drawn) -> Option<Rod> {
        if design.group(selection) == PLANE_SELECTION {
            if !design.refs_of(selection, PLANE_NAME).is_empty() {
                return match axis_named(design, selection) {
                    Some(o) if self.names.contains_key(&o) => Some(Rod::Axis(self.names[&o].clone())),
                    Some(o) if !design.of(WORK_AXIS).into_iter().any(|a| design.refs_of(a, AXIS_LINE).contains(&o)) => None,
                    _ => Some(Rod::Fixed),
                };
            }
            let line = || {
                let (sketch, number) = sketch_pick(design, line_selection(design, selection)?.0)?;
                drawn(sketch, number)
            };
            return Some(line().map_or(Rod::Fixed, |(sketch, curve)| Rod::Line { sketch, curve }));
        }
        let told = || {
            if design.group(selection) != FACES_PROFILE {
                return None;
            }
            if let Some(radius) = cylinder(design, shared, selection) {
                return Some(Rod::Face(radius));
            }
            let copy = selection_copy(design, selection, true)?;
            match design.group(copy) {
                STRAIGHT_EDGE => Some(Rod::Edge),
                CIRCULAR_EDGE => rim(design, copy).map(|(centre, radius)| Rod::Rim(centre, radius)),
                _ => None,
            }
        };
        Some(told().unwrap_or(Rod::Fixed))
    }

    pub fn written(&mut self, design: &Design, f: u64, name: &str) {
        self.names.extend(design.refs_of(f, AXIS_LINE).first().map(|o| (*o, name.to_string())));
    }

    /// The construction axis `f` and what it follows; `None`: where it lies is not read.
    pub fn read(&self, design: &Design, shared: &Shared, component: u64, f: u64, planes: &planes::Planes, known: &Known) -> Option<(Line, Option<Rod>)> {
        let line = axis_object(design, *design.refs_of(f, AXIS_LINE).first()?)?;
        let mut picks: Vec<u64> = Vec::new();
        for r in design.refs(f) {
            if [FACES_PROFILE, PLANE_SELECTION].contains(&design.group(r)) && !picks.contains(&r) {
                picks.push(r);
            }
        }
        let rod = match picks[..] {
            [one] => self.rod(design, shared, one, known.drawn),
            [a, b] => self.pointed(design, shared, component, [a, b], &line, planes, known).or_else(|| planes.each(design, shared, component, [a, b]).and_then(|mut both| {
                let way = cross(normal(&both[0].plane), normal(&both[1].plane));
                let length = dot(way, way).sqrt();
                let holds = |b: &Base| on_plane(&b.plane, &line);
                if length < 1e-6 || !both.iter().all(holds) {
                    return None;
                }
                if dot(way, line[1]) < 0.0 {
                    both.reverse();
                }
                Some(Rod::Planes(Box::new(both)))
            })).or(Some(Rod::Fixed)),
            _ => Some(Rod::Fixed),
        };
        Some((line, rod.map(|r| if matches!(r, Rod::Rim(..) | Rod::Axis(_)) { Rod::Fixed } else { r })))
    }
}

impl Axes {
    /// The construction axis `line` made from a face or plane and a point, or from two points.
    fn pointed(&self, design: &Design, shared: &Shared, component: u64, [a, b]: [u64; 2], line: &Line, planes: &planes::Planes, known: &Known) -> Option<Rod> {
        let point = |s: u64| picks::point(design, s, known).filter(|p| on(line, p.1));
        if let (Some(from), Some(to)) = (point(a), point(b)) {
            let way = dot(along(to.1, -1.0, from.1), line[1]);
            return (way.abs() > 1e-6).then(|| Rod::Points(Box::new(if way > 0.0 { [from.0, to.0] } else { [to.0, from.0] })));
        }
        [(a, b), (b, a)].into_iter().find_map(|(face, end)| {
            let (through, _) = point(end)?;
            let [base] = planes.each(design, shared, component, [face])?;
            // SolidCraft's axis runs the way the face looks
            (dot(normal(&base.plane), line[1]) > 1.0 - 1e-9).then(|| Rod::Normal(Box::new(base), through))
        })
    }
}

/// Whether the line `l` lies in the plane `p`.
fn on_plane(p: &planes::Frame, l: &Line) -> bool {
    dot(normal(p), l[1]).abs() < 1e-9 && dot(along(l[0], -1.0, p[0]), normal(p)).abs() < 1e-5
}

#[cfg(test)]
mod tests {
    use super::planes::tests::{feature, plain};
    use super::*;

    #[test]
    fn a_pattern_turns_about_the_bore_it_was_picked_on_to_both_sides() {
        let h = plain("xsym");
        let place = h.features.len() - 1;
        assert_eq!(h.rods.values().collect::<Vec<_>>(), [&Rod::Face(5.0)]);
        assert_eq!(h.asks_axle(place), (false, true));
        let written = h.written(5, 1);
        let pattern = &written[place]["pattern"];
        assert_eq!((&pattern["alignment"], &pattern["reversed"], pattern.get("axis_ref")), (&json!("center"), &json!(true), None));
        // the bore in SolidCraft, among a face that is not round about it
        let faces = json!([{ "body": "Body1", "faces": [
            { "name": "F1:side:c1", "point": [25.0, 15.0, 5.0], "cylinder": { "axis": [0.0, 0.0, -1.0], "origin": [20.0, 15.0, 10.0], "radius": 5.0 } },
            { "name": "F1:side:c2", "point": [45.0, 15.0, 5.0], "cylinder": { "axis": [0.0, 0.0, 1.0], "origin": [40.0, 15.0, 10.0], "radius": 5.0 } },
        ] }]);
        let axle = h.axle_in(place, &faces).unwrap();
        assert_eq!((axle.name.as_str(), axle.way), ("F1:side:c1", [0.0, 0.0, -1.0]));
        let mut follows = h.clone();
        follows.axles.insert(place, Axle { name: "F@1:side:c1".into(), ..axle });
        assert!(follows.follows_planes() && !follows.with_planes_fixed().follows_planes());
        let written = follows.written(5, 1);
        assert_eq!(written[place]["pattern"]["axis_ref"], json!({ "type": "face", "at": [25.0, 15.0, 5.0], "name": "F6:side:c1" }));
    }

    #[test]
    fn a_construction_axis_stands_where_its_planes_meet() {
        let h = plain("xtwo");
        let written = h.written(5, 1);
        let axis = feature(&written, "EjeDeObra1");
        let on = |of: u64| json!({ "type": "plane", "plane": { "type": "construction", "feature": of } });
        assert_eq!(axis["def"], json!({ "type": "two_planes", "a": on(9), "b": on(10) }));
        assert_eq!(written.last().unwrap()["pattern"]["axis_feature"], axis["id"]);
    }

    #[test]
    fn a_revolve_to_both_sides_keeps_an_angle_for_each_and_its_sketch_line() {
        let written = plain("rvsym").written(5, 1);
        let turn = written.last().unwrap();
        assert_eq!((&turn["angle"], &turn["angle2"]), (&json!("d6"), &json!("d7")));
        assert_eq!(turn["axis"], json!({ "type": "sketch_line", "curve": "l1" }));
    }

    #[test]
    fn a_picked_line_turns_the_way_of_its_longest_part() {
        assert_eq!(upward([0.0, 0.0, -1.0]), Some([0.0, 0.0, 1.0]));
        assert_eq!(upward([0.6, -0.8, 0.0]), Some([-0.6, 0.8, 0.0]));
        // which is the longest hangs on rounding
        assert_eq!(upward([0.5f64.sqrt(), -0.5f64.sqrt(), 0.0]), None);
    }
}
