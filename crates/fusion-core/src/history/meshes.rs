//! The mesh bodies of a design (docs/fusion/FORMAT.md "Mesh bodies"). How they are written is
//! `crate::meshes`.

use std::collections::BTreeMap;

use super::*;

/// The list of a component's mesh bodies, a mesh body, and the two objects that lead to
/// its file.
const MESHES_OF: &str = "443807AD";
const BODY: &str = "EA90DA22";
const GEOMETRY: &str = "A8338A26";
const FILE: &str = "A1BAA3F6";

/// Where the place of a mesh body stands behind its head, and the byte that shows it.
const PLACE: usize = 22;
const SHOWN: usize = 12;

/// A mesh body as it stands in its component.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    /// The component's object.
    pub component: Option<u64>,
    pub name: String,
    /// The coordinates of its points one after the other, mm.
    pub points: Vec<f64>,
    /// The three points of each triangle one after the other, counter-clockwise from outside.
    pub triangles: Vec<u32>,
    pub visible: bool,
}

/// The mesh bodies of a design and those that are not read, each by its component, its name and why.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Meshes {
    pub read: Vec<Mesh>,
    pub left: Vec<(Option<u64>, String, &'static str)>,
}

/// The table `d` starts with (MessagePack): its numbers by name, a flag as 0 or 1, a list as it
/// stands.
fn table(d: &[u8]) -> Option<BTreeMap<String, Vec<u64>>> {
    fn number(d: &[u8], p: &mut usize) -> Option<u64> {
        let first = *d.get(*p)?;
        *p += 1;
        let wide = match first {
            0..=0x7f => return Some(first.into()),
            0xc2 | 0xc3 => return Some(u64::from(first == 0xc3)),
            0xcc..=0xcf => 1 << (first - 0xcc),
            _ => return None,
        };
        let bytes = d.get(*p..*p + wide)?;
        *p += wide;
        Some(bytes.iter().fold(0, |a, b| a << 8 | u64::from(*b)))
    }
    let mut p = 1;
    let mut out = BTreeMap::new();
    for _ in 0..d.first().filter(|b| **b >> 4 == 8)? & 15 {
        let long = usize::from(*d.get(p).filter(|b| **b >> 5 == 5)? & 31);
        let key = String::from_utf8_lossy(d.get(p + 1..p + 1 + long)?).into_owned();
        p += 1 + long;
        let list = d.get(p).filter(|b| **b >> 4 == 9).map(|b| b & 15);
        p += usize::from(list.is_some());
        out.insert(key, (0..list.unwrap_or(1)).map(|_| number(d, &mut p)).collect::<Option<_>>()?);
    }
    Some(out)
}

/// The words of four bytes in the block `d`, each list of `lists` of them one after the other: what
/// a block of several parts holds in each is one coordinate of every point.
fn words(d: &[u8]) -> Option<(BTreeMap<String, Vec<u64>>, Vec<Vec<[u8; 4]>>)> {
    let head = usize::from(u16::from_le_bytes(d.get(..2)?.try_into().ok()?));
    let about = table(d.get(2..2 + head)?)?;
    let mut rest = d.get(2 + head..)?;
    if let Some(parts) = about.get("S") {
        let mut lists = Vec::new();
        for part in parts {
            let (one, more) = rest.split_at_checked(usize::try_from(*part).ok()?)?;
            rest = more;
            let (inner, mut list) = words(one)?;
            // a part of parts, or one whose numbers are packed another way
            if list.len() != 1 || inner.keys().any(|k| k != "T") || inner.get("T") != about.get("T") {
                return None;
            }
            lists.append(&mut list);
        }
        return Some((about, lists));
    }
    let size = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
    // the byte behind the properties says how far back the packer looked
    let plain = if size == 0 { Vec::new() } else { crate::lzma::unpack(*rest.get(4)?, rest.get(6..)?, size)? };
    let list = plain.chunks(4).map(|w| w.try_into().ok()).collect::<Option<_>>()?;
    Some((about, vec![list]))
}

