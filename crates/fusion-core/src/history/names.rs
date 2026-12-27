//! SolidCraft's names of the faces a feature picks and a sketch stands on
//! (docs/fusion/MAPPING.md "Faces by name").

use super::*;

/// How far (mm) a point SolidCraft was told may lie from the face it stands for.
const ON_FACE: f64 = 1e-3;

/// What is asked of the bodies as they are at one place of a design's timeline.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Around {
    /// So many of its features stand.
    pub at: usize,
    pub edges: bool,
    pub faces: bool,
    /// The points whose nearest face of each body is measured.
    pub points: Vec<[f64; 3]>,
    /// Where any are given, nothing is asked but of these bodies, by name, each with points of
    /// its own in place of `points`.
    pub own: BTreeMap<String, Vec<[f64; 3]>>,
}

impl Around {
    /// SolidCraft's commands that say it of the body `body`, each with the key its reply (or
    /// what the reply has under that key) goes by in what [`crate::selfcheck::Host::around`]
    /// gives.
    pub fn commands(&self, body: &Value) -> Vec<(&'static str, &'static str, Value)> {
        let whole = |key, command| (key, command, json!({ "body": body }));
        let mut out = Vec::new();
        let points = match body.as_str().and_then(|b| self.own.get(b)) {
            Some(own) => own,
            None if self.own.is_empty() => &self.points,
            None => return out,
        };
        out.extend(self.edges.then(|| whole("edges", "model.edges")));
        out.extend(self.faces.then(|| whole("faces", "model.faces")));
        out.extend(points.iter().map(|p| ("at", "inspect.measure", json!({ "items": [{ "type": "face", "body": body, "point": p }] }))));
        out
    }

    /// The answers to [`Around::commands`], in their order, as one value.
    pub fn told(&self, body: &Value, replies: impl IntoIterator<Item = Value>) -> Value {
        let mut out = json!({ "body": body, "at": [] });
        for ((key, _, _), mut reply) in self.commands(body).into_iter().zip(replies) {
            match key {
                "at" => out["at"].as_array_mut().into_iter().for_each(|a| a.push(reply.take())),
                _ => out[key] = reply[key].take(),
            }
        }
        out
    }
}

fn place(v: &Value) -> Option<[f64; 3]> {
    Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?])
}

fn less(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] - b[k])
}

/// The bodies of a place's answer: each with its faces.
fn bodies(around: &Value) -> impl Iterator<Item = (&Value, &[Value])> {
    around.as_array().into_iter().flatten().map(|b| (b, b["faces"].as_array().map(Vec::as_slice).unwrap_or_default()))
}

/// Whether the face `f` can hold the point `p`: a plane or a cylinder that runs through it, or
/// another surface.
fn may_hold(f: &Value, p: [f64; 3]) -> bool {
    if let (Some(n), Some(at)) = (place(&f["plane_normal"]), place(&f["point"])) {
        return dot(less(p, at), n).abs() <= ON_FACE;
    }
    let c = &f["cylinder"];
    if let (Some(axis), Some(at), Some(r)) = (place(&c["axis"]), place(&c["origin"]), c["radius"].as_f64()) {
        let off = less(p, at);
        let along = dot(off, axis);
        return (dot(off, off) - along * along).max(0.0).sqrt() - r <= ON_FACE && r - (dot(off, off) - along * along).max(0.0).sqrt() <= ON_FACE;
    }
    true
}

/// The name of the face `f` of a body with the faces `faces`, when it is its alone.
fn own_name<'a>(f: &'a Value, faces: &[Value]) -> Option<&'a str> {
    let name = f["name"].as_str().filter(|n| !n.is_empty())?;
    (faces.iter().filter(|o| o["name"] == name).count() == 1).then_some(name)
}

/// The one face, of the body `body` where one is told, that holds the `k`th of the points the
/// answer `around` was asked for, `p`: the one with the area and the middle SolidCraft measures
/// there.
fn face_at<'a>(around: &'a Value, k: usize, p: [f64; 3], body: Option<&str>) -> Option<(&'a Value, &'a str)> {
    let mut found = Vec::new();
    for (b, faces) in bodies(around).filter(|(b, _)| body.is_none_or(|n| b["body"] == n)) {
        let measured = &b["at"][k];
        let Some(area) = measured["items"][0]["area_mm2"].as_f64() else { continue };
        let middle = place(&measured["area_moments"]["centroid"]);
        let same = |f: &&Value| {
            let near = |a: f64, b: f64| (a - b).abs() <= 1e-6 * a.abs().max(1.0);
            f["area"].as_f64().is_some_and(|a| near(a, area)) && middle.is_none_or(|m| place(&f["centroid"]).is_some_and(|c| dot(less(c, m), less(c, m)).sqrt() <= ON_FACE)) && may_hold(f, p)
        };
        found.extend(faces.iter().filter(same).map(|f| (f, own_name(f, faces))));
    }
    match found[..] {
        [(f, Some(name))] => Some((f, name)),
        _ => None,
    }
}

