//! Construction planes and what hangs on them, on a face or on an origin plane
//! (docs/fusion/MAPPING.md "Construction planes").

use super::axes::Axes;
use super::picks::Made;
use super::*;

/// A plane: a point of it (mm) and two directions in it.
pub(super) type Frame = [[f64; 3]; 3];

/// The class of a construction plane, and of the plane it holds, as that of an origin plane.
pub(super) const WORK_PLANE: &str = "D869265F";
/// How far apart (mm, or in a direction's parts) two planes are the same.
const SAME: f64 = 1e-6;

/// What a plane is told by.
#[derive(Debug, Clone, PartialEq)]
pub enum Hang {
    /// A construction plane, by the name of its feature.
    Plane(String),
    /// A face of a body: a point inside it, where the file tells one.
    Face(Option<[f64; 3]>),
}

/// A plane as it lies in the file, and what it follows there; none: an origin plane.
#[derive(Debug, Clone, PartialEq)]
pub struct Base {
    pub plane: Frame,
    pub on: Option<Hang>,
}

/// What an extrude starts from or runs to that may move.
#[derive(Debug, Clone, PartialEq)]
pub struct Reach {
    pub base: Base,
    /// How far past it, an expression: from a start along the sketch's normal, to an end on the
    /// way there; empty: none.
    pub past: String,
}

/// How a construction plane was made.
#[derive(Debug, Clone, PartialEq)]
pub enum How {
    /// In a way that is not carried over: it stands where the file has it.
    Fixed,
    /// `distance`, an expression, along the normal of `base`, whose axes it has.
    Offset { base: Base, distance: String },
    /// `base` turned by `angle`, an expression, about the line through `axis`'s point in its
    /// direction.
    Angle {
        base: Base,
        axis: [[f64; 3]; 2],
        angle: String,
        /// The line is an edge of a body.
        edge: bool,
    },
    /// Half way between two faces that look away from each other.
    Middle(Box<[Base; 2]>),
    /// By points and lines.
    Made(Made),
}

/// A face a plane stands on, as SolidCraft has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Stand {
    /// A point of it.
    pub at: [f64; 3],
    pub name: String,
    pub body: String,
    /// It looks against the plane's normal.
    pub against: bool,
}

pub(super) fn normal(p: &Frame) -> [f64; 3] {
    unit(cross(p[1], p[2]))
}

pub(super) fn along(a: [f64; 3], by: f64, d: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + by * d[k])
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() <= SAME)
}

/// The plane `p` moved by `by` along its normal.
pub(super) fn shifted(p: &Frame, by: f64) -> Frame {
    [along(p[0], by, normal(p)), p[1], p[2]]
}

/// The plane `p` turned by `angle` about the line through `axis`'s point.
pub(super) fn spun(p: &Frame, axis: &[[f64; 3]; 2], angle: f64) -> Frame {
    let (sin, cos) = angle.sin_cos();
    let turn = |v: [f64; 3]| {
        let (side, d) = (cross(axis[1], v), dot(axis[1], v) * (1.0 - cos));
        [0, 1, 2].map(|k| v[k] * cos + side[k] * sin + axis[1][k] * d)
    };
    let off = turn(along(p[0], -1.0, axis[0]));
    [along(axis[0], 1.0, off), turn(p[1]), turn(p[2])]
}

/// The axes Fusion gives a sketch on a construction plane with the normal `n` through `at`: y
/// is the world's as it falls on the plane, the origin the world's likewise.
pub(super) fn usual(at: [f64; 3], n: [f64; 3]) -> Frame {
    let up = if n[1].abs() > 1.0 - 1e-6 { [0.0, 0.0, -n[1].signum()] } else { [0.0, 1.0, 0.0] };
    let y = unit(along(up, -dot(up, n), n));
    [n.map(|c| c * dot(at, n)), cross(y, n), y]
}

/// The turn about `axis` that takes the direction `from` to `to`, both square to it.
pub(super) fn turn_between(from: [f64; 3], to: [f64; 3], axis: [f64; 3]) -> f64 {
    dot(cross(from, to), axis).atan2(dot(from, to))
}

/// The way from a plane with the normal `a` through `p` to one with the normal `b` through `q`:
/// the line they meet in (the point of it nearest the origin, its direction) and the turn about
/// it, more than 0 and less than half a turn. `None`: they are parallel.
pub(super) fn meeting(a: [f64; 3], p: [f64; 3], b: [f64; 3], q: [f64; 3]) -> Option<([[f64; 3]; 2], f64)> {
    let across = cross(a, b);
    let long = dot(across, across);
    if long < 1e-8 {
        return None;
    }
    let (da, db) = (dot(a, p), dot(b, q));
    let (u, v) = (cross(b, across), cross(across, a));
    let at = [0, 1, 2].map(|k| (da * u[k] + db * v[k]) / long);
    let axis = unit(across);
    Some(([at, axis], turn_between(a, b, axis)))
}

/// SolidCraft's own axes in a plane with the normal `n` (docs/WORKING-NOTES.md).
fn canonical(n: [f64; 3]) -> [[f64; 3]; 2] {
    let k = if n[0].abs() < 0.6 { 0 } else if n[1].abs() < 0.6 { 1 } else { 2 };
    let mut axis = [0.0; 3];
    axis[k] = 1.0;
    let u = unit(along(axis, -n[k], n));
    [u, cross(n, u)]
}

