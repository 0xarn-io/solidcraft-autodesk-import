//! The mesh bodies of a Fusion file as SolidCraft mesh bodies (docs/fusion/MAPPING.md "Mesh
//! bodies"): each with its points and triangles in the design, in the component that lists it.

use std::collections::BTreeSet;

use serde_json::{json, Value};

use crate::history::meshes::Mesh;

/// The bytes the meshes of a design take in it at most: SolidCraft opens no design file past
/// 256 MB, and the design's solids and pictures stand in the same one.
const MOST: usize = 96 << 20;
/// The most mesh bodies a report item names.
const NAMED: usize = 12;

/// The mesh bodies of the design that is written.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Nets {
    /// Each with its component's id there.
    pub meshes: Vec<(u64, Mesh)>,
    /// Those that are left out, by name, and why.
    pub left: Vec<(String, String)>,
}

/// What `v` takes in a design file.
fn written(v: f64) -> usize {
    1 + v.to_string().len()
}

/// Writes the mesh bodies of `nets` into `document`, behind its features. Returned: what was
/// written, for the report ([`items`]).
pub fn apply(document: &mut Value, nets: Nets) -> Value {
    let Nets { meshes, left } = nets;
    if meshes.is_empty() && left.is_empty() {
        return Value::Null;
    }
    let mut left: Vec<Value> = left.into_iter().map(|(name, why)| json!({ "name": name, "why": why })).collect();
    let mut next = crate::selfcheck::highest(document) + 1;
    let (mut out, mut names, mut size) = (Vec::new(), Vec::new(), 0);
    let (mut taken, mut hidden) = (BTreeSet::new(), Vec::new());
    for (component, mut mesh) in meshes {
        let count = mesh.triangles.len() / 3;
        let bytes = mesh.points.iter().map(|v| written(*v)).sum::<usize>() + mesh.triangles.iter().map(|t| written(f64::from(*t))).sum::<usize>();
        if size + bytes > MOST {
            left.push(json!({ "name": mesh.name, "why": format!("the design's meshes are more than {} MB: SolidCraft opens no design file past 256 MB", MOST >> 20) }));
            continue;
        }
        size += bytes;
        // as SolidCraft tells two of one name apart
        let called = std::iter::once(mesh.name.clone()).chain((2..).map(|n| format!("{} ({n})", mesh.name))).find(|n| !taken.contains(n));
        mesh.name = called.unwrap_or_default();
        taken.insert(mesh.name.clone());
        hidden.extend((!mesh.visible).then(|| (component, mesh.name.clone())));
        names.push(json!({ "name": mesh.name, "triangles": count }));
        out.push(json!({
            "type": "mesh_import", "id": next, "name": mesh.name, "component": component, "body_names": [mesh.name],
            "file": format!("{}.stl", autodesk_core::design::file_stem(&mesh.name)),
            "meshes": [{ "name": mesh.name, "positions": mesh.points, "triangles": mesh.triangles }],
        }));
        next += 1;
    }
    if !out.is_empty() {
        if let Some(features) = document["features"].as_array_mut() {
            features.append(&mut out);
        }
        if document["next_id"].is_u64() {
            document["next_id"] = json!(next);
        }
    }
    for (component, name) in hidden {
        crate::history::views::hide(document, component, &[&name]);
    }
    json!({ "written": names, "left": left })
}

