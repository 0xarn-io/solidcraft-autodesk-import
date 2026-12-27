//! The canvases and decals of a Fusion file as SolidCraft canvases (docs/fusion/MAPPING.md
//! "Canvases and decals"): each with its picture in the design, on the plane or the flat face it
//! lies on in the file, which it follows where SolidCraft names it.

use std::collections::BTreeMap;
use std::io::Write;

use autodesk_core::geom::num;
use serde_json::{json, Value};

use crate::history::pictures::{any_axes, face_under, origin_plane, pixels, Picture, Under};
use crate::history::Around;
use crate::looks::Place;
use crate::selfcheck::Host;

type Frame = [[f64; 3]; 3];

/// The bytes of pictures a design takes at most: SolidCraft opens no design file past 256 MB.
const MOST: usize = 128 << 20;
/// The most pictures a report item names.
const NAMED: usize = 12;

/// The pictures of the design that is written.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Album {
    /// Each with its component's id there.
    pub pictures: Vec<(u64, Picture)>,
    /// Those that are not read, by name, and why.
    pub left: Vec<(String, String)>,
    /// The construction planes of the histories, by the component's id and the plane's object:
    /// the name of its feature and the plane.
    pub planes: BTreeMap<(u64, u64), (String, Frame)>,
}

fn less(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] - b[k])
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn table(p: &Frame) -> Value {
    json!({ "origin": p[0].map(num), "x_dir": p[1].map(num), "y_dir": p[2].map(num) })
}

fn base64(d: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(d.len().div_ceil(3) * 4);
    for three in d.chunks(3) {
        let all = (0..3).fold(0u32, |a, k| a << 8 | u32::from(*three.get(k).unwrap_or(&0)));
        out.extend((0..4).map(|k| if k <= three.len() { char::from(SIGNS[(all >> (18 - 6 * k) & 63) as usize]) } else { '=' }));
    }
    out
}

/// `v` as the file has it, which is in single precision for what the user drags.
fn single(v: f64) -> f64 {
    (v * 1e5).round() / 1e5
}

/// Where the picture with the corners `corners` lies in the plane `p`: its middle, its turn, its
/// sides, and whether it is mirrored there.
fn laid(corners: &[[f64; 3]; 3], p: &Frame) -> ([f64; 2], f64, [f64; 2], bool) {
    let [low, right, up] = corners.map(|c| [dot(less(c, p[0]), p[1]), dot(less(c, p[0]), p[2])]);
    let (along, high) = ([right[0] - low[0], right[1] - low[1]], [up[0] - low[0], up[1] - low[1]]);
    let middle = [(right[0] + up[0]) / 2.0, (right[1] + up[1]) / 2.0];
    // up is where the picture's top is, mirrored or not
    let turn = match (-high[0]).atan2(high[1]) {
        t if t < 1e-7 - std::f64::consts::PI => t + 2.0 * std::f64::consts::PI,
        t => t,
    };
    (middle.map(single), turn, [single(along[0].hypot(along[1])), single(high[0].hypot(high[1]))], along[0] * high[1] - along[1] * high[0] < 0.0)
}

/// The face under each of the pictures `asked` (their places in `album`), told by SolidCraft with
/// the design open once: its name and a point of it in the component; `Err`: whether a face of no
/// one name is there.
type Faces = BTreeMap<usize, Result<(String, [f64; 3]), bool>>;