fn table(p: &Frame) -> Value {
    json!({ "origin": p[0].map(num), "x_dir": p[1].map(num), "y_dir": p[2].map(num) })
}

pub(super) fn custom(p: &Frame) -> Value {
    json!({ "type": "custom", "plane": table(p) })
}

/// The plane with the same x axis that looks the other way.
fn flipped(p: &Frame) -> Frame {
    [p[0], p[1], p[2].map(|c| -c)]
}

/// The feature that made a face, by the first place its name speaks of.
pub(super) fn maker(name: &str) -> Option<u64> {
    let digits = name.strip_prefix('F')?;
    digits[..digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len())].parse().ok()
}

/// The face `stand` with the name `name` as SolidCraft's plane `p`, which then follows it with
/// these axes.
fn on_face(p: &Frame, stand: &Stand, name: &str, component: u64) -> Value {
    let own = if stand.against { flipped(p) } else { *p };
    let [u, v] = canonical(normal(&own));
    let face = json!({
        "type": "face", "plane": table(&own), "at": stand.at, "name": name,
        "anchor": {
            "author_path": [], "component": component, "path": [],
            "coordinates": [num(dot(own[0], u)), num(dot(own[0], v))],
            "x_axis": [num(dot(own[1], u)), num(dot(own[1], v))],
            "target": {
                "body": stand.body, "certificate": { "kind": "lineage" }, "name": name.split("#[").next().unwrap_or(name),
                "origin_feature": maker(name), "point": own[0].map(num),
            },
        },
    });
    if stand.against { json!({ "type": "flipped", "base": face }) } else { face }
}

/// One of SolidCraft's origin planes with its axes, by name.
pub(super) fn origin(p: &Frame) -> Option<&'static str> {
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let all = [("XY", x, y), ("XZ", x, [0.0, 0.0, -1.0]), ("YZ", y, z)];
    all.into_iter().find(|(_, u, v)| close(p[0], [0.0; 3]) && close(p[1], *u) && close(p[2], *v)).map(|a| a.0)
}

/// A plane that follows nothing: an origin plane by its name, any other where it is.
pub(super) fn standing(p: &Frame) -> Value {
    origin(p).map_or_else(|| json!({ "type": "custom", "plane": { "origin": p[0], "x_dir": p[1], "y_dir": p[2] } }), |name| json!({ "type": "origin", "name": name }))
}

impl History {
    /// What the feature at `place` hangs on, each a place of its own in [`History::stands`].
    pub(super) fn hung(&self, place: usize) -> Vec<Base> {
        let told = |name: &str, plane: &Frame| self.hangs.get(name).map(|on| vec![Base { plane: *plane, on: Some(on.clone()) }]).unwrap_or_default();
        match &self.features[place] {
            Feature::Plane { how: How::Offset { base, .. } | How::Angle { base, .. }, .. } => vec![base.clone()],
            Feature::Plane { how: How::Middle(both), .. } => both.to_vec(),
            Feature::Sketch { name, plane, .. } => told(name, &plane.unwrap_or([[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]])),
            Feature::Mirror { name, plane, .. } | Feature::SplitFace { name, by: FaceCut::Plane(plane), .. } | Feature::Draft { name, neutral: plane, .. } => told(name, plane),
            Feature::Split { name, cut: Cut::Planes(planes), .. } if planes.len() == 1 => told(name, &planes[0]),
            Feature::Fill { planes, .. } => planes.clone(),
            Feature::Point { .. } => self.planes_met(place),
            Feature::Axis { name, .. } => match self.rods.get(name) {
                Some(Rod::Planes(both)) => both.to_vec(),
                Some(Rod::Normal(base, _)) => vec![(**base).clone()],
                _ => Vec::new(),
            },
            Feature::Extrude { name, .. } => self.reaches.get(name).into_iter().flatten().flatten().map(|r| r.base.clone()).collect(),
            _ => Vec::new(),
        }
    }

    /// The faces the feature at `place` hangs on: the number each has in [`History::hung`], the
    /// plane, a point inside the face where one is told, and whether the face may look against
    /// the plane.
    pub(super) fn faces_hung(&self, place: usize) -> Vec<(usize, Frame, Option<[f64; 3]>, bool)> {
        let strict = matches!(self.features[place], Feature::Sketch { .. } | Feature::Plane { how: How::Middle(_), .. });
        let faces = |(k, b): (usize, Base)| match b.on {
            Some(Hang::Face(at)) if !self.stands.contains_key(&(place, k)) => Some((k, b.plane, at, !strict)),
            _ => None,
        };
        self.hung(place).into_iter().enumerate().filter_map(faces).collect()
    }