/// The points and the triangles in the `.paramesh` file `d`, in the file's own units.
fn geometry(d: &[u8]) -> Option<(Vec<[f32; 3]>, Vec<u32>)> {
    if !d.starts_with(b"\x89UDPMESH\r\n\x1a\n") {
        return None;
    }
    // the blocks: a size, a kind and the bytes
    let mut blocks = Vec::new();
    let mut p = 48;
    while p < d.len() {
        let size = usize::try_from(u64::from_le_bytes(d.get(p..p + 8)?.try_into().ok()?)).ok()?;
        let kind = u32::from_le_bytes(d.get(p + 8..p + 12)?.try_into().ok()?);
        blocks.push((kind, d.get(p + 12..(p + 12).checked_add(size)?)?));
        p += 12 + size;
    }
    let names = table(blocks.iter().find(|b| b.0 == 3)?.1)?;
    let block = |name: &str| {
        let at = *names.get(name)?.first()?;
        words(blocks.get(usize::try_from(at).ok()?).filter(|b| b.0 == 4)?.1)
    };
    let is = |about: &BTreeMap<String, Vec<u64>>, key: &str, value: u64| about.get(key).is_some_and(|v| v[..] == [value]);
    let (about, lists) = block("v")?;
    if !is(&about, "T", 3) || !is(&about, "D", 3) || about.contains_key("d") {
        return None;
    }
    let points: Vec<[f32; 3]> = match &lists[..] {
        [all] if all.len() % 3 == 0 => all.chunks(3).map(|p| [0, 1, 2].map(|k| f32::from_le_bytes(p[k]))).collect(),
        [x, y, z] if x.len() == y.len() && y.len() == z.len() => (0..x.len()).map(|k| [x[k], y[k], z[k]].map(f32::from_le_bytes)).collect(),
        _ => return None,
    };
    let (about, lists) = block("t")?;
    let [all] = &lists[..] else { return None };
    if !is(&about, "T", 1) || all.len() % 3 != 0 {
        return None;
    }
    let mut triangles: Vec<u32> = all.iter().map(|w| u32::from_le_bytes(*w)).collect();
    // each is what the next one has more than it, the last is itself
    match about.get("d").map(|d| &d[..]) {
        Some([1]) => (0..triangles.len().saturating_sub(1)).rev().for_each(|k| triangles[k] = triangles[k + 1].wrapping_sub(triangles[k])),
        None => {}
        _ => return None,
    }
    let fine = points.iter().flatten().all(|v| v.is_finite()) && triangles.iter().all(|t| (*t as usize) < points.len());
    (fine && !triangles.is_empty()).then_some((points, triangles))
}

/// The matrix of a mesh body by rows, from the file's units into mm, and whether it is shown.
fn placed(d: &[u8], at: usize) -> Option<([[f64; 4]; 4], bool)> {
    let mut c = Cursor { d, p: at + PLACE };
    // a byte 1: the points are in cm where they are, as those of a tessellated body
    let mut matrix = || match c.u8()? {
        1 => Some([0, 1, 2, 3].map(|r| [0, 1, 2, 3].map(|k| if r != k { 0.0 } else if r == 3 { 1.0 } else { MM }))),
        0 => {
            let mut m = structure::matrix(&mut c)?;
            m[..3].iter_mut().for_each(|row| row[..3].iter_mut().for_each(|v| *v *= MM));
            Some(m)
        }
        _ => None,
    };
    // it stands there twice
    let m = matrix()?;
    (matrix()? == m).then_some((m, d[at + SHOWN] != 0))
}

/// The number of a mesh body in its component: Fusion shows it for one without a name.
fn nth(d: &[u8], id: u64) -> Option<u32> {
    let (_, at) = structure::header(d, id)?;
    Cursor { d, p: at + 2 }.u32()
}

