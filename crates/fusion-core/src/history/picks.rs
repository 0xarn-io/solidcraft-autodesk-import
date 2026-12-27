//! What construction planes and axes are made from besides planes and faces: corners, edges,
//! curves and points (docs/fusion/MAPPING.md "Construction planes").

use super::axes::{upward, Axes, Drawn, Line};
use super::planes::{along, normal, turn_between, Base, Frame, Hang};
use super::*;

/// A point or a line a construction plane or axis was made from.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    /// A corner of a body (mm).
    Corner([f64; 3]),
    /// A point of a sketch, by the sketch's name, the point's id in it and its place there.
    Drawn { sketch: String, id: String, at: V2 },
    /// A construction point, by the name of its feature.
    Point(String),
    /// The component's origin.
    Origin,
    /// A straight edge, a line or curve of a sketch, or an axis.
    Along(Reed),
}

/// The ways to make a plane that name points and lines only.
#[derive(Debug, Clone, PartialEq)]
pub enum Made {
    /// Through three points, each with its place (mm).
    Points(Box<[(Pick, [f64; 3]); 3]>),
    /// Through two lines, each with a point of it and its direction, as it runs in the file.
    Lines(Box<[(Reed, Line); 2]>),
    /// Across a straight edge or a curve at the share `share` of its length, an expression: at
    /// the point `at` (mm); `way`: the direction there in which the share counts. `back`: SolidCraft's curve runs the
    /// other way.
    Path { on: Reed, at: [f64; 3], way: [f64; 3], share: String, back: bool },
}

/// What the reader of construction planes and axes finds other features' geometry by.
pub(super) struct Known<'a> {
    pub drawn: Drawn<'a>,
    /// A sketch's point by the sketch's object and its number in it.
    pub mark: &'a dyn Fn(u64, u64) -> Option<Seat>,
    /// A construction point's name by its place object.
    pub made: &'a dyn Fn(u64) -> Option<String>,
    /// Where a sketch curve, by the sketch's object and its number, is at a share of its length
    /// (mm) and which way it runs there, as it is written.
    pub at: &'a dyn Fn(u64, u64, f64) -> Option<Line>,
}

/// The direction of x SolidCraft gives a plane square to a line of the direction `n`: level, or
/// on a plane that is nearly level itself the world's x laid into it.
fn level(n: [f64; 3]) -> [f64; 3] {
    match n[2].abs() > 0.9 {
        true => unit(along([1.0, 0.0, 0.0], -n[0], n)),
        false => unit([-n[1], n[0], 0.0]),
    }
}

/// The normal SolidCraft gives the plane through two lines.
fn across(a: &Line, b: &Line) -> [f64; 3] {
    let n = cross(a[1], b[1]);
    match dot(n, n).sqrt() > 1e-6 {
        true => n,
        false => cross(a[1], along(b[0], -1.0, a[0])),
    }
}