    /// The plane `base`, the `k`th thing the feature at `place` hangs on, as SolidCraft's: on
    /// what it follows where that is told with these axes, or, when only the plane counts
    /// (`loose`), with others; else `None`.
    pub(super) fn followed(&self, base: &Base, (place, k): (usize, usize), loose: bool, first: u64, component: u64) -> Option<Value> {
        match base.on.as_ref()? {
            Hang::Face(_) => {
                let stand = self.stands.get(&(place, k))?;
                Some(on_face(&base.plane, stand, &dimensions::numbered(&stand.name, first), component))
            }
            Hang::Plane(name) => {
                let (at, own) = self.features[..place].iter().enumerate().find_map(|(at, f)| match f {
                    Feature::Plane { name: n, plane, .. } if n == name => Some((at, plane)),
                    _ => None,
                })?;
                if let (Feature::Plane { how: How::Made(made), .. }, false) = (&self.features[at], loose) {
                    // one that follows what it was made from has SolidCraft's own origin and axes
                    if self.made_written(at, own, made, first).is_some() {
                        return self.framed(at, first).filter(|_| close(base.plane[0], own[0]) && close(base.plane[1], own[1]) && close(base.plane[2], own[2]));
                    }
                }
                // one at an angle slides under its sketches where the line it turns about misses the origin
                if matches!(&self.features[at], Feature::Plane { how: How::Angle { .. }, .. }) && !loose && close(base.plane[0], own[0]) && close(base.plane[1], own[1]) && close(base.plane[2], own[2]) {
                    if let Some(framed) = self.framed(at, first) {
                        return Some(framed);
                    }
                }
                let plane = json!({ "type": "construction", "feature": first + at as u64 });
                let same = match loose {
                    true => dot(along(base.plane[0], -1.0, own[0]), normal(own)).abs() <= SAME && dot(normal(own), normal(&base.plane)).abs() > 1.0 - 1e-9,
                    false => close(base.plane[0], own[0]) && close(base.plane[1], own[1]),
                };
                let against = dot(normal(own), normal(&base.plane)) < 0.0;
                same.then(|| if against { json!({ "type": "flipped", "base": plane }) } else { plane })
            }
        }
    }

    /// A construction plane as SolidCraft saves it.
    pub(super) fn plane_written(&self, place: usize, plane: &Frame, how: &How, first: u64, component: u64) -> Value {
        let stood = |base: &Base| self.followed(base, (place, 0), false, first, component).unwrap_or_else(|| match origin(&base.plane) {
            Some(name) if base.on.is_none() => json!({ "type": "origin", "name": name }),
            _ => custom(&base.plane),
        });
        match how {
            How::Fixed => custom(plane),
            How::Made(made) => self.made_written(place, plane, made, first).unwrap_or_else(|| custom(plane)),
            How::Offset { base, distance } => json!({ "type": "offset", "base": stood(base), "distance": distance }),
            How::Angle { base, axis, angle, .. } => {
                let mut turned = json!({ "type": "at_angle", "angle": angle, "axis_dir": axis[1].map(num), "axis_origin": axis[0].map(num), "base": stood(base) });
                if let Some(edge) = self.axles.get(&place) {
                    turned["line"] = json!({ "type": "edge", "at": edge.at, "name": dimensions::numbered(&edge.name, first) });
                }
                turned
            }
            How::Middle(_) => {
                let Some(stands) = [0, 1].map(|k| self.stands.get(&(place, k))).into_iter().collect::<Option<Vec<_>>>() else { return custom(plane) };
                let sides = stands.iter().map(|s| json!({ "type": "face", "at": s.at, "name": dimensions::numbered(&s.name, first) })).collect::<Vec<_>>();
                let middle = json!({ "type": "midplane", "a": sides[0], "b": sides[1] });
                // SolidCraft's own axes there, turned in the plane to the file's
                let n = normal(plane);
                match num(turn_between(canonical(n)[0], plane[1], n).to_degrees()) {
                    0.0 => middle,
                    turn => json!({ "type": "at_angle", "angle": format!("{turn} deg"), "axis_dir": n.map(num), "axis_origin": [0.0, 0.0, 0.0], "base": middle }),
                }
            }
        }
    }

    /// Writes what the features that are no construction planes hang on into `out`, the
    /// features written so far.
    pub(super) fn write_hung(&self, out: &mut [Value], first: u64, component: u64) {
        for place in 0..self.features.len() {
            if let Feature::Extrude { name, more, .. } = &self.features[place] {
                self.write_reaches(&mut out[place], (place, name), more.taper.is_some(), first, component);
                continue;
            }
            let (key, loose) = match &self.features[place] {
                Feature::Sketch { .. } => ("plane", false),
                Feature::Mirror { .. } | Feature::Split { .. } | Feature::SplitFace { .. } => ("plane", true),
                Feature::Draft { .. } => ("neutral", true),
                _ => continue,
            };
            for base in self.hung(place) {
                // a sketch follows its face as it is, an anchor is for what is made from one
                if let (Feature::Sketch { .. }, Some(stand)) = (&self.features[place], self.stands.get(&(place, 0))) {
                    out[place][key] = json!({ "type": "face", "plane": table(&base.plane), "at": stand.at, "name": dimensions::numbered(&stand.name, first) });
                } else if let Some(plane) = self.followed(&base, (place, 0), loose, first, component) {
                    out[place][key] = plane;
                }
            }
        }
    }