/// The names of the faces that hold the points `picked`, all of them or none, in the answer
/// `around` that was asked for these points.
pub(super) fn face_names(picked: &[[f64; 3]], body: Option<&str>, around: &Value) -> Option<Vec<String>> {
    picked.iter().enumerate().map(|(k, p)| face_at(around, k, *p, body).map(|f| f.1.to_string())).collect()
}

/// The name of the face that holds the `k`th of the points the body `body` was asked for
/// ([`Around::own`]), `p`, in the answer `around`.
pub(crate) fn face_name(k: usize, p: [f64; 3], body: &str, around: &Value) -> Option<String> {
    face_at(around, k, p, Some(body)).map(|f| f.1.to_string())
}

/// The face a sketch or feature on the plane `plane` (origin, x, y) stands on, looking its way
/// or, with `either`, against it. `at`: a point inside it and its number among those `around` was
/// asked for; without, or where it leads to none, the only face in that plane.
pub(super) fn seat(plane: [[f64; 3]; 3], at: Option<([f64; 3], usize)>, either: bool, around: &Value) -> Option<Stand> {
    let normal = unit(cross(plane[1], plane[2]));
    let looks = |f: &Value| place(&f["plane_normal"]).map_or(0.0, |n| dot(n, normal));
    let in_plane = |f: &Value| (looks(f) > 1.0 - 1e-6 || either && looks(f) < 1e-6 - 1.0) && may_hold(f, plane[0]);
    let of = |f: &Value| bodies(around).find(|(_, faces)| faces.iter().any(|o| std::ptr::eq(o, f))).and_then(|(b, _)| b["body"].as_str());
    let stand = |f: &Value, at: [f64; 3], name: &str| Some(Stand { at, name: name.to_string(), body: of(f)?.to_string(), against: looks(f) < 0.0 });
    if let Some(((f, name), (p, _))) = at.and_then(|(p, k)| face_at(around, k, p, None)).filter(|(f, _)| in_plane(f)).zip(at) {
        return stand(f, p, name);
    }
    let mut all = bodies(around).flat_map(|(_, faces)| faces.iter().filter(|f| in_plane(f)).map(move |f| (f, faces)));
    let (f, faces) = all.next().filter(|_| all.next().is_none())?;
    stand(f, place(&f["point"])?, own_name(f, faces)?)
}

/// Whether the one face that holds the `k`th of the points asked for, `p`, is not flat.
pub(super) fn curved(k: usize, p: [f64; 3], around: &Value) -> bool {
    face_at(around, k, p, None).is_some_and(|(f, _)| place(&f["plane_normal"]).is_none())
}

/// Whether a flat face lies in the plane `plane`.
pub(super) fn any_flat(plane: &[[f64; 3]; 3], around: &Value) -> bool {
    let normal = unit(cross(plane[1], plane[2]));
    bodies(around).any(|(_, faces)| faces.iter().any(|f| place(&f["plane_normal"]).is_some_and(|n| dot(n, normal).abs() > 1.0 - 1e-6) && may_hold(f, plane[0])))
}

/// Whether the face `name` is a plane, and whether it is a cylinder, its name its alone.
pub(super) fn flat(name: &str, around: &Value) -> bool {
    face_called(name, around).is_some_and(|f| place(&f["plane_normal"]).is_some())
}

pub(super) fn round(name: &str, around: &Value) -> bool {
    face_called(name, around).is_some_and(|f| place(&f["cylinder"]["axis"]).is_some())
}

fn face_called<'a>(name: &str, around: &'a Value) -> Option<&'a Value> {
    let mut found = bodies(around).flat_map(|(_, faces)| faces.iter().filter(|f| f["name"] == name));
    found.next().filter(|_| found.next().is_none())
}

