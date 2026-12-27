//! What a hole is placed by (docs/fusion/MAPPING.md "Where a hole stands").

use super::axes::{rim, Line};
use super::*;

/// What a hole's place is told by.
#[derive(Debug, Clone, PartialEq)]
pub enum Seat {
    /// A point of a sketch, by the sketch's name, the point's id in it and its place there.
    Point { sketch: String, id: String, at: V2 },
    /// One or two straight edges, each with the distance from it, an expression.
    Edges(Vec<(Line, String)>),
    /// The centre of a round edge: that centre and the radius (mm).
    Round([f64; 3], f64),
    /// Something that is not read or has no like in SolidCraft: it stands where the file has it.
    Fixed,
}

/// How a Move was given, where its parameters say it: beside the motion its feature holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Steer {
    /// Along the axes of the component, an expression for each.
    Shift([String; 3]),
    /// About the line by the angle, an expression.
    Turn(Line, String),
    /// From a point to a point.
    Points([Anchor; 2]),
}

/// What the Move `m` with the lengths and angles `given`, in the order of its items, is driven
/// by; the expressions stay empty. `None`: by nothing that is read.
pub(super) fn steer(design: &Design, m: &MoveRecord, given: &[&Parameter]) -> Option<(Steer, Vec<[f64; 3]>)> {
    let shift = [3, 7, 11].map(|k| m.matrix.map_or(0.0, |v| v[k]));
    let (axis, angle, _) = m.matrix.as_ref().map_or(Some(([0.0, 0.0, 1.0], 0.0, [0.0; 3])), motion)?;
    let along = || {
        let [line] = m.lines[..] else { return None };
        if !direction_transform(design, line).is_some_and(|t| alike(&t, &IDENTITY)) {
            return None;
        }
        circular_axis(design, line).map(|(p, way)| [p.map(|x| num(x * MM)), way.map(num)])
    };
    let same = |a: [f64; 3], b: [f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-7);
    match (m.kind, given) {
        (0, [x, y, z]) if angle == 0.0 && same(shift, [x.value, y.value, z.value]) => Some((Steer::Shift(Default::default()), vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])),
        (0, [far]) if angle == 0.0 => {
            let [_, way] = along()?;
            same(shift, way.map(|w| w * far.value)).then(|| (Steer::Shift(Default::default()), vec![way]))
        }
        (1, [by]) => {
            let line = along()?;
            // the axis of the matrix is the line's or its reverse, and the point of it stays
            let whole = by.value.rem_euclid(TAU);
            let read = if dot(axis, line[1]) < 0.0 { TAU - angle } else { angle };
            let off = (whole - read).abs().min(TAU - (whole - read).abs());
            let v = m.matrix?;
            let p = line[0].map(|x| x / MM);
            let moved = [0, 1, 2].map(|r| (0..3).map(|k| v[4 * r + k] * p[k]).sum::<f64>() + v[4 * r + 3]);
            (off < 1e-7 && cross(axis, line[1]).iter().all(|c| c.abs() < 1e-7) && same(moved, p)).then(|| (Steer::Turn(line, String::new()), Vec::new()))
        }
        _ => None,
    }
}

impl Steer {
    /// Takes the expressions `given`; those of a shift run along `ways`.
    pub(super) fn take(&mut self, given: &[String], ways: &[[f64; 3]]) {
        match self {
            Steer::Points(_) => {}
            Steer::Turn(_, angle) => angle.clone_from(&given[0]),
            Steer::Shift(parts) => {
                for (k, part) in parts.iter_mut().enumerate() {
                    let one = |(g, w): (&String, &[f64; 3])| match w[k] {
                        0.0 => None,
                        1.0 => Some(g.clone()),
                        c => Some(format!("({g}) * {c}")),
                    };
                    let all: Vec<String> = given.iter().zip(ways).filter_map(one).collect();
                    *part = if all.is_empty() { "0 mm".into() } else { all.join(" + ") };
                }
            }
        }
    }

    pub(super) fn expressions(&mut self) -> Vec<&mut String> {
        match self {
            Steer::Shift(all) => all.iter_mut().collect(),
            Steer::Turn(_, angle) => vec![angle],
            Steer::Points(_) => Vec::new(),
        }
    }
}

/// The point the selection `selection` picks: its sketch's object and its number in it.
pub(super) fn point_pick(design: &Design, selection: u64) -> Option<(u64, u64)> {
    let [pick] = design.refs_of(selection, POINT_PICK)[..] else { return None };
    let d = design.bytes(pick);
    let mut c = Cursor { d, p: structure::header(d, pick)?.1 };
    let named = (c.take(2)? == [0; 2]).then_some((c.u64()?, c.u64()?))?;
    (c.p == d.len()).then_some(named)
}