    /// Writes what the extrude `name` at `place` starts from and runs to into `out`.
    fn write_reaches(&self, out: &mut Value, (place, name): (usize, &str), tapered: bool, first: u64, component: u64) {
        let Some(reaches) = self.reaches.get(name) else { return };
        let mut k = 0;
        // SolidCraft's names of the faces
        let mut names = [out["face_names"][0].as_str().map(String::from), None, None];
        for (side, reach) in reaches.iter().enumerate() {
            let Some(reach) = reach else { continue };
            let (key, past, length) = [("from", "start_offset", None), ("to", "to_offset", Some("distance")), ("to2", "to_offset2", Some("distance2"))][side];
            let extent = &mut out["extent"];
            if let Some(stand) = self.stands.get(&(place, k)).filter(|_| matches!(reach.base.on, Some(Hang::Face(_)))) {
                extent[key] = json!(stand.at);
                if side > 0 && !tapered {
                    extent["extend_to_face"] = json!(true);
                }
                names[[2, 0, 1][side]] = Some(dimensions::numbered(&stand.name, first));
            } else if let Some(plane) = self.followed(&reach.base, (place, k), true, first, component).or_else(|| reach.base.on.is_none().then(|| custom(&reach.base.plane))) {
                extent[key] = json!(reach.base.plane[0].map(num));
                extent[format!("{key}_ref")] = json!({ "type": "plane", "plane": plane });
            } else {
                k += 1;
                continue;
            }
            k += 1;
            if let Some(length) = length {
                extent[length] = json!("0");
            }
            if !reach.past.is_empty() {
                extent[past] = json!(reach.past);
            }
        }
        if names.iter().any(Option::is_some) {
            // one for each end told by a point, in this order; a plane has none
            let told = ["to", "to2", "from"].into_iter().zip(names).filter(|(key, _)| !out["extent"][*key].is_null() && out["extent"][format!("{key}_ref")].is_null());
            out["face_names"] = told.map(|(_, n)| n.unwrap_or_default()).collect();
        }
    }

    /// Says in the losses which features stand, end or cut where the file has them although they
    /// stand on a face or plane that may move.
    pub(super) fn tell_planes(&mut self) {
        const FIXED: &str = "planes-fixed";
        self.losses.retain(|l| l.code != FIXED);
        let still = |(k, f): (usize, &Feature)| {
            let open = match f {
                Feature::Plane { how, .. } => !self.plane_follows(k, how),
                Feature::Extrude { more: Sides { onto: Some(_), .. }, .. } => !self.faces.contains_key(&k),
                Feature::Hole { .. } => self.seat_stays(k),
                Feature::Sketch { .. } => self.hung(k).iter().any(|b| matches!(b.on, Some(Hang::Plane(_))) && self.followed(b, (k, 0), false, 0, 0).is_none()),
                Feature::Point { .. } => self.spot_stays(k),
                Feature::Move { .. } => self.move_stays(k) || self.axis_stays(k),
                _ => self.axis_stays(k),
            };
            match f {
                Feature::Move { name, .. } | Feature::Hole { name, .. } | Feature::Axis { name, .. } | Feature::Point { name, .. } | Feature::Revolve { name, .. } | Feature::Circular { name, .. } | Feature::Plane { name, .. } | Feature::Sketch { name, .. } | Feature::Extrude { name, .. } | Feature::Mirror { name, .. } | Feature::Split { name, .. } | Feature::SplitFace { name, .. } | Feature::Draft { name, .. } => (open || !self.faces_hung(k).is_empty()).then(|| format!("`{name}`")),
                _ => None,
            }
        };
        let names: Vec<String> = self.features.iter().enumerate().filter_map(still).collect();
        if !names.is_empty() {
            let message = format!("these stay where the file has them when the body, plane or axis they were made on changes: {}", names.join(", "));
            self.losses.push(Loss { code: FIXED, count: names.len(), message });
        }
    }

    /// Whether anything in it follows a construction plane, an axis or an object an extrude names.
    pub fn follows_planes(&self) -> bool {
        !self.reaches.is_empty() || self.rods.values().any(|r| *r != Rod::Fixed) || self.steers.values().any(|s| !matches!(s, Steer::Points(both) if both.contains(&Anchor::Fixed))) || self.seats.values().any(|s| *s != Seat::Fixed) || self.spots.values().any(|s| *s != Spot::Fixed) || self.hangs.values().any(|h| matches!(h, Hang::Plane(_)))
    }

    /// The same history with every plane, axis and end where the file has it.
    pub fn with_planes_fixed(&self) -> History {
        let mut out = self.clone();
        (out.reaches, out.hangs, out.stands, out.axles, out.grips, out.steers, out.holds, out.tips) = Default::default();
        out.rods.values_mut().for_each(|r| *r = Rod::Fixed);
        out.seats.values_mut().for_each(|s| *s = Seat::Fixed);
        out.spots.values_mut().for_each(|s| *s = Spot::Fixed);
        for f in &mut out.features {
            if let Feature::Plane { how, .. } = f {
                *how = How::Fixed;
            }
        }
        out
    }

    /// Whether the construction plane `how` at `place` follows what it was made from.
    pub(super) fn plane_follows(&self, place: usize, how: &How) -> bool {
        match how {
            How::Fixed => false,
            How::Middle(_) => self.stands.contains_key(&(place, 0)) && self.stands.contains_key(&(place, 1)),
            How::Made(made) => matches!(&self.features[place], Feature::Plane { plane, .. } if self.made_written(place, plane, made, 0).is_some()),
            _ => true,
        }
    }
}

