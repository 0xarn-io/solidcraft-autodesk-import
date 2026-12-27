//! What a Move from a point to a point follows (docs/fusion/MAPPING.md "Move from a point to a point").

use super::*;

/// A point a Move starts from or goes to, as the bodies are in front of it (mm).
#[derive(Debug, Clone, PartialEq)]
pub enum Anchor {
    /// A corner of a body.
    Corner([f64; 3]),
    /// The middle of a straight edge.
    Middle([[f64; 3]; 2]),
    /// The centre of a round edge: that centre, the direction across it and the radius.
    Round([[f64; 3]; 2], f64),
    /// A point of a sketch, by the sketch's name, the point's id in it and its place there.
    Drawn { sketch: String, id: String, at: V2 },
    /// The component's origin.
    Origin,
    /// Something that is not read or has no like in SolidCraft.
    Fixed,
}

/// What SolidCraft finds such a point by.
#[derive(Debug, Clone, PartialEq)]
pub struct Hold {
    /// A point of the edge.
    pub at: [f64; 3],
    /// SolidCraft's names: of the edge, of a flat face beside it and, for a corner, of the other edge
    /// of that face there; of a round edge the round face and the flat one.
    pub names: Vec<String>,
    /// For a round edge a direction in its plane.
    pub x: [f64; 3],
}

impl Anchor {
    /// Its hold in the answer `around`.
    fn hold(&self, around: &Value) -> Option<Hold> {
        // an edge with a flat face beside it
        let beside = |edge: &Axle| dimensions::faces(&edge.name).into_iter().find(|f| names::flat(f, around)).map(str::to_string);
        match self {
            Anchor::Corner(at) => {
                let edges = dimensions::edges_at(*at, around)?;
                edges.iter().find_map(|edge| {
                    let shared = |face: &&str| names::flat(face, around);
                    dimensions::faces(&edge.name).into_iter().filter(shared).find_map(|face| {
                        let other = edges.iter().find(|o| o.name != edge.name && dimensions::faces(&o.name).contains(&face))?;
                        Some(Hold { at: edge.at, names: vec![edge.name.clone(), face.to_string(), other.name.clone()], x: [0.0; 3] })
                    })
                })
            }
            Anchor::Middle(line) => {
                let edge = dimensions::edge_along(line, around)?;
                let off = [0, 1, 2].map(|k| edge.at[k] - line[0][k]);
                let face = beside(&edge).filter(|_| dot(off, off).sqrt() < 1e-5)?;
                Some(Hold { at: edge.at, names: vec![edge.name, face], x: [0.0; 3] })
            }
            Anchor::Round(axis, radius) => {
                let edge = dimensions::edge_about(axis, *radius, around)?;
                let end = beside(&edge)?;
                let round = dimensions::faces(&edge.name).into_iter().find(|f| *f != end && names::round(f, around))?.to_string();
                Some(Hold { at: edge.at, names: vec![round, end], x: unit([0, 1, 2].map(|k| edge.at[k] - axis[0][k])) })
            }
            Anchor::Drawn { .. } | Anchor::Origin | Anchor::Fixed => None,
        }
    }

    fn held(&self) -> bool {
        !matches!(self, Anchor::Drawn { .. } | Anchor::Origin | Anchor::Fixed)
    }
}

impl History {
    fn anchors(&self, place: usize) -> Option<&[Anchor; 2]> {
        let Feature::Move { name, .. } = &self.features[place] else { return None };
        match self.steers.get(name)? {
            Steer::Points(both) => Some(both),
            _ => None,
        }
    }

    /// Whether the edges and faces in front of the Move at `place` have to be known.
    pub(super) fn asks_anchors(&self, place: usize) -> bool {
        self.anchors(place).is_some_and(|both| !both.contains(&Anchor::Fixed) && (0..2).any(|k| both[k].held() && !self.holds.contains_key(&(place, k))))
    }

    /// What the points of the Move at `place` are found by in the answer `around`, by their
    /// number.
    pub(super) fn holds_in(&self, place: usize, around: &Value) -> Vec<(usize, Hold)> {
        let Some(both) = self.anchors(place).filter(|_| self.asks_anchors(place)) else { return Vec::new() };
        both.iter().enumerate().filter_map(|(k, a)| Some((k, a.hold(around)?))).collect()
    }