/// The cylinder of the radius `radius` about the line `axis` whose name is its alone, when all
/// there are of one feature.
pub(super) fn face_about(axis: &[[f64; 3]; 2], radius: f64, around: &Value) -> Option<Axle> {
    let about = |f: &&Value| {
        let c = &f["cylinder"];
        let (Some(way), Some(at), Some(r)) = (place(&c["axis"]), place(&c["origin"]), c["radius"].as_f64()) else { return false };
        let off = cross(less(at, axis[0]), axis[1]);
        (r - radius).abs() <= ON_FACE && dot(way, axis[1]).abs() > 1.0 - 1e-6 && dot(off, off).sqrt() <= ON_FACE
    };
    let found: Vec<(&Value, Option<&str>)> = bodies(around).flat_map(|(_, faces)| faces.iter().filter(about).map(move |f| (f, own_name(f, faces)))).collect();
    let maker = |f: &Value| f["name"].as_str().and_then(planes::maker);
    let of = maker(found.first()?.0)?;
    if found.iter().any(|(f, _)| maker(f) != Some(of)) {
        return None;
    }
    let (f, name) = found.iter().find_map(|(f, name)| Some((f, (*name)?)))?;
    Some(Axle { at: place(&f["point"])?, name: name.to_string(), way: place(&f["cylinder"]["axis"])? })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plate of 60 × 40 × 10 mm with a bore of radius 5 at (20, 20), and a boss of another
    /// feature whose top lies in the plane of the plate's.
    fn plate(points: &[[f64; 3]]) -> Value {
        let flat = |name: &str, normal: [f64; 3], at: [f64; 3], area: f64, middle: [f64; 3]| json!({ "name": name, "plane_normal": normal, "point": at, "area": area, "centroid": middle });
        let faces = [
            flat("F1:+z", [0.0, 0.0, 1.0], [50.0, 20.0, 10.0], 2321.5, [30.3, 20.0, 10.0]),
            flat("F3:top", [0.0, 0.0, 1.0], [80.0, 20.0, 10.0], 100.0, [80.0, 20.0, 10.0]),
            flat("F1:+x", [1.0, 0.0, 0.0], [60.0, 20.0, 5.0], 400.0, [60.0, 20.0, 5.0]),
            json!({ "name": "F2:side", "plane_normal": null, "point": [25.0, 20.0, 5.0], "area": 314.2, "centroid": [20.0, 20.0, 5.0], "cylinder": { "axis": [0.0, 0.0, 1.0], "origin": [20.0, 20.0, 0.0], "radius": 5.0 } }),
        ];
        let nearest = |p: &[f64; 3]| {
            let f = &faces[if p[0] > 70.0 { 1 } else if p[0] == 60.0 { 2 } else if p[2] == 5.0 { 3 } else { 0 }];
            json!({ "items": [{ "area_mm2": f["area"] }], "area_moments": if f["cylinder"].is_null() { json!({ "centroid": f["centroid"] }) } else { Value::Null } })
        };
        let asked = Around { at: 3, edges: false, faces: true, points: points.to_vec(), own: BTreeMap::new() };
        let body = json!("Body1");
        assert_eq!(asked.commands(&body).iter().map(|c| c.1).collect::<Vec<_>>(), [&["model.faces"][..], &vec!["inspect.measure"; points.len()]].concat());
        json!([asked.told(&body, std::iter::once(json!({ "body": "Body1", "faces": faces })).chain(points.iter().map(nearest)))])
    }

    #[test]
    fn a_picked_face_is_named_by_what_solidcraft_measures_at_its_point() {
        let picked = [[5.0, 5.0, 10.0], [60.0, 3.0, 5.0], [15.0, 20.0, 5.0], [80.0, 21.0, 10.0]];
        let around = plate(&picked);
        let names = |picked: &[[f64; 3]], body, around: &Value| face_names(picked, body, around);
        assert_eq!(names(&picked, None, &around).unwrap(), ["F1:+z", "F1:+x", "F2:side", "F3:top"]);
        // of the body that is told
        assert!(names(&picked, Some("Body1"), &around).is_some() && names(&picked, Some("Body2"), &around).is_none());
        // a point beside every face: SolidCraft measures the nearest all the same
        let beside = [[5.0, 5.0, 12.0]];
        assert_eq!(names(&beside, None, &plate(&beside)), None);
        // of the bodies with points of their own, and of no other
        let own = Around { at: 3, faces: true, own: BTreeMap::from([("Body1".to_string(), picked[1..3].to_vec())]), ..Around::default() };
        assert_eq!((own.commands(&json!("Body1")).len(), own.commands(&json!("Body2")).len()), (3, 0));
        assert_eq!(face_name(1, picked[1], "Body1", &around).as_deref(), Some("F1:+x"));
        // a name two faces have names neither
        let mut twice = around.clone();
        twice[0]["faces"][1]["name"] = json!("F1:+z");
        assert_eq!(names(&picked[..1], None, &twice), None);
    }

    #[test]
    fn a_sketch_stands_on_the_face_it_was_drawn_on_or_on_the_only_one_in_its_plane() {
        let on = |z: f64| [[0.0, 0.0, z], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let side = [[60.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let named = |plane, at: Option<[f64; 3]>| seat(plane, at.map(|p| (p, 0)), false, &plate(at.as_slice())).map(|s| s.name);
        assert_eq!(named(on(10.0), Some([5.0, 5.0, 10.0])).as_deref(), Some("F1:+z"));
        assert_eq!(named(on(10.0), Some([80.0, 20.0, 10.0])).as_deref(), Some("F3:top"));
        // two faces in the plane; none; the face's other side
        assert_eq!((named(on(10.0), None), named(on(7.0), None)), (None, None));
        assert_eq!((named(side, None).as_deref(), named([side[0], side[2], side[1]], None)), (Some("F1:+x"), None));
    }
}