fn faces(document: &Value, album: &Album, places: &BTreeMap<u64, Vec<Place>>, host: Option<&mut (dyn Host + '_)>) -> Faces {
    let mut out = Faces::new();
    let asked: Vec<(usize, &Place, Option<[f64; 3]>)> = album.pictures.iter().enumerate().filter_map(|(k, (component, p))| match p.under {
        Under::Face(at) => Some((k, places.get(component)?.first()?, at)),
        Under::Plane(_) => None,
    }).collect();
    let Some(host) = host.filter(|_| !asked.is_empty()) else { return out };
    let points: Vec<[f64; 3]> = asked.iter().filter_map(|(_, place, at)| Some(place.put((*at)?))).collect();
    let around = Around { at: document["features"].as_array().map_or(0, Vec::len), faces: true, points, ..Around::default() };
    let told = host.around(&mut |out: &mut dyn Write| serde_json::to_writer(out, document).map_err(std::io::Error::other), &[around]).ok().and_then(|mut r| r.pop());
    let Some(told) = told else { return out };
    let mut nth = 0;
    for (k, place, at) in asked {
        let picture = &album.pictures[k].1;
        let there = picture.corners.map(|c| place.put(c));
        let unit = |v: [f64; 3]| v.map(|x| x / dot(v, v).sqrt());
        let plane = [there[0], unit(less(there[1], there[0])), unit(less(there[2], there[0]))];
        let at = at.map(|p| {
            nth += 1;
            (place.put(p), nth - 1)
        });
        out.insert(k, face_under(&plane, at, &told).map(|(name, p)| (name, place.back(p))));
    }
    out
}

/// Writes the pictures of `album` into `document`; `places`: where its components are. Returned:
/// what was written, for the report ([`items`]).
pub fn apply(document: &mut Value, album: &Album, places: &BTreeMap<u64, Vec<Place>>, host: Option<&mut (dyn Host + '_)>) -> Value {
    let mut left = album.left.clone();
    if album.pictures.is_empty() && left.is_empty() {
        return Value::Null;
    }
    let faces = faces(document, album, places, host);
    let mut next = crate::selfcheck::highest(document) + 1;
    let (mut written, mut fixed, mut bent, mut plain) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut out, mut size) = (Vec::new(), 0);
    for (k, (component, p)) in album.pictures.iter().enumerate() {
        let Some([wide, high]) = pixels(&p.data) else { continue };
        if size + p.data.len() > MOST {
            left.push((p.name.clone(), format!("the design's pictures are more than {} MB: SolidCraft opens no design file past 256 MB", MOST >> 20)));
            continue;
        }
        let n = {
            let [a, b] = [less(p.corners[1], p.corners[0]), less(p.corners[2], p.corners[0])];
            let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            let long = dot(n, n).sqrt();
            // the way the plane looks, not the picture, which may be mirrored in it
            let n = n.map(|v| v / long);
            if dot(n, p.normal) < 0.0 { n.map(|v| -v) } else { n }
        };
        let made = match p.under {
            Under::Plane(object) => album.planes.get(&(*component, object)).and_then(|(name, frame)| {
                let of = |f: &&Value| f["type"] == "construction_plane" && f["name"] == name.as_str() && f["component"].as_u64().unwrap_or(0) == *component;
                let id = document["features"].as_array()?.iter().find(of)?["id"].as_u64()?;
                Some((json!({ "type": "construction", "feature": id }), *frame))
            }),
            Under::Face(_) => match faces.get(&k) {
                Some(Ok((name, at))) => {
                    let frame = any_axes(p.corners[0], n);
                    Some((json!({ "type": "face", "plane": table(&frame), "at": at.map(num), "name": name }), frame))
                }
                told if p.decal && (p.round || told == Some(&Err(false))) => {
                    left.push((p.name.clone(), "no flat face is found under it: SolidCraft has a picture on a flat face only".to_string()));
                    continue;
                }
                _ => None,
            },
        };
        let origin = || origin_plane(p.corners[0], n).filter(|_| matches!(p.under, Under::Plane(_)));
        let (plane, frame) = match made.or_else(|| origin().map(|(name, frame)| (json!({ "type": "origin", "name": name }), frame))) {
            Some(made) => made,
            None => {
                fixed.push(p.name.clone());
                let frame = any_axes(p.corners[0], n);
                (json!({ "type": "custom", "plane": table(&frame) }), frame)
            }
        };
        let (middle, turn, [width, height], mirrored) = laid(&p.corners, &frame);
        size += p.data.len();
        let mut one = json!({
            "id": next, "name": p.name, "plane": plane, "center": middle.map(num), "width": num(width), "angle": (turn * 1e7).round() / 1e7 + 0.0, "opacity": (p.opacity * 1e6).round() / 1e6,
            "visible": p.visible, "pixels": [wide, high], "format": if p.data.starts_with(&[0xff]) { "jpg" } else { "png" }, "data": base64(&p.data),
        });
        if mirrored {
            one["flip"] = json!(true);
        }
        if (height / width * f64::from(wide) / f64::from(high) - 1.0).abs() > 1e-4 {
            one["height"] = json!(num(height));
        }
        if *component != 0 {
            one["component"] = json!(component);
        }
        next += 1;
        if p.bent {
            bent.push(p.name.clone());
        }
        plain.extend((!p.visible).then(|| p.name.clone()));
        written.push(json!({ "name": p.name, "decal": p.decal }));
        out.push(one);
    }
    if !out.is_empty() {
        document["canvases"] = Value::Array(out);
        if document["next_id"].is_u64() {
            document["next_id"] = json!(next);
        }
    }
    let left: Vec<Value> = left.into_iter().map(|(name, why)| json!({ "name": name, "why": why })).collect();
    json!({ "written": written, "left": left, "fixed": fixed, "bent": bent, "hidden": plain })
}

fn listed(of: &[Value], one: impl Fn(&Value) -> String) -> String {
    let mut out: Vec<String> = of.iter().take(NAMED).map(one).collect();
    if of.len() > NAMED {
        out.push(format!("and {} more", of.len() - NAMED));
    }
    out.join("; ")
}

/// The report items of what [`apply`] returned: severity, title, subject, message, code.
pub fn items(about: &Value) -> Vec<(&'static str, &'static str, String, String, &'static str)> {
    let mut out = Vec::new();
    let list = |key: &str| about[key].as_array().cloned().unwrap_or_default();
    let count = |n: usize| if n == 1 { "1 picture".to_string() } else { format!("{n} pictures") };
    let name = |v: &Value| format!("\"{}\"", v.as_str().or(v["name"].as_str()).unwrap_or_default());
    let written = list("written");
    if !written.is_empty() {
        let hidden = list("hidden").len();
        let hidden = if hidden > 0 { format!(". Hidden, as in Fusion: {hidden}") } else { String::new() };
        out.push(("info", "Fusion canvases and decals", count(written.len()), format!("The pictures are SolidCraft canvases, each where Fusion has it: {}{hidden}", listed(&written, name)), "picture"));
    }
    let left = list("left");
    if !left.is_empty() {
        out.push(("dropped", "Picture not imported", count(left.len()), listed(&left, |l| format!("{}: {}", name(l), l["why"].as_str().unwrap_or_default())), "picture-not-imported"));
    }
    let bent = list("bent");
    if !bent.is_empty() {
        out.push(("degraded", "Decal laid flat", count(bent.len()), format!("In Fusion these go on around the edge of their face. SolidCraft has them flat, in the plane of the face: {}", listed(&bent, name)), "picture-flat"));
    }
    let fixed = list("fixed");
    if !fixed.is_empty() {
        out.push(("degraded", "Picture that stays in place", count(fixed.len()), format!("These stay where the file has them when the plane or face they lie on moves: {}", listed(&fixed, name)), "picture-fixed"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SolidCraft with the faces of a block of 60 × 40 × 20 mm in it, the `n`th point asked for
    /// on the `n`th of `on`.
    struct Block(Vec<usize>);

    impl Host for Block {
        fn look(&mut self, _: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<Value, String> {
            Err("not asked".into())
        }

        fn cancelled(&mut self) -> bool {
            false
        }

        fn around(&mut self, _: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>, asked: &[Around]) -> Result<Vec<Value>, String> {
            let faces = [("top", [0.0, 0.0, 1.0], [30.0, 20.0, 20.0], 2400.0), ("right", [1.0, 0.0, 0.0], [60.0, 20.0, 10.0], 800.0), ("back", [0.0, 1.0, 0.0], [30.0, 40.0, 10.0], 1200.0)];
            assert!(asked.len() == 1 && asked[0].points.len() == self.0.len());
            let at: Vec<Value> = self.0.iter().map(|k| json!({ "items": [{ "area_mm2": faces[*k].3 }], "area_moments": { "centroid": faces[*k].2 } })).collect();
            let faces: Vec<Value> = faces.iter().map(|(name, n, c, area)| json!({ "name": format!("F5:{name}"), "plane_normal": n, "point": c, "centroid": c, "area": area })).collect();
            Ok(vec![json!([{ "body": "Body1", "faces": faces, "at": at }])])
        }
    }

    fn opened(name: &str, host: Option<&mut dyn Host>) -> (Value, Value) {
        let path = format!("{}/../../tests/fixtures/fusion/pictures/{name}.f3d", env!("CARGO_MANIFEST_DIR"));
        let mut written = crate::import::read(&std::fs::read(path).unwrap(), name).unwrap().write();
        // the construction plane as a history has it
        let (component, id) = (written.wardrobe.places.keys().next_back().copied().unwrap(), 90);
        let plane = json!({ "type": "construction_plane", "id": id, "name": "Above", "component": component });
        written.json["features"].as_array_mut().unwrap().push(plane);
        let about = apply(&mut written.json, &written.album, &written.wardrobe.places, host);
        (written.json, about)
    }

    #[test]
    fn a_picture_follows_the_plane_or_face_it_lies_on() {
        let (json, about) = opened("planes", Some(&mut Block(vec![0])));
        let all = json["canvases"].as_array().unwrap();
        let named: Vec<&Value> = all.iter().map(|c| &c["name"]).collect();
        assert_eq!(named, ["On plane", "On side", "On top"]);
        assert_eq!((&all[0]["plane"], &all[0]["center"], &all[0]["width"]), (&json!({ "type": "construction", "feature": 90 }), &json!([30.0, 20.0]), &json!(72.0)));
        assert_eq!((&all[1]["plane"]["name"], &all[2]["plane"]["name"]), (&json!("F5:right"), &json!("F5:top")));
        assert_eq!((&all[2]["center"], &all[2]["width"], &all[2]["angle"], &all[2]["opacity"]), (&json!([30.0, 20.0]), &json!(25.4951), &json!(0.0), &json!(1.0)));
        assert!(all[2]["data"].as_str().unwrap().starts_with("iVBORw0KGgo"));
        assert!(all.iter().all(|c| c["id"].as_u64().unwrap() > 90));
        assert_eq!((&about["fixed"], &about["left"]), (&json!([]), &json!([])));
        // without SolidCraft's answer they stand where they are
        let (json, about) = opened("planes", None);
        assert_eq!((&json["canvases"][2]["plane"]["type"], &about["fixed"]), (&json!("custom"), &json!(["On side", "On top"])));
    }

    #[test]
    fn a_decal_on_a_round_face_is_named_and_one_over_an_edge_lies_flat() {
        let (json, about) = opened("decals", None);
        assert_eq!(json["canvases"].as_array().unwrap().len(), 2);
        assert_eq!((&about["bent"], &about["left"][0]["name"]), (&json!(["Over the edge"]), &json!("Round")));
        let codes: Vec<&str> = items(&about).iter().map(|i| i.4).collect();
        assert_eq!(codes, ["picture", "picture-not-imported", "picture-flat", "picture-fixed"]);
        let (json, _) = opened("mirrored", None);
        let one = &json["canvases"][0];
        assert_eq!((&one["flip"], &one["plane"], &one["angle"]), (&json!(true), &json!({ "type": "origin", "name": "XY" }), &json!(3.1415927)));
    }

    #[test]
    fn base64_ends_as_it_should() {
        assert_eq!([&b""[..], b"M", b"Ma", b"Man", b"Many"].map(base64), ["", "TQ==", "TWE=", "TWFu", "TWFueQ=="]);
    }
}