/// Gives each face a plane of `design` stands on the way to its component: the occurrences from the
/// design's root down to one of it. A component without one keeps its faces, but no plane follows
/// them.
pub fn rooted(design: &mut Value) {
    let mut above: HashMap<u64, (u64, u64)> = HashMap::new();
    for o in design["occurrences"].as_array().into_iter().flatten() {
        if let (Some(id), Some(of)) = (o["id"].as_u64(), o["component"].as_u64()) {
            above.entry(of).or_insert((id, o["parent"].as_u64().unwrap_or(0)));
        }
    }
    let way = |of: u64| {
        let (mut out, mut at) = (Vec::new(), of);
        while at != 0 && out.len() <= above.len() {
            let (id, parent) = *above.get(&at)?;
            out.insert(0, id);
            at = parent;
        }
        (at == 0).then_some(out)
    };
    fn walk(v: &mut Value, way: &dyn Fn(u64) -> Option<Vec<u64>>) {
        let Value::Object(o) = v else { return };
        if let Some(of) = o.get("anchor").and_then(|a| a["component"].as_u64()) {
            match way(of) {
                Some(path) => (o["anchor"]["path"], o["anchor"]["author_path"]) = (json!(path), json!(path)),
                None => drop(o.remove("anchor")),
            }
        }
        ["plane", "neutral", "base", "def", "a", "b"].into_iter().for_each(|k| o.get_mut(k).into_iter().for_each(|v| walk(v, way)));
    }
    for f in design["features"].as_array_mut().into_iter().flatten() {
        walk(f, &way);
        shifts::occur(f, &|of| above.get(&of).map_or(0, |a| a.0));
    }
}

/// The frame and the kind of the plane object `id` of a construction plane
/// (docs/fusion/FORMAT.md "Construction planes"): mm.
pub(super) fn plane_object(design: &Design, id: u64) -> Option<(u32, Frame)> {
    let d = design.bytes(id);
    let mark = b"IntrinsicMetaTypeuint64";
    let at = d.windows(mark.len()).position(|w| w == mark)? + mark.len();
    let mut c = Cursor { d, p: at + 8 };
    let kind = c.u32()?;
    // two of the corners it is drawn with, and a byte
    c.take(17)?;
    let [o, u, v] = [f64s::<3>(&mut c)?, f64s::<3>(&mut c)?, f64s::<3>(&mut c)?];
    let right = (dot(u, u) - 1.0).abs() < 1e-9 && (dot(v, v) - 1.0).abs() < 1e-9 && dot(u, v).abs() < 1e-9 && o.iter().all(|x| x.is_finite());
    right.then(|| (kind, [o.map(|x| x * MM), u, v]))
}

/// The plane object the selection `selection` names, an origin plane's or a construction
/// plane's.
pub(super) fn plane_named(design: &Design, selection: u64) -> Option<u64> {
    let name = *design.refs_of(selection, PLANE_NAME).first()?;
    let d = design.bytes(name);
    let object = Cursor { d, p: structure::header(d, name)?.1 + 2 }.u64()?;
    (design.group(object) == ORIGIN_PLANE).then_some(object)
}

/// The planar face the selection `selection` names: a point of its plane, its outward normal,
/// and a point inside it where one is found.
fn flat_face(design: &Design, shared: &Shared, component: u64, selection: u64) -> Option<([f64; 3], [f64; 3], Option<[f64; 3]>)> {
    let inside = |(at, n): Picked| (at, n, Some(at));
    if let Ok(face) = picked_face(design, shared, component, selection) {
        return Some(inside(face));
    }
    let [recipe] = design.refs_of(selection, RECIPE)[..] else { return None };
    let tags = [recipe_whole_face(design, recipe)?];
    if let Some([face]) = copies_of(design, shared, component, &[selection], &tags).as_deref() {
        return face_point(face).ok().map(inside);
    }
    let plane = selected_plane(design, shared, Some(component), None, Some(vec![selection]), recipe_whole_face).ok()?;
    Some((plane.point, plane.normal, None))
}

/// The selection a feature names first of what it stands on.
pub(super) fn first_seat(design: &Design, f: u64) -> Option<u64> {
    design.refs(f).into_iter().find(|r| [FACES_PROFILE, PLANE_SELECTION].contains(&design.group(*r)))
}

/// An object an extrude names, as [`reached`] reads it: what it follows, how it lies, and the
/// parameter of the offset past it with whether that counts the other way.
pub(super) type Reached<'a> = (Base, Option<(&'a Parameter, bool)>);