/// The selection that says where the hole's point `point` stands.
pub(super) fn selection(design: &Design, point: u64) -> Option<u64> {
    design.refs(point).into_iter().find(|r| [FACES_PROFILE, PLANE_SELECTION].contains(&design.group(*r)))
}

/// The numbers of the points of the sketch `sketch` that holes and construction points are put on.
pub(super) fn marked(design: &Design, sketch: u64) -> BTreeSet<u64> {
    let named = design.of(HOLE_POINT).into_iter().filter_map(|p| selection(design, p)).chain(points::selections(design));
    let picks = named.filter_map(|s| point_pick(design, s));
    picks.filter(|p| p.0 == sketch).map(|p| p.1).collect()
}

/// What the hole's points `points` stand on, one for each: `None` a place on a face, which
/// follows nothing in the file either.
pub(super) fn seats(design: &Design, h: &HoleRecord, lengths: [Option<&Parameter>; 2], drawn: &dyn Fn(u64, u64) -> Option<Seat>) -> Vec<Option<Seat>> {
    let here = |t: u64| direction_transform(design, t).is_some_and(|m| alike(&m, &IDENTITY));
    let of = |t: u64| match h.placement {
        0 => {
            let (sketch, number) = point_pick(design, selection(design, t)?)?;
            Some(drawn(sketch, number).unwrap_or(Seat::Fixed))
        }
        1 => {
            let round = || {
                let second = h.second.filter(|t| here(*t))?;
                let copy = selection_copy(design, selection(design, second)?, true)?;
                let (centre, radius) = rim(design, copy).filter(|_| design.group(copy) == CIRCULAR_EDGE)?;
                Some(Seat::Round(centre, radius))
            };
            Some(round().unwrap_or(Seat::Fixed))
        }
        _ => {
            let side = |k: usize| {
                let (start, way) = straight_edge(design, h.edges[k]?)?;
                lengths[k].filter(|p| p.value > 1e-9)?;
                let length = dot(way, way).sqrt();
                (length > 1e-9).then(|| ([start.map(|x| num(x * MM)), way.map(|x| num(x / length))], String::new()))
            };
            let given = [0, 1].into_iter().filter(|k| h.edges[*k].is_some() || h.distances[*k].is_some());
            let all: Option<Vec<_>> = given.map(side).collect();
            Some(all.filter(|a| !a.is_empty() && here(t)).map_or(Seat::Fixed, Seat::Edges))
        }
    };
    h.points.iter().map(|t| of(*t)).collect()
}

impl History {
    fn seat(&self, place: usize) -> Option<&Seat> {
        match &self.features[place] {
            Feature::Hole { name, .. } => self.seats.get(name),
            _ => None,
        }
    }

    /// Whether a hole at `place` needs no face named: its sketch point says where it starts.
    pub(super) fn held_by_point(&self, place: usize) -> bool {
        self.marked_in(place).is_some()
    }

    /// Whether the edges in front of the hole at `place` have to be known for where it stands.
    pub(super) fn asks_seat(&self, place: usize) -> bool {
        matches!(self.seat(place), Some(Seat::Edges(_) | Seat::Round(..))) && !self.grips.contains_key(&place)
    }

    /// The edges the hole at `place` is placed by, in the answer `around`.
    pub(super) fn grips_in(&self, place: usize, around: &Value) -> Option<Vec<Axle>> {
        if !self.asks_seat(place) {
            return None;
        }
        match (self.seat(place)?, &self.features[place]) {
            (Seat::Edges(all), _) => all.iter().map(|(line, _)| dimensions::edge_along(line, around)).collect(),
            (Seat::Round(centre, radius), Feature::Hole { direction, .. }) => Some(vec![dimensions::edge_about(&[*centre, *direction], *radius, around)?]),
            _ => None,
        }
    }

    /// The sketch at a place before `place` with the point its seat names.
    fn marked_in(&self, place: usize) -> Option<(usize, &str)> {
        let Some(Seat::Point { sketch, id, at }) = self.seat(place) else { return None };
        Some((self.point_in(place, sketch, id, at)?, id))
    }

    /// The place before `place` of the sketch `sketch` with its point `id` at `at`.
    pub(super) fn point_in(&self, place: usize, sketch: &str, id: &str, at: &V2) -> Option<usize> {
        let has = |p: &Value| p["id"] == json!(id) && (0..2).all(|k| p["pos"][k].as_f64().is_some_and(|x| (x - at[k]).abs() < 1e-6));
        let is = |f: &Feature| matches!(f, Feature::Sketch { name, sketch: s, .. } if name == sketch && s["points"].as_array().is_some_and(|p| p.iter().any(has)));
        self.features[..place].iter().position(is)
    }

    /// Whether the hole at `place` stays where the file has it although what it was put on may move.
    pub(super) fn seat_stays(&self, place: usize) -> bool {
        match self.seat(place) {
            None => false,
            Some(Seat::Point { .. }) => self.marked_in(place).is_none(),
            Some(_) => !self.grips.contains_key(&place),
        }
    }