    /// The Move at `place` as SolidCraft's Align saves it, `written` the plain Move; `None`: it goes as far as the file
    /// has it.
    pub(super) fn aligned(&self, place: usize, written: &Value, first: u64, component: u64) -> Option<Value> {
        let both = self.anchors(place)?;
        let frame = |k: usize| {
            if let Anchor::Drawn { sketch, id, at } = &both[k] {
                let at = self.point_in(place, sketch, id, at)?;
                return Some(json!({ "type": "sketch_point", "sketch": first + at as u64, "point": id }));
            }
            // `rooted` puts the occurrence in
            let on = |snap: Value| json!({ "type": "origin", "origin": { "occurrence": { "component": component }, "snap": snap } });
            if both[k] == Anchor::Origin {
                return Some(on(json!({ "type": "point", "point": [0.0, 0.0, 0.0] })));
            }
            let hold = self.holds.get(&(place, k))?;
            let name = |n: usize| dimensions::numbered(&hold.names[n], first);
            let pick = hold.at.map(num);
            let mut snap = match both[k] {
                Anchor::Round(..) => json!({ "type": "circle_center", "pick": pick, "face": name(0), "end": name(1), "x": hold.x.map(num) }),
                _ => json!({ "type": "edge", "pick": pick, "edge": name(0), "face": name(1) }),
            };
            if matches!(both[k], Anchor::Corner(_)) {
                snap["corner"] = json!(name(2));
            }
            Some(on(snap))
        };
        Some(json!({
            "type": "align", "id": written["id"], "name": written["name"], "bodies": written["bodies"], "from": [0.0, 0.0, 0.0], "to": [0.0, 0.0, 0.0],
            // shifted along x, y and z, not turned
            "axes": { "match_axes": [true, true, true, false, false, false] },
            "from_frame": frame(0)?, "to_frame": frame(1)?, "component": component,
        }))
    }

    /// Whether the feature at `place` is a Move from a point to a point that goes as far as the file has it.
    pub(super) fn move_stays(&self, place: usize) -> bool {
        self.anchors(place).is_some() && self.aligned(place, &json!({}), 0, 0).is_none()
    }
}

/// Puts the occurrence `of` gives for a component into the frames of the Align `feature`.
pub(super) fn occur(feature: &mut Value, of: &dyn Fn(u64) -> u64) {
    for key in ["from_frame", "to_frame"] {
        if let Some(component) = feature[key]["origin"]["occurrence"]["component"].as_u64() {
            feature[key]["origin"]["occurrence"] = json!(of(component));
        }
    }
}

/// Finds a sketch's point by the sketch's object and its number in it, and what a construction
/// point was made from by its place object.
pub(super) type Known<'a> = (&'a dyn Fn(u64, u64) -> Option<Seat>, &'a dyn Fn(u64) -> Option<&'a Spot>);

/// The two points of the Move `f`, which shifts its bodies `taken` by `shift` (mm).
pub(super) fn anchors(design: &Design, f: u64, taken: &[u64], shift: [f64; 3], (mark, made): Known) -> [Anchor; 2] {
    let read = || {
        let points: Vec<u64> = design.refs_of(f, HOLE_POINT);
        let [from, to] = points[..] else { return None };
        let place = |p: u64| hole_point(design, p).map(|h| h.0.map(|x| x * MM));
        let (a, b) = (place(from)?, place(to)?);
        (0..3).all(|k| (b[k] - a[k] - shift[k]).abs() < 1e-5).then_some(())?;
        let anchor = |p: u64, at: [f64; 3]| {
            direction_transform(design, p).filter(|m| alike(m, &IDENTITY))?;
            let pick = holes::selection(design, p)?;
            if design.group(pick) == PLANE_SELECTION {
                if let Some((sketch, number)) = holes::point_pick(design, pick) {
                    let Seat::Point { sketch, id, at } = mark(sketch, number)? else { return None };
                    return Some(Anchor::Drawn { sketch, id, at });
                }
                let (object, lies) = points::point_named(design, pick)?;
                return match made(object) {
                    Some(Spot::Corner) => Some(Anchor::Corner(lies)),
                    Some(Spot::Round(axis, radius)) => Some(Anchor::Round(*axis, *radius)),
                    Some(Spot::Drawn { sketch, id, at }) => Some(Anchor::Drawn { sketch: sketch.clone(), id: id.clone(), at: *at }),
                    Some(_) => None,
                    None => {
                        let work = design.of(points::WORK_POINT).into_iter().any(|p| design.refs_of(p, points::POINT_PLACE).contains(&object));
                        (!work && lies == [0.0; 3]).then_some(Anchor::Origin)
                    }
                };
            }
            let copy = selection_copy(design, pick, true)?;
            match design.group(copy) {
                POINT_COPY => Some(Anchor::Corner(at)),
                STRAIGHT_EDGE => straight_copy(design, copy).map(|(_, way)| Anchor::Middle([at, unit(way)])),
                CIRCULAR_EDGE => points::circle(design, copy).map(|(axis, radius)| Anchor::Round(axis, radius)),
                _ => None,
            }
        };
        // SolidCraft takes no goal on a body that moves
        let goal = holes::selection(design, to).map(|s| design.refs_of(s, BODY_RECORD)).unwrap_or_default();
        (!goal.iter().any(|b| taken.contains(b))).then_some(())?;
        Some([anchor(from, a)?, anchor(to, b)?])
    };
    read().unwrap_or([Anchor::Fixed, Anchor::Fixed])
}