pub fn read(data: &[u8]) -> Meshes {
    let mut out = Meshes::default();
    let Ok((_, meta, bulk)) = structure::streams(data) else { return out };
    let Ok(meta) = structure::meta(&meta) else { return out };
    let Ok(design) = Design::new(&meta, &bulk) else { return out };
    let lists = design.of(MESHES_OF);
    if lists.is_empty() {
        return out;
    }
    let members = crate::zip::members(data).unwrap_or_default();
    let closed = views::closed(&design);
    for list in lists {
        let component = structure::last_reference(design.bytes(list), design.version).and_then(Ref::id);
        for body in design.refs_of(list, BODY) {
            let d = design.bytes(body);
            // behind its geometry a byte, its box and its name
            let geometry_of: BTreeSet<u64> = design.refs_of(body, GEOMETRY).into_iter().collect();
            let name = structure::references_at(d, &geometry_of, design.version).first().and_then(|&(_, p)| {
                let mut c = Cursor { d, p };
                design.reference(&mut c)?;
                c.u8()?;
                design.reference(&mut c)?;
                c.s16()
            });
            let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| nth(d, body).map_or("MeshBody".into(), |n| format!("MeshBody{n}")));
            let file = || {
                let of = |from: u64, group: &str| design.refs_of(from, group).first().copied();
                let object = of(of(body, GEOMETRY)?, FILE)?;
                let d = design.bytes(object);
                let refs = design.refs_of(object, GEOMETRY).into_iter().collect();
                let (_, p) = *structure::references_at(d, &refs, design.version).first()?;
                let mut c = Cursor { d, p };
                design.reference(&mut c)?;
                let file = c.s16()?;
                let member = members.iter().find(|m| m.name.contains("ParaMeshGeometry.BlobParts/") && m.name.rsplit('/').next() == Some(&file))?;
                crate::zip::read(data, member).ok()
            };
            let place = structure::header(d, body).and_then(|(_, at)| placed(d, at));
            match (place, file().map(|f| geometry(&f))) {
                (None, _) => out.left.push((component, name, "where it stands is not read")),
                (_, None) => out.left.push((component, name, "its triangles are not in the file")),
                (_, Some(None)) => out.left.push((component, name, "its triangles are not read")),
                (Some((m, visible)), Some(Some((points, mut triangles)))) => {
                    // the file has the points in single precision
                    let put = |p: [f32; 3]| [0, 1, 2].map(|r| ((m[r][3] + (0..3).map(|k| m[r][k] * f64::from(p[k])).sum::<f64>()) * 1e6).round() / 1e6 + 0.0);
                    let points = points.into_iter().flat_map(put).collect();
                    if dot(cross([m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]]), [m[0][2], m[1][2], m[2][2]]) < 0.0 {
                        triangles.chunks_mut(3).for_each(|t| t.swap(1, 2));
                    }
                    out.read.push(Mesh { component, name, points, triangles, visible: visible && !closed.contains(&body) });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_mesh_has_its_coordinates_in_three_lists() {
        let hex = "160084a14403a149c3a15393cd0025cd001ccd001ca15403040081a15403180000005d14000069a6614fe6620fd7616727dd44ae9d00012cfffba3ec\
            00040081a15403180000005d140000637ef35e3c40e8f7ffffe1008000040081a15403180000005d140000699e617565ebd8f7ffffe1008000";
        let block: Vec<u8> = (0..hex.len()).step_by(2).map(|k| u8::from_str_radix(&hex[k..k + 2], 16).unwrap()).collect();
        let (about, lists) = words(&block).unwrap();
        assert_eq!((&about["T"][..], about["S"].len()), (&[3][..], 3));
        let lists: Vec<Vec<f32>> = lists.iter().map(|l| l.iter().map(|w| f32::from_le_bytes(*w)).collect()).collect();
        assert_eq!(lists, [vec![0.0, 1.25, 2.5, 3.75, 5.0, 6.25], vec![7.0; 6], vec![0.0, 1.0, 0.0, 1.0, 0.0, 1.0]]);
        // cut off or damaged: not read
        assert!((0..block.len()).step_by(3).all(|n| words(&block[..n]).is_none_or(|w| w.1.concat().len() < 18)));
    }

    #[test]
    fn a_tessellated_body_is_a_mesh_and_its_solid_is_gone() {
        let data = std::fs::read(format!("{}/../../tests/fixtures/fusion/meshes/tessellated.f3d", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let found = read(&data);
        assert_eq!(found.left, []);
        // its points are in cm: a cylinder of radius 10 about x = -50, 10 high
        let [mesh] = &found.read[..] else { panic!("{:?}", found.read.len()) };
        assert_eq!((mesh.triangles.len(), mesh.visible), (396 * 3, true));
        assert!(mesh.points.chunks(3).all(|p| ((p[0] + 50.0).hypot(p[1]) - 10.0).abs() < 1e-4 && (p[2] == 0.0 || p[2] == 10.0)));
        let read = crate::import::read(&data, "two").unwrap();
        assert_eq!(read.bodies.len(), 1);
        let names: Vec<&str> = read.history[&0].as_ref().unwrap().features.iter().map(Feature::name).collect();
        assert!(names.last().unwrap().starts_with("Malla"), "{names:?}");
    }
}