impl History {
    /// The points and lines the construction plane or axis at `place` is made from.
    fn picked(&self, place: usize) -> Vec<Pick> {
        match &self.features[place] {
            Feature::Plane { how: How::Made(made), .. } => match made {
                Made::Points(all) => all.iter().map(|p| p.0.clone()).collect(),
                Made::Lines(both) => both.iter().map(|l| Pick::Along(l.0.clone())).collect(),
                Made::Path { on, .. } => vec![Pick::Along(on.clone())],
            },
            Feature::Axis { name, .. } => match self.rods.get(name) {
                Some(Rod::Normal(_, through)) => vec![through.clone()],
                Some(Rod::Points(both)) => both.to_vec(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// Whether the edges in front of the construction plane or axis at `place` have to be known.
    pub(super) fn asks_tips(&self, place: usize) -> bool {
        let open = |(k, p): (usize, &Pick)| matches!(p, Pick::Corner(_) | Pick::Along(Reed::Edge(_))) && !self.tips.contains_key(&(place, k));
        self.picked(place).iter().enumerate().any(open)
    }

    /// The edges of what it is made from in the answer `around`, by its number: those that end in
    /// a corner, or the edge.
    pub(super) fn tips_in(&self, place: usize, around: &Value) -> Vec<(usize, Vec<Axle>)> {
        let edges = |(k, p): (usize, &Pick)| {
            let found = match p {
                _ if self.tips.contains_key(&(place, k)) => None,
                Pick::Corner(at) => dimensions::edges_at(*at, around),
                Pick::Along(Reed::Edge(line)) => dimensions::edge_along(line, around).map(|e| vec![e]),
                _ => None,
            };
            Some((k, found?))
        };
        self.picked(place).iter().enumerate().filter_map(edges).collect()
    }

    /// The `k`th of what the feature at `place` is made from as SolidCraft names it.
    pub(super) fn pick_told(&self, (place, k): (usize, usize), pick: &Pick, first: u64) -> Option<Value> {
        let tips = self.tips.get(&(place, k));
        let feature = |is: &dyn Fn(&Feature) -> bool| self.features[..place].iter().position(is).map(|at| first + at as u64);
        Some(match pick {
            Pick::Corner(at) => {
                let mut edges: Vec<String> = tips?.iter().map(|e| dimensions::numbered(&e.name, first)).collect();
                edges.sort_unstable();
                json!({ "type": "vertex", "at": at.map(num), "edges": edges })
            }
            Pick::Drawn { sketch, id, at } => json!({ "type": "sketch_point", "sketch": first + self.point_in(place, sketch, id, at)? as u64, "point": id }),
            Pick::Point(point) => json!({ "type": "construct_point", "feature": feature(&|f| matches!(f, Feature::Point { name, .. } if name == point))? }),
            Pick::Origin => json!({ "type": "point", "p": [0.0, 0.0, 0.0] }),
            Pick::Along(Reed::Edge(_)) => {
                let edge = tips?.first()?;
                json!({ "type": "edge", "at": edge.at, "name": dimensions::numbered(&edge.name, first) })
            }
            Pick::Along(Reed::Curve { sketch, curve }) => json!({ "type": "sketch_curve", "sketch": feature(&|f| matches!(f, Feature::Sketch { name, .. } if name == sketch))?, "curve": curve }),
            Pick::Along(Reed::Axis(axis)) => json!({ "type": "axis", "feature": feature(&|f| matches!(f, Feature::Axis { name, .. } if name == axis))? }),
            Pick::Along(Reed::World(axis)) => json!({ "type": "world", "axis": axis }),
        })
    }

    /// The construction plane `made` at `place`, which lies as `plane`, as SolidCraft saves it: with
    /// the normal of `plane` and SolidCraft's own origin and axes. `None`: it stands where the
    /// file has it.
    pub(super) fn made_written(&self, place: usize, plane: &Frame, made: &Made, first: u64) -> Option<Value> {
        let told = |k: usize, pick: &Pick| self.pick_told((place, k), pick, first);
        // the way SolidCraft's edge runs, which may be the other one
        let running = |k: usize, line: &Line| self.tips.get(&(place, k)).and_then(|t| t.first()).map_or(line[1], |edge| edge.way);
        let (own, n) = match made {
            Made::Points(all) => {
                let [a, b, c] = [0, 1, 2].map(|k| all[k].1);
                let sides = [told(0, &all[0].0)?, told(1, &all[1].0)?, told(2, &all[2].0)?];
                (json!({ "type": "three_points", "a": sides[0], "b": sides[1], "c": sides[2] }), cross(along(b, -1.0, a), along(c, -1.0, a)))
            }
            Made::Lines(both) => {
                let line = |k: usize| [both[k].1[0], running(k, &both[k].1)];
                let side = |k: usize| told(k, &Pick::Along(both[k].0.clone()));
                (json!({ "type": "two_edges", "a": side(0)?, "b": side(1)? }), across(&line(0), &line(1)))
            }
            Made::Path { on, way, share, back, .. } => {
                let back = match on {
                    Reed::Edge(line) => dot(running(0, line), *way) < 0.0,
                    _ => *back,
                };
                let share = if back { format!("1 - ({share})") } else { share.clone() };
                (json!({ "type": "along_path", "path": told(0, &Pick::Along(on.clone()))?, "t": share }), way.map(|c| if back { -c } else { c }))
            }
        };
        Some(if dot(n, normal(plane)) < 0.0 { json!({ "type": "flipped", "base": own }) } else { own })
    }

    /// The construction plane at `at` with the file's origin and axes. On a plane across a path
    /// they start where SolidCraft's do; else at the component's origin laid into the plane, which the
    /// two features behind it tell ([`helpers`]).
    pub(super) fn framed(&self, at: usize, first: u64) -> Option<Value> {
        let Feature::Plane { name, plane, how } = &self.features[at] else { return None };
        if let How::Made(made @ Made::Path { on, at: start, way, .. }) = how {
            let off = along(plane[0], -1.0, *start);
            (dot(off, off).sqrt() < 1e-5).then_some(())?;
            let own = json!({ "type": "construction", "feature": first + at as u64 });
            let n = normal(plane);
            let against = self.made_written(at, plane, made, first)?["type"] == "flipped";
            let turn = num(turn_between(level(n.map(|c| if against { -c } else { c })), plane[1], n).to_degrees());
            if turn == 0.0 {
                return Some(own);
            }
            if (turn.abs() - 180.0).abs() < 1e-6 {
                return Some(json!({ "type": "flipped", "about_y": true, "base": { "type": "flipped", "base": own } }));
            }
            // about the edge, the way SolidCraft turns about one; an arc is no line to turn about
            let straight = matches!(on, Reed::Edge(_)) || matches!(on, Reed::Curve { sketch, curve } if self.is_line(at, sketch, curve));
            let turn = if dot(upward(*way).filter(|_| straight)?, n) < 0.0 { -turn } else { turn };
            let line = self.pick_told((at, 0), &Pick::Along(on.clone()), first)?;
            return Some(json!({ "type": "at_angle", "angle": format!("{turn} deg"), "axis_dir": n.map(num), "axis_origin": start.map(num), "base": own, "line": line }));
        }
        let (Some(Feature::Axis { name: axis, .. }), Some(Feature::Point { .. })) = (self.features.get(at + 1), self.features.get(at + 2)) else { return None };
        if !matches!(self.rods.get(axis), Some(Rod::Normal(base, Pick::Origin)) if base.on.as_ref() == Some(&Hang::Plane(name.clone()))) {
            return None;
        }
        let line = json!({ "type": "axis", "feature": first + at as u64 + 1 });
        let square = json!({ "type": "square_to_line", "line": line, "point": { "type": "construct_point", "feature": first + at as u64 + 2 } });
        let n = normal(plane);
        Some(match num(turn_between(level(n), plane[1], n).to_degrees()) {
            0.0 => square,
            turn => json!({ "type": "at_angle", "angle": format!("{turn} deg"), "axis_dir": n.map(num), "axis_origin": [0.0, 0.0, 0.0], "base": square, "line": line }),
        })
    }

    fn is_line(&self, place: usize, sketch: &str, curve: &str) -> bool {
        let line = |c: &Value| c["id"] == curve && c["type"] == "line";
        self.features[..place].iter().any(|f| matches!(f, Feature::Sketch { name, sketch: s, .. } if name == sketch && s["curves"].as_array().is_some_and(|c| c.iter().any(line))))
    }
}

/// Whether the file's axes on a plane so made do not stay where they are on it when it changes.
pub(super) fn slides(how: &How) -> bool {
    match how {
        How::Made(made) => !matches!(made, Made::Path { .. }),
        How::Angle { axis, .. } => {
            let off = cross(axis[0], axis[1]);
            dot(off, off).sqrt() > 1e-6
        }
        _ => false,
    }
}

/// The normal of the construction plane `name` through the component's origin and the point where
/// it goes through the plane, as the features SolidCraft finds the file's axes on the plane by
/// ([`History::framed`]), with what they follow; `None`: the file's axes do not start there.
pub(super) fn helpers(name: &str, plane: &Frame, unique: &mut dyn FnMut(String) -> String) -> Option<(Feature, Rod, Feature, Spot)> {
    let n = normal(plane);
    let foot = n.map(|c| num(c * dot(plane[0], n)));
    (dot(along(foot, -1.0, plane[0]), along(foot, -1.0, plane[0])).sqrt() < 1e-5).then_some(())?;
    let base = || Box::new(Base { plane: *plane, on: Some(Hang::Plane(name.to_string())) });
    let axis = unique(format!("{name} normal"));
    let spot = Spot::Pierce(Reed::Axis(axis.clone()), base());
    let point = Feature::Point { name: unique(format!("{name} origin")), at: foot };
    Some((Feature::Axis { name: axis, line: [[0.0; 3], n.map(num)] }, Rod::Normal(base(), Pick::Origin), point, spot))
}

/// The point the selection `selection` names and where it lies (mm).
pub(super) fn point(design: &Design, selection: u64, known: &Known) -> Option<(Pick, [f64; 3])> {
    if design.group(selection) == PLANE_SELECTION && !design.refs_of(selection, PLANE_NAME).is_empty() {
        let (object, at) = points::point_named(design, selection)?;
        if let Some(name) = (known.made)(object) {
            return Some((Pick::Point(name), at));
        }
        let work = design.of(points::WORK_POINT).into_iter().any(|p| design.refs_of(p, points::POINT_PLACE).contains(&object));
        return (!work && at == [0.0; 3]).then_some((Pick::Origin, at));
    }
    if design.group(selection) == PLANE_SELECTION {
        let (sketch, number) = holes::point_pick(design, selection)?;
        let Seat::Point { sketch, id, at } = (known.mark)(sketch, number)? else { return None };
        return Some((Pick::Drawn { sketch, id, at }, picked_point(design, selection)?.map(num)));
    }
    let copy = selection_copy(design, selection, true).filter(|c| design.group(*c) == POINT_COPY)?;
    let d = design.bytes(copy);
    let at = copied_point(d, structure::header(d, copy)?.1)?.map(num);
    Some((Pick::Corner(at), at))
}

/// The line the selection `selection` names: a point of it and its direction, times its length
/// for an edge or a sketch's line.
fn line(design: &Design, shared: &Shared, selection: u64, axes: &Axes, known: &Known) -> Option<(Reed, Line)> {
    match axes.rod(design, shared, selection, known.drawn) {
        None => {
            let axis = axes::world(design, selection)?;
            let k = ["X", "Y", "Z"].iter().position(|a| *a == axis)?;
            Some((Reed::World(axis), [[0.0; 3], [0, 1, 2].map(|c| f64::from(u8::from(c == k)))]))
        }
        Some(Rod::Edge) => {
            let (start, way) = straight_copy(design, selection_copy(design, selection, true)?)?;
            let [start, way] = [start, way].map(|v| v.map(|x| num(x * MM)));
            Some((Reed::Edge([start, unit(way).map(num)]), [start, way]))
        }
        Some(Rod::Line { sketch, curve }) => {
            let (object, number) = sketch_pick(design, line_selection(design, selection)?.0)?;
            let [from, to] = [(known.at)(object, number, 0.0)?, (known.at)(object, number, 1.0)?];
            let straight = dot(from[1], to[1]) > 1.0 - 1e-9;
            straight.then(|| (Reed::Curve { sketch, curve }, [from[0], along(to[0], -1.0, from[0])]))
        }
        _ => None,
    }
}

/// How the plane `own` of the kind `kind` was made from the selections `picks`; `share`: the
/// value of its place along a path.
pub(super) fn made(design: &Design, shared: &Shared, kind: u32, own: &Frame, picks: &[u64], share: Option<f64>, (axes, known): (&Axes, &Known)) -> Option<Made> {
    let n = normal(own);
    let holds = |p: [f64; 3]| dot(along(p, -1.0, own[0]), n).abs() < 1e-5;
    match (kind, picks) {
        (6, [a, b, c]) => {
            let all = [point(design, *a, known)?, point(design, *b, known)?, point(design, *c, known)?];
            all.iter().all(|p| holds(p.1)).then(|| Made::Points(Box::new(all)))
        }
        (5, [a, b]) => {
            let both = [line(design, shared, *a, axes, known)?, line(design, shared, *b, axes, known)?];
            let lies = |l: &Line| holds(l[0]) && dot(unit(l[1]), n).abs() < 1e-7;
            both.iter().all(|l| lies(&l.1)).then(|| Made::Lines(Box::new(both)))
        }
        (8, [one]) => {
            let share = share.filter(|s| (-1e-9..=1.0 + 1e-9).contains(s))?;
            let there = |at: &Line| holds(at[0]) && dot(unit(at[1]), n).abs() > 1.0 - 1e-9;
            if let Some((sketch, number)) = line_selection(design, *one).and_then(|l| sketch_pick(design, l.0)) {
                let (name, curve) = (known.drawn)(sketch, number)?;
                let on = Reed::Curve { sketch: name, curve };
                let at = |share: f64| (known.at)(sketch, number, share).filter(there);
                let told = |at: Line, back: bool| Made::Path { on: on.clone(), at: at[0], way: at[1].map(|c| if back { -c } else { c }), share: String::new(), back };
                return at(share).map(|a| told(a, false)).or_else(|| at(1.0 - share).map(|a| told(a, true)));
            }
            let (on, [start, way]) = line(design, shared, *one, axes, known).filter(|l| matches!(l.0, Reed::Edge(_)))?;
            let at = |share: f64| along(start, share, way);
            let back = !there(&[at(share), way]);
            let place = at(if back { 1.0 - share } else { share });
            there(&[place, way]).then(|| Made::Path { on, at: place, way: unit(way).map(|c| if back { -c } else { c }), share: String::new(), back: false })
        }
        _ => None,
    }
}

/// The point where a sketch curve `piece` in the plane `plane` is at the share `share` of its
/// length and its direction there, as SolidCraft runs it: an arc always counter-clockwise.
pub(super) fn at_share(piece: &Piece, plane: &Frame, share: f64) -> Option<Line> {
    let ccw = match piece {
        Piece::Arc { sweep, .. } if *sweep < 0.0 => piece.reversed(),
        _ => piece.clone(),
    };
    // the share of a spline's length is known at its ends alone, and a circle has no first point
    if full(&ccw) || !matches!(ccw, Piece::Line(..) | Piece::Arc { .. }) && share != 0.0 && share != 1.0 {
        return None;
    }
    let p = ccw.at(share);
    let way = match ccw {
        Piece::Line(a, b) => [b[0] - a[0], b[1] - a[1]],
        Piece::Arc { c, .. } => [c[1] - p[1], p[0] - c[0]],
        _ => {
            // straight to a point close by: exact enough to tell the plane's side, not to be it
            let (a, b) = (ccw.at((share - 1e-7).max(0.0)), ccw.at((share + 1e-7).min(1.0)));
            [b[0] - a[0], b[1] - a[1]]
        }
    };
    let laid = |v: V2, from: [f64; 3]| along(along(from, v[0], plane[1]), v[1], plane[2]);
    Some([laid(p, plane[0]), unit(laid(way, [0.0; 3]))])
}

#[cfg(test)]
mod tests {
    use super::planes::tests::{feature, plain};
    use super::*;

    /// The history of a plain design with every corner and edge it asks for named.
    fn named(file: &str) -> History {
        let mut h = plain(file);
        for place in 0..h.features.len() {
            for (k, pick) in h.picked(place).into_iter().enumerate() {
                let edge = |name: &str, at: [f64; 3], way: [f64; 3]| Axle { at, name: name.into(), way };
                let edges = match pick {
                    Pick::Corner(at) => vec![edge("F@1:side:l1|F@1:start", at, [1.0, 0.0, 0.0]), edge("F@1:side:l4|F@1:start", at, [0.0, 1.0, 0.0])],
                    // SolidCraft's edge may run against the file's
                    Pick::Along(Reed::Edge([at, way])) => vec![edge("F@1:side:l1|F@1:top", at, way.map(|c| -c))],
                    _ => continue,
                };
                h.tips.insert((place, k), edges);
            }
        }
        h
    }

    #[test]
    fn a_plane_through_three_corners_follows_them_and_its_sketch_the_origin() {
        let bare = plain("plpts");
        let place = bare.features.iter().position(|f| matches!(f, Feature::Plane { .. })).unwrap();
        assert!(bare.asks_tips(place));
        assert_eq!(bare.written(5, 1)[place]["plane"]["type"], "custom");
        let h = named("plpts");
        assert!(!h.asks_tips(place) && h.follows_planes());
        let written = h.written(5, 1);
        let plane = &feature(&written, "PlanoDeObra1")["plane"];
        assert_eq!((&plane["type"], &plane["a"]["type"], &plane["b"]["at"]), (&json!("three_points"), &json!("vertex"), &json!([60.0, 0.0, 0.0])));
        assert_eq!(plane["a"]["edges"], json!(["F6:side:l1|F6:start", "F6:side:l4|F6:start"]));
        // the origin laid into the plane, by an axis and a point that are not shown
        assert_eq!(feature(&written, "PlanoDeObra1 normal")["def"]["type"], "normal_to_face");
        assert_eq!(feature(&written, "PlanoDeObra1 origin")["def"]["type"], "edge_and_plane");
        assert_eq!(feature(&written, "Boceto2")["plane"], json!({ "type": "square_to_line", "line": { "type": "axis", "feature": 8 }, "point": { "type": "construct_point", "feature": 9 } }));
        assert!(h.bulbs.iter().any(|b| b.name == "PlanoDeObra1 normal" && !b.shown) && h.bulbs.iter().any(|b| b.name == "PlanoDeObra1 origin" && !b.shown));
        assert!(!h.with_planes_fixed().follows_planes());
    }

    #[test]
    fn a_sketch_slides_on_a_plane_that_turns_beside_the_origin() {
        let written = plain("plang").written(5, 1);
        assert_eq!(feature(&written, "PlanoDeObra1")["plane"]["type"], "at_angle");
        assert_eq!(feature(&written, "Boceto2")["plane"]["type"], "square_to_line");
        // about a line through the origin it stays where it is on the plane
        let base = || Base { plane: [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], on: None };
        let turned = |at: [f64; 3]| How::Angle { base: base(), axis: [at, [1.0, 0.0, 0.0]], angle: "d1".into(), edge: false };
        assert!(slides(&turned([5.0, 0.0, 10.0])) && !slides(&turned([5.0, 0.0, 0.0])) && !slides(&How::Fixed));
    }

    #[test]
    fn a_plane_through_two_edges_looks_the_way_the_file_says() {
        let h = named("pledges");
        let place = h.features.iter().position(|f| matches!(f, Feature::Plane { .. })).unwrap();
        let Feature::Plane { plane, how: How::Made(Made::Lines(both)), .. } = &h.features[place] else { panic!("{:?}", h.features[place]) };
        let n = across(&[both[0].1[0], both[0].1[1].map(|c| -c)], &[both[1].1[0], both[1].1[1].map(|c| -c)]);
        let written = &h.written(5, 1)[place]["plane"];
        assert_eq!(written["type"] == "flipped", dot(n, normal(plane)) < 0.0);
        // lines that cross: by their directions; beside each other: from one to the other
        let x = [[0.0; 3], [1.0, 0.0, 0.0]];
        assert_eq!(across(&x, &[[5.0, 0.0, 0.0], [0.0, 1.0, 0.0]]), [0.0, 0.0, 1.0]);
        assert_eq!(across(&x, &[[0.0, 0.0, 2.0], [-1.0, 0.0, 0.0]]), [0.0, -2.0, 0.0]);
    }

    #[test]
    fn a_plane_across_an_edge_keeps_its_share_of_the_edge() {
        let written = named("plpath").written(5, 1);
        let plane = &feature(&written, "PlanoDeObra1")["plane"];
        // the edge runs the other way there
        assert_eq!((&plane["type"], &plane["base"]["type"], &plane["base"]["t"]), (&json!("flipped"), &json!("along_path"), &json!("1 - (d5)")));
        // whose own axes are the file's then
        assert_eq!(feature(&written, "Boceto2")["plane"], json!({ "type": "construction", "feature": 7 }));
        // with the edge the file's way they are a half turn off
        let mut h = named("plpath");
        h.tips.values_mut().flatten().for_each(|e| e.way = e.way.map(|c| -c));
        assert_eq!(feature(&h.written(5, 1), "Boceto2")["plane"], json!({ "type": "flipped", "about_y": true, "base": { "type": "flipped", "base": { "type": "construction", "feature": 7 } } }));
    }

    #[test]
    fn an_axis_stands_square_to_a_face_at_a_corner() {
        let h = named("xnorm");
        let axis = |f: &&Feature| matches!(f, Feature::Axis { .. });
        let place = h.features.iter().position(|f| axis(&f)).unwrap();
        let rod = &h.rods[h.features[place].name()];
        assert!(matches!(rod, Rod::Normal(_, Pick::Corner([0.0, 0.0, 10.0]))), "{rod:?}");
        // its face has no name yet
        assert!(h.axis_stays(place));
    }

    #[test]
    fn a_share_of_a_curve_counts_the_way_solidcraft_runs_it() {
        let flat = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let near = |a: Option<Line>, b: Line| a.is_some_and(|a| (0..2).all(|i| (0..3).all(|k| (a[i][k] - b[i][k]).abs() < 1e-9)));
        assert!(near(at_share(&Piece::Line([10.0, 0.0], [30.0, 0.0]), &flat, 0.25), [[15.0, 0.0, 0.0], [1.0, 0.0, 0.0]]));
        // drawn clockwise from the top: SolidCraft starts at its other end
        let arc = Piece::Arc { c: [0.0, 0.0], r: 10.0, from: PI / 2.0, sweep: -PI / 2.0 };
        assert!(near(at_share(&arc, &flat, 0.0), [[10.0, 0.0, 0.0], [0.0, 1.0, 0.0]]));
        assert!(at_share(&Piece::Arc { c: [0.0, 0.0], r: 10.0, from: 0.0, sweep: TAU }, &flat, 0.0).is_none());
    }
}