#[cfg(test)]
mod tests {
    use super::planes::tests::{feature, plain};
    use super::*;

    #[test]
    fn a_move_from_a_corner_to_a_construction_point_follows_both() {
        let mut h = plain("mvcon");
        let place = h.features.iter().position(|f| matches!(f, Feature::Move { .. })).unwrap();
        let ends = [Anchor::Corner([100.0, 10.0, 0.0]), Anchor::Corner([50.0, 40.0, 20.0])];
        assert_eq!(h.steers.values().collect::<Vec<_>>(), [&Steer::Points(ends)]);
        assert!(h.asks_anchors(place) && h.move_stays(place) && h.follows_planes());
        // until its corners are named it goes as far as the file has it
        let name = h.steers.keys().next().unwrap().clone();
        assert_eq!(feature(&h.written(5, 1), &name)["translate"], json!(["-50 mm", "30 mm", "20 mm"]));
        let edge = |name: &str, start: [f64; 3], end: [f64; 3]| json!({ "name": name, "start": start, "mid": ([0, 1, 2].map(|k| (start[k] + end[k]) / 2.0)), "end": end, "length": 1.0 });
        let flat = |name: &str| json!({ "name": name, "plane_normal": [0.0, 0.0, 1.0], "point": [0.0, 0.0, 0.0] });
        let body = |f: &str, at: [f64; 3]| {
            let beside = |k: usize| std::array::from_fn(|i| at[i] + if i == k { 8.0 } else { 0.0 });
            let edges = [edge(&format!("{f}:a|{f}:b"), at, beside(2)), edge(&format!("{f}:a|{f}:c"), at, beside(1)), edge(&format!("{f}:b|{f}:c"), at, beside(0))];
            json!({ "body": f, "edges": edges, "faces": (["a", "b", "c"].map(|s| flat(&format!("{f}:{s}")))) })
        };
        let around = json!([body("F7", [100.0, 10.0, 0.0]), body("F6", [50.0, 40.0, 20.0])]);
        let holds = h.holds_in(place, &around);
        assert_eq!(holds.iter().map(|(k, hold)| (*k, hold.names.join(" "))).collect::<Vec<_>>(), [(0, "F7:a|F7:b F7:a F7:a|F7:c".to_string()), (1, "F6:a|F6:b F6:a F6:a|F6:c".into())]);
        h.holds = holds.into_iter().map(|(k, hold)| ((place, k), hold)).collect();
        let mut design = json!({ "features": h.written(5, 1), "occurrences": [{ "id": 3, "component": 1, "parent": 0 }] });
        rooted(&mut design);
        let written = feature(design["features"].as_array().unwrap(), &name);
        assert_eq!((&written["type"], &written["axes"]["match_axes"]), (&json!("align"), &json!([true, true, true, false, false, false])));
        assert_eq!(written["to_frame"], json!({ "type": "origin", "origin": { "occurrence": 3, "snap": { "type": "edge", "pick": [50.0, 40.0, 24.0], "edge": "F6:a|F6:b", "face": "F6:a", "corner": "F6:a|F6:c" } } }));
        assert!(!h.move_stays(place) && h.with_planes_fixed().steers.is_empty());
    }

    #[test]
    fn a_move_between_sketch_points_follows_the_sketches() {
        let h = plain("mvsketch").with_dimensions().unwrap();
        let written = h.written(5, 1);
        let moved = written.iter().find(|f| f["type"] == "align").unwrap();
        assert_eq!((&moved["from_frame"]["type"], &moved["from_frame"]["sketch"], &moved["to_frame"]["sketch"]), (&json!("sketch_point"), &json!(7), &json!(5)));
    }
}