/// The construction plane or face the object `holder` of an extrude names, when that is the plane
/// `goal`, parallel to the sketch with the normal `normal`: with the offset item `item`, which counts
/// along the plane's normal in the file and `way` along the sketch's in SolidCraft. `shown`: the
/// plane the extrude's own faces lie in there, which tells the way of an offset from a
/// plane whose side is not known.
pub(super) fn reached<'a>(
    (design, shared, component): (&Design, &Shared, u64),
    planes: &Planes,
    by_item: &HashMap<u64, &'a Parameter>,
    (goal, shown): (Option<Goal>, Option<Goal>),
    (holder, item): (Option<u64>, Option<u64>),
    (normal, way): ([f64; 3], f64),
) -> Option<Reached<'a>> {
    let Goal::Plane(plane) = goal? else { return None };
    let holder = holder?;
    transform(design, holder).filter(|t| alike(t, &IDENTITY))?;
    let square = dot(plane.normal, normal);
    if (square.abs() - 1.0).abs() > 1e-9 {
        return None;
    }
    let size = item.and_then(|i| by_item.get(&i)).copied();
    let past = match size {
        Some(p) if plane.outward => Some((p, square * way < 0.0)),
        Some(p) if p.value.abs() * MM > 1e-7 => {
            let Some(Goal::Plane(shown)) = shown else { return None };
            let gap = dot(along(shown.point, -1.0, plane.point), normal) * way;
            Some((p, [1.0, -1.0].into_iter().find(|s| (gap - s * p.value * MM).abs() < SAME)? < 0.0))
        }
        _ => None,
    };
    Some((Base { plane: usual(plane.point, plane.normal), on: planes.held(design, shared, component, holder) }, past))
}

/// The construction planes of a component as they are read: each written one's name, by its
/// plane object.
#[derive(Default)]
pub(super) struct Planes {
    names: HashMap<u64, String>,
}

/// A construction plane read from the file, before its expressions are known.
pub(super) struct Read<'a> {
    pub plane: Frame,
    pub how: How,
    /// The parameters its one expression is of, and whether it counts the other way.
    pub sizes: Vec<&'a Parameter>,
    pub against: bool,
    /// Whether a sketch or another construction plane lies on it.
    pub used: bool,
}

impl Planes {
    /// What the selection `selection` says a plane follows.
    pub fn hang(&self, design: &Design, shared: &Shared, component: u64, selection: u64) -> Option<Hang> {
        match design.group(selection) {
            FACES_PROFILE => Some(Hang::Face(flat_face(design, shared, component, selection).and_then(|f| f.2))),
            PLANE_SELECTION => self.names.get(&plane_named(design, selection)?).cloned().map(Hang::Plane),
            _ => None,
        }
    }

    /// The same of the one selection of the holder `holder`, in the feature's own component.
    pub fn held(&self, design: &Design, shared: &Shared, component: u64, holder: u64) -> Option<Hang> {
        let [selection] = listed(design, holder)?[..] else { return None };
        transform(design, holder).filter(|t| alike(t, &IDENTITY))?;
        self.hang(design, shared, component, selection)
    }

    /// What the selection `selection` says of a plane: a point of it, its normal, and the face or
    /// construction plane it is.
    fn basis(&self, design: &Design, shared: &Shared, component: u64, selection: u64) -> Option<([f64; 3], [f64; 3], Option<Hang>)> {
        if design.group(selection) == FACES_PROFILE {
            return flat_face(design, shared, component, selection).map(|(at, n, inside)| (at, n, Some(Hang::Face(inside))));
        }
        plane_named(design, selection)?;
        let (p, _) = selection_plane(design, selection)?;
        Some((p[0], normal(&p), self.hang(design, shared, component, selection)))
    }

    /// The planes the selections `picks` name.
    pub fn each<const N: usize>(&self, design: &Design, shared: &Shared, component: u64, picks: [u64; N]) -> Option<[Base; N]> {
        let of = |s: u64| self.basis(design, shared, component, s).map(|(at, n, on)| Base { plane: face_plane(at, n).map(|v| v.map(num)), on });
        picks.into_iter().map(of).collect::<Option<Vec<Base>>>()?.try_into().ok()
    }

    pub fn written(&mut self, design: &Design, f: u64, name: &str) {
        self.names.extend(design.refs_of(f, ORIGIN_PLANE).first().map(|o| (*o, name.to_string())));
    }