    /// Writes what the holes are placed by into `out`, the features written so far.
    pub(super) fn write_seats(&self, out: &mut [Value], first: u64) {
        for place in 0..self.features.len() {
            if let Some((at, id)) = self.marked_in(place) {
                // drilled along its own direction into the face at the point
                out[place]["points"] = json!({ "sketch": first + at as u64, "ids": [id], "single": true });
                out[place].as_object_mut().map(|o| (o.remove("face_names"), o.remove("measure_from")));
                continue;
            }
            let Some(grips) = self.grips.get(&place) else { continue };
            out[place]["references"] = match self.seat(place) {
                Some(Seat::Edges(all)) => all.iter().zip(grips).map(|((_, size), g)| json!({ "edge": g.at, "distance": size })).collect(),
                Some(Seat::Round(..)) => grips.iter().map(|g| json!({ "edge": g.at, "distance": "0", "circle": { "x": "0", "y": "0" } })).collect(),
                _ => continue,
            };
            out[place]["edge_names"] = grips.iter().map(|g| dimensions::numbered(&g.name, first)).collect();
            // SolidCraft counts the depths of such a hole from the face alone
            out[place].as_object_mut().map(|o| o.remove("measure_from"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::planes::tests::{feature, plain};
    use super::*;

    #[test]
    fn holes_on_sketch_points_name_them() {
        let h = plain("hpts").with_dimensions().unwrap();
        let written = h.written(5, 1);
        let holes: Vec<&Value> = written.iter().filter(|f| f["type"] == "hole").collect();
        let at = |id: &str| json!({ "sketch": 7, "ids": [id], "single": true });
        assert_eq!(holes.iter().map(|f| f["points"].clone()).collect::<Vec<_>>(), [at("p1"), at("p2"), at("p3")]);
        assert!(holes.iter().all(|f| f.get("measure_from").is_none() && f.get("face_names").is_none()));
        // where the file has them they name none
        let fixed = h.with_planes_fixed().written(5, 1);
        assert!(fixed.iter().all(|f| f.get("points").is_none()));
    }

    #[test]
    fn a_hole_keeps_the_edges_it_is_placed_by() {
        let mut h = plain("hbore");
        let place = h.features.len() - 1;
        assert_eq!(h.seats.values().collect::<Vec<_>>(), [&Seat::Round([20.0, 15.0, 10.0], 5.0)]);
        assert!(h.asks_seat(place) && h.seat_stays(place));
        let edge = |name: &str, z: f64| json!({ "name": name, "start": [25.0, 15.0, z], "mid": [15.0, 15.0, z], "end": [25.0, 15.0, z], "length": 31.4 });
        let around = json!([{ "body": "Body1", "edges": [edge("F1:side:c1|F1:start", 0.0), edge("F1:side:c1|F1:top", 10.0)] }]);
        let grips = h.grips_in(place, &around).unwrap();
        assert_eq!(grips.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["F1:side:c1|F1:top"]);
        h.grips.insert(place, vec![Axle { name: "F@1:side:c1|F@1:top".into(), ..grips[0].clone() }]);
        assert!(!h.seat_stays(place));
        let written = h.written(5, 1);
        assert_eq!(written[place]["references"], json!([{ "edge": [15.0, 15.0, 10.0], "distance": "0", "circle": { "x": "0", "y": "0" } }]));
        assert_eq!(written[place]["edge_names"], json!(["F6:side:c1|F6:top"]));
        // two sides, each with its parameter
        let h = plain("hedgecb");
        let Some(Seat::Edges(all)) = h.seats.values().next() else { panic!("{:?}", h.seats) };
        assert_eq!(all.iter().map(|e| e.1.starts_with('d')).collect::<Vec<_>>(), [true, true]);
    }

    #[test]
    fn a_move_follows_its_parameters() {
        let moved = |file: &str| {
            let h = plain(file);
            assert!(h.losses.iter().all(|l| l.code != "move-fixed"), "{file}");
            feature(&h.written(5, 1), "Desplazar1").clone()
        };
        assert_eq!(moved("mvxyz")["translate"], json!(["d5", "d6", "d7"]));
        assert_eq!(moved("mvalong")["translate"], json!(["d5", "0 mm", "0 mm"]));
        let turned = moved("mvrot");
        assert_eq!((&turned["angle"], &turned["rotate_axis"]), (&json!("d5"), &json!([0.0, 0.0, 1.0])));
    }

    #[test]
    fn a_shift_along_a_slanting_line_is_shared_among_the_axes() {
        let mut steer = Steer::Shift(Default::default());
        steer.take(&["d5".to_string()], &[[0.6, 0.0, -0.8]]);
        assert_eq!(steer, Steer::Shift(["(d5) * 0.6".into(), "0 mm".into(), "(d5) * -0.8".into()]));
    }
}