/// The report items of what [`apply`] returned: severity, title, subject, message, code.
pub fn items(about: &Value) -> Vec<(&'static str, &'static str, String, String, &'static str)> {
    let mut out = Vec::new();
    let mut say = |key: &str, severity, title, code, start: &str, one: &dyn Fn(&Value) -> String| {
        let Some(all) = about[key].as_array().filter(|a| !a.is_empty()) else { return };
        let mut named: Vec<String> = all.iter().take(NAMED).map(|v| format!("\"{}\"{}", v["name"].as_str().unwrap_or_default(), one(v))).collect();
        if all.len() > NAMED {
            named.push(format!("and {} more", all.len() - NAMED));
        }
        let count = if all.len() == 1 { "1 mesh body".to_string() } else { format!("{} mesh bodies", all.len()) };
        out.push((severity, title, count, format!("{start}{}", named.join("; ")), code));
    };
    say("written", "info", "Mesh bodies", "mesh", "Each has the triangles of the file and stands where Fusion has it: ", &|v| format!(" ({} triangles)", v["triangles"]));
    say("left", "dropped", "Mesh bodies left out", "body-mesh", "", &|v| format!(": {}", v["why"].as_str().unwrap_or_default()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(name: &str) -> (Value, Value) {
        let path = format!("{}/../../tests/fixtures/fusion/meshes/{name}.f3d", env!("CARGO_MANIFEST_DIR"));
        let mut read = crate::import::read(&std::fs::read(path).unwrap(), name).unwrap().write();
        let about = apply(&mut read.json, read.nets);
        (read.json, about)
    }

    /// What the triangles of the mesh feature `f` enclose.
    fn volume(f: &Value) -> f64 {
        let list = |key: &str| f["meshes"][0][key].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<f64>>();
        let (points, triangles) = (list("positions"), list("triangles"));
        let at = |t: f64| [0, 1, 2].map(|k| points[t as usize * 3 + k]);
        triangles.chunks(3).map(|t| {
            let [a, b, c] = [at(t[0]), at(t[1]), at(t[2])];
            (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0
        }).sum()
    }

    #[test]
    fn a_mesh_body_has_the_triangles_and_the_place_of_the_file() {
        // two beside a cylinder: 10.25 × 14.625 × 19.3125 / 6 and a ball of 264 triangles
        let (json, about) = opened("two");
        let of: Vec<&Value> = json["features"].as_array().unwrap().iter().filter(|f| f["type"] == "mesh_import").collect();
        assert_eq!(of.iter().map(|f| f["body_names"][0].as_str().unwrap()).collect::<Vec<_>>(), ["tetra", "ball"]);
        assert!((volume(of[0]) - 482.5107421875).abs() < 1e-3 && (volume(of[1]) - 3931.8517).abs() < 1e-2);
        assert_eq!(of[0]["meshes"][0]["positions"].as_array().unwrap()[..6], json!([1.25, 2.5, 3.75, 1.25, 2.5, 23.0625]).as_array().unwrap()[..]);
        assert_eq!(about["written"], json!([{ "name": "tetra", "triangles": 4 }, { "name": "ball", "triangles": 264 }]));
        assert_eq!(items(&about).iter().map(|i| (i.0, i.4)).collect::<Vec<_>>(), [("info", "mesh")]);
        // moved: a turn of 0.5 rad and 10, 20, 30 mm
        let (json, _) = opened("moved");
        let at = json["features"].as_array().unwrap().iter().find(|f| f["type"] == "mesh_import").unwrap()["meshes"][0]["positions"].clone();
        for (k, want) in [9.8984, 22.7932, 33.75].into_iter().enumerate() {
            assert!((at[k].as_f64().unwrap() - want).abs() < 1e-3, "{at}");
        }
    }

    #[test]
    fn a_mesh_past_the_limit_is_left_out_by_name() {
        let mut json = json!({ "features": [], "next_id": 4 });
        let mesh = |name: &str, n: usize| Mesh { component: None, name: name.into(), points: vec![0.125; n], triangles: vec![0; 3], visible: true };
        let nets = Nets { meshes: vec![(1, mesh("small", 9)), (1, mesh("huge", MOST / 6 + 1))], left: vec![("odd".into(), "why".into())] };
        let about = apply(&mut json, nets);
        assert_eq!((json["features"].as_array().unwrap().len(), &json["next_id"], &about["left"][1]["name"]), (1, &json!(2), &json!("huge")));
        assert_eq!(items(&about).iter().map(|i| i.4).collect::<Vec<_>>(), ["mesh", "body-mesh"]);
        assert_eq!(apply(&mut json, Nets::default()), Value::Null);
    }
}