    /// The construction plane `f`; `None`: where it lies is not read.
    pub fn read<'a>(&self, design: &Design, shared: &Shared, component: u64, f: u64, by_item: &HashMap<u64, &'a Parameter>, by: (&Axes, &picks::Known)) -> Option<Read<'a>> {
        let object = *design.refs_of(f, ORIGIN_PLANE).first()?;
        let (kind, own) = plane_object(design, object)?;
        // with the axes of the first sketch drawn on it, which the others have too
        let holds = |p: &Frame| dot(normal(p), normal(&own)).abs() > 1.0 - 1e-9 && dot(along(p[0], -1.0, own[0]), normal(&own)).abs() < 1e-6;
        let plane = design
            .of(SKETCH_FEATURE)
            .into_iter()
            .filter(|s| first_seat(design, *s).and_then(|s| (design.group(s) == PLANE_SELECTION).then(|| plane_named(design, s))?) == Some(object))
            .filter_map(|s| sketch_frame(design, shared.sketch_of.get(&s).copied().flatten()?))
            .map(|m| [[m[3] * MM, m[7] * MM, m[11] * MM], [m[0], m[4], m[8]], [m[1], m[5], m[9]]])
            .find(holds)
            .unwrap_or_else(|| usual(own[0], normal(&own)));
        let plane = plane.map(|v| v.map(num));
        let on = |s: u64| design.group(s) == PLANE_SELECTION && plane_named(design, s) == Some(object);
        let used = design.of(SKETCH_FEATURE).into_iter().filter_map(|s| first_seat(design, s)).any(on) || design.of(WORK_PLANE).into_iter().filter(|p| *p != f).any(|p| design.refs_of(p, PLANE_SELECTION).into_iter().any(on));
        let fixed = Read { plane, how: How::Fixed, sizes: Vec::new(), against: false, used };
        let n = normal(&plane);
        let mut picks: Vec<u64> = Vec::new();
        let mut items: Vec<&Parameter> = Vec::new();
        for r in design.refs(f) {
            if [FACES_PROFILE, PLANE_SELECTION].contains(&design.group(r)) && !picks.contains(&r) {
                picks.push(r);
            }
            if let Some(p) = by_item.get(&r).filter(|p| !items.iter().any(|i| std::ptr::eq(*i, **p))) {
                items.push(p);
            }
        }
        let item = |role: &str| items.iter().copied().find(|p| p.role == role && p.value.is_finite());
        // the planes and planar faces among what it was made from: a point, the normal, the face
        // or construction plane
        let bases: Vec<([f64; 3], [f64; 3], Option<Hang>)> = picks
            .iter()
            .filter_map(|s| self.basis(design, shared, component, *s))
            .collect();
        let extra = item("ExtraOffset").filter(|p| p.value != 0.0);
        let read = match (kind, &bases[..]) {
            (1, [(at, m, on)]) => item("AlongDistance").and_then(|size| {
                let whole = dot(along(plane[0], -1.0, *at), n);
                let told = (size.value + extra.map_or(0.0, |p| p.value)) * MM;
                let against = if told.abs() < 1e-9 { dot(*m, n) < 0.0 } else { told * whole < 0.0 };
                let right = (told.abs() - whole.abs()).abs() < 1e-6 && dot(*m, n).abs() > 1.0 - 1e-9;
                let base = Base { plane: shifted(&plane, -whole).map(|v| v.map(num)), on: on.clone() };
                right.then(|| Read { plane, how: How::Offset { base, distance: String::new() }, sizes: std::iter::once(size).chain(extra).collect(), against, used })
            }),
            (2, [(at, m, on)]) if extra.is_none() => item("RotateAngle").and_then(|size| {
                // which way round the plane that is turned looks shows in the angle
                let ways = [*m, m.map(|c| -c)].into_iter().filter_map(|m| meeting(m, *at, n, plane[0]));
                let (axis, turn) = ways.into_iter().find(|(_, turn)| (turn - size.value.abs()).abs() < 1e-6)?;
                let base = Base { plane: spun(&plane, &axis, -turn).map(|v| v.map(num)), on: on.clone() };
                Some(Read { plane, how: How::Angle { base, axis, angle: String::new(), edge: picks.iter().filter(|s| design.group(**s) == FACES_PROFILE).count() > usize::from(matches!(on, Some(Hang::Face(_)))) }, sizes: vec![size], against: size.value < 0.0, used })
            }),
            (4, [(p, a, Some(Hang::Face(at))), (q, b, Some(Hang::Face(bt)))]) if extra.is_none() && dot(*a, *b) < -1.0 + 1e-9 => {
                let half = (dot(*p, n) + dot(*q, n)) / 2.0;
                let right = (half - dot(plane[0], n)).abs() < 1e-6 && close(plane[0], n.map(|c| c * half));
                let side = |at: &[f64; 3], m: &[f64; 3], inside: &Option<[f64; 3]>| Base { plane: face_plane(*at, *m), on: Some(Hang::Face(*inside)) };
                let mut both = [side(p, a, at), side(q, b, bt)];
                if dot(*a, n) < 0.0 {
                    both.reverse();
                }
                right.then(|| Read { plane, how: How::Middle(Box::new(both)), sizes: Vec::new(), against: false, used })
            }
            (5 | 6 | 8, _) if extra.is_none() => {
                let share = item("PathDistance");
                let made = picks::made(design, shared, kind, &own, &picks, share.map(|p| p.value), by)?;
                let sizes = share.filter(|_| kind == 8).into_iter().collect();
                Some(Read { plane, how: How::Made(made), sizes, against: false, used })
            }
            _ => None,
        };
        Some(read.unwrap_or(fixed))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The history of a design of `tests/fixtures/fusion/dimensions`.
    pub fn plain(file: &str) -> History {
        let data = std::fs::read(format!("{}/../../tests/fixtures/fusion/dimensions/{file}.f3d", env!("CARGO_MANIFEST_DIR"))).unwrap();
        crate::import::read(&data, file).unwrap().history.into_values().next().unwrap().unwrap()
    }

    /// The history of a design of `tests/fixtures/fusion/dimensions`, with every face it asks for
    /// named: `F@1:top` for one that looks up, `F@1:start` down, else `F@1:side:l2`.
    fn history(file: &str) -> History {
        let mut h = plain(file);
        for place in 0..h.features.len() {
            for (k, plane, at, _) in h.faces_hung(place) {
                let name = match normal(&plane)[2].round() as i32 {
                    1 => "F@1:top",
                    -1 => "F@1:start",
                    _ => "F@1:side:l2",
                };
                h.stands.insert((place, k), Stand { at: at.expect("a point inside the face"), name: name.into(), body: "Body1".into(), against: false });
            }
        }
        h
    }

    pub fn feature<'a>(written: &'a [Value], name: &str) -> &'a Value {
        written.iter().find(|f| f["name"] == name).unwrap_or_else(|| panic!("no {name}"))
    }

    #[test]
    fn a_plane_keeps_the_face_or_plane_it_was_made_from_and_its_parameter() {
        // 5 mm beside the plate's end, two sketches on it
        let written = history("plshift").written(5, 1);
        let plane = &feature(&written, "PlanoDeObra1")["plane"];
        assert_eq!((&plane["type"], &plane["distance"], &plane["base"]["name"]), (&json!("offset"), &json!("d5"), &json!("F6:side:l2")));
        assert_eq!(plane["base"]["anchor"]["target"]["origin_feature"], 6);
        let on = json!({ "type": "construction", "feature": 7 });
        assert_eq!((&written[3]["plane"], &written[5]["plane"]), (&on, &on));
        // about an edge of the top, 30 degrees
        let h = history("plang");
        let Feature::Plane { how: How::Angle { base, axis, angle, edge: true }, .. } = &h.features[2] else { panic!("{:?}", h.features[2]) };
        assert_eq!((angle.as_str(), axis[1].map(f64::abs), normal(&base.plane)[2].abs()), ("d5", [1.0, 0.0, 0.0], 1.0));
        // half way between the top and the bottom
        let written = history("plmid").written(5, 1);
        let plane = &feature(&written, "PlanoDeObra1")["plane"];
        assert_eq!((&plane["type"], &plane["a"]["name"], &plane["b"]["name"]), (&json!("midplane"), &json!("F6:top"), &json!("F6:start")));
    }

    #[test]
    fn an_extrude_and_a_mirror_follow_what_they_name() {
        // past a construction plane
        let written = history("tooffs").written(5, 1);
        let extrude = written.last().unwrap();
        assert_eq!(extrude["extent"]["to_ref"], json!({ "type": "plane", "plane": { "type": "construction", "feature": 7 } }));
        assert_eq!((&extrude["extent"]["to_offset"], extrude.get("face_names")), (&json!("d10"), None));
        // from the top
        let written = history("startface").written(5, 1);
        let extrude = written.last().unwrap();
        assert_eq!((&extrude["extent"]["start_offset"], &extrude["face_names"]), (&json!("d8"), &json!(["F6:top"])));
        assert_eq!(extrude["extent"]["from"][2], 10.0);
        // about a plane beside the end
        let h = history("miroff");
        let written = h.written(5, 1);
        assert_eq!(written.last().unwrap()["plane"], json!({ "type": "construction", "feature": 7 }));
        // the same with the planes where the file has them
        let fixed = h.with_planes_fixed();
        assert!(h.follows_planes() && !fixed.follows_planes());
        let written = fixed.written(5, 1);
        assert_eq!((&written[2]["plane"]["type"], &written[3]["plane"]["type"]), (&json!("custom"), &json!("custom")));
    }

    #[test]
    fn a_draft_of_class_version_6_is_read() {
        let h = plain("drafts");
        assert!(h.features.iter().any(|f| matches!(f, Feature::Draft { .. })), "{:?}", h.features);
    }

    #[test]
    fn what_stays_fixed_is_named() {
        let told = |h: &History| h.losses.iter().find(|l| l.code == "planes-fixed").map(|l| (l.count, l.message.contains("`PlanoDeObra1`")));
        let mut h = history("plshift");
        h.tell_planes();
        assert_eq!(told(&h), None);
        h.stands.clear();
        h.tell_planes();
        assert_eq!(told(&h), Some((1, true)));
    }

    #[test]
    fn an_anchor_gets_the_way_to_its_component() {
        let on = |of: u64| json!({ "type": "offset", "base": { "type": "face", "anchor": { "component": of, "path": [] } } });
        let mut design = json!({
            "features": [{ "plane": on(1) }, { "plane": on(4) }, { "plane": on(9) }],
            "occurrences": [{ "id": 5, "component": 4, "parent": 1 }, { "id": 2, "component": 1, "parent": 0 }],
        });
        rooted(&mut design);
        let path = |k: usize| design["features"][k]["plane"]["base"].get("anchor").map(|a| a["path"].clone());
        assert_eq!((path(0), path(1), path(2)), (Some(json!([2])), Some(json!([2, 5])), None));
    }

    #[test]
    fn a_plane_turns_about_the_line_where_two_meet() {
        let (axis, angle) = meeting([0.0, 0.0, 1.0], [0.0, 0.0, 10.0], [0.0, 1.0, 0.0], [5.0, 3.0, 0.0]).unwrap();
        assert!((angle.abs() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert_eq!((axis[0][1], axis[0][2], axis[1][0].abs()), (3.0, 10.0, 1.0));
        assert_eq!(meeting([0.0, 0.0, 1.0], [0.0; 3], [0.0, 0.0, 1.0], [0.0, 0.0, 5.0]), None);
        assert_eq!(usual([4.0, 2.0, 7.0], [1.0, 0.0, 0.0])[1], [0.0, 0.0, -1.0]);
    }
}
