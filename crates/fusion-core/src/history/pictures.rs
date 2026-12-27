//! The pictures of a design (docs/fusion/FORMAT.md "Canvases and decals"): those on a plane and
//! those on a face. How they are written is `crate::pictures`.

use super::planes::Frame;
use super::*;

/// A canvas, the picture it holds and the name of a picture's file.
pub(super) const CANVAS: &str = "0EE4A83E";
const ON_PLANE: &str = "B2BEE56B";
/// A decal, the picture it holds and the triangles of the body it lies on.
pub(super) const DECAL: &str = "1339A425";
const ON_FACE: &str = "9A9B75AF";
const TRIANGLES: &str = "13412988";
const FILE_NAME: &str = "830A2A2B";
/// What stands behind the flags of a timeline item that say whether it is suppressed.
const ITEM_NAME: &str = "B7F34D7B";
/// How far (cm, and of a coordinate) a corner of a triangle may lie from a plane it is in: the
/// file has it in single precision.
const FLAT: f64 = 1e-5;
/// The cosine of the most two triangles of one round face are taken to turn from one another.
const ROUND: f64 = 0.9;

/// What a picture lies on.
#[derive(Debug, Clone, PartialEq)]
pub enum Under {
    /// An origin or a construction plane, by its object.
    Plane(u64),
    /// A face, by a point on it (mm) where the file tells one.
    Face(Option<[f64; 3]>),
}

/// A picture as it lies in its component.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// The component's object.
    pub component: Option<u64>,
    pub name: String,
    pub decal: bool,
    /// Its lower left, lower right and upper left corner, mm.
    pub corners: [[f64; 3]; 3],
    /// Where its plane has them for a canvas; the way a decal's face looks.
    pub normal: [f64; 3],
    pub under: Under,
    pub opacity: f64,
    pub visible: bool,
    /// A decal that goes on past the plane of the face in its middle.
    pub bent: bool,
    /// A decal whose face may be round, by its triangles.
    pub round: bool,
    /// The picture's file.
    pub data: Vec<u8>,
}

/// The pictures of a design and those that are not read, each by its name and why.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pictures {
    pub read: Vec<Picture>,
    pub left: Vec<(String, &'static str)>,
}

fn f32s<const N: usize>(c: &mut Cursor) -> Option<[f64; N]> {
    let mut out = [0.0; N];
    for v in &mut out {
        *v = f64::from(f32::from_le_bytes(c.take(4)?.try_into().ok()?));
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}

/// The point `u`, `v` of the plane `p` whose point is in cm, in mm.
fn at(p: &Frame, u: f64, v: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| (p[0][k] + u * p[1][k] + v * p[2][k]) * MM)
}

/// The width and the height in pixels of the PNG or JPEG file `d`.
pub fn pixels(d: &[u8]) -> Option<[u32; 2]> {
    let big = |at: usize, n: usize| Some(d.get(at..at + n)?.iter().fold(0u32, |a, b| a << 8 | u32::from(*b)));
    let out = if d.starts_with(b"\x89PNG\r\n\x1a\n") {
        [big(16, 4)?, big(20, 4)?]
    } else if d.starts_with(&[0xff, 0xd8]) {
        let mut p = 2;
        loop {
            while *d.get(p)? == 0xff && *d.get(p + 1)? == 0xff {
                p += 1;
            }
            let kind = d[p + 1];
            if d[p] != 0xff {
                return None;
            }
            // the start of a frame, but for the tables that share its numbers
            if (0xc0..=0xcf).contains(&kind) && ![0xc4, 0xc8, 0xcc].contains(&kind) {
                break [big(p + 7, 2)?, big(p + 5, 2)?];
            }
            p += if (0xd0..=0xd8).contains(&kind) || kind == 1 { 2 } else { 2 + big(p + 2, 2)?.max(2) as usize };
        }
    } else {
        return None;
    };
    (out[0] > 0 && out[1] > 0).then_some(out)
}

/// What the record `id` of a canvas's picture says, and the object of its file's name.
fn canvas(design: &Design, id: u64) -> Option<(Picture, u64)> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    c.take(6)?;
    let visible = c.u8()? != 0;
    let low = f64s::<4>(&mut c)?;
    let under = design.reference(&mut c)?.id()?;
    let [opacity] = f32s::<1>(&mut c)?;
    c.u8()?;
    let plane: Frame = [f64s(&mut c)?, f64s(&mut c)?, f64s(&mut c)?];
    design.reference(&mut c)?;
    design.reference(&mut c)?;
    c.u8()?;
    let file = design.reference(&mut c)?.id()?;
    c.u8()?;
    let high = f64s::<4>(&mut c)?;
    let name = c.s16()?;
    let square = (dot(plane[1], plane[1]) - 1.0).abs() < 1e-6 && (dot(plane[2], plane[2]) - 1.0).abs() < 1e-6 && dot(plane[1], plane[2]).abs() < 1e-6;
    let under = match design.group(under) {
        ORIGIN_PLANE => Under::Plane(under),
        _ => Under::Face(None),
    };
    square.then(|| {
        let corners = [at(&plane, low[0], low[1]), at(&plane, low[2], low[3]), at(&plane, high[0], high[1])];
        (Picture { component: None, name, decal: false, corners, normal: planes::normal(&plane), under, opacity, visible, bent: false, round: false, data: Vec::new() }, file)
    })
}

/// The corners of the triangles in the record `id`, cm: they end in front of the last of its parts.
fn corners(design: &Design, id: u64, count: usize) -> Option<Vec<[f64; 3]>> {
    let d = design.bytes(id);
    let end = rfind(d, &id.to_le_bytes())?.checked_sub(7)?;
    let mut c = Cursor { d: &d[..end], p: end.checked_sub(12 * count)? };
    (0..count).map(|_| f32s(&mut c)).collect()
}

/// What the record `id` of a decal's picture says, and the object of its file's name; or why it
/// is not carried over.
fn decal(design: &Design, id: u64) -> Option<Result<(Picture, u64), &'static str>> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    c.take(2)?;
    let triangles = design.reference(&mut c)?.id().filter(|t| design.group(*t) == TRIANGLES)?;
    let n = c.count(8)?;
    // where each corner of the body's triangles is in the picture, 0 to 1 from its lower left;
    // no number for some of those that are not under it
    let one = |d: &[u8]| f64::from(f32::from_le_bytes([d[0], d[1], d[2], d[3]]));
    let places: Vec<[f64; 2]> = c.take(8 * n)?.chunks_exact(8).map(|d| [one(d), one(&d[4..])]).collect();
    c.u32()?;
    let (x, y) = (f32s::<3>(&mut c)?, f32s::<3>(&mut c)?);
    let visible = c.u8()? != 0;
    c.take(2)?;
    design.reference(&mut c)?;
    c.take(17)?;
    let [opacity] = f32s::<1>(&mut c)?;
    design.reference(&mut c)?;
    c.u8()?;
    let file = design.reference(&mut c)?.id()?;
    c.take(4)?;
    let (normal, middle) = (f64s::<3>(&mut c)?, f64s::<3>(&mut c)?);
    let name = c.s16()?;
    let m = c.count(4)?;
    let picked: Vec<usize> = (0..m).map(|_| c.u32().map(|k| k as usize)).collect::<Option<_>>()?;
    if (dot(normal, normal) - 1.0).abs() > 1e-6 || dot(x, y).abs() > 1e-5 * dot(x, x) {
        return None;
    }
    let corners = corners(design, triangles, n)?;
    let off = |k: usize| {
        let p = corners[k];
        dot([0, 1, 2].map(|i| p[i] - middle[i]), normal).abs() > FLAT * p.iter().fold(1.0, |a: f64, v| a.max(v.abs()))
    };
    let known = |k: &usize| *k < n && places[*k].iter().all(|v| v.is_finite());
    if !picked.iter().all(known) {
        return None;
    }
    // the part of the face in the plane of its middle, from the triangle there on
    let middle_in = |t: &[usize]| {
        let side = |p: [f64; 2], q: [f64; 2]| (q[0] - p[0]) * (0.5 - p[1]) - (q[1] - p[1]) * (0.5 - p[0]);
        let s = [0, 1, 2].map(|k| side(places[t[k]], places[t[(k + 1) % 3]]));
        s.iter().all(|v| *v >= -1e-9) || s.iter().all(|v| *v <= 1e-9)
    };
    let (flat, rest): (Vec<&[usize]>, Vec<&[usize]>) = picked.chunks_exact(3).partition(|t| !t.iter().any(|k| off(*k)));
    let mut face: BTreeSet<usize> = flat.iter().filter(|t| middle_in(t)).flat_map(|t| t.iter().copied()).collect();
    loop {
        let before = face.len();
        for t in &flat {
            if t.iter().any(|k| face.contains(k)) {
                face.extend(t.iter());
            }
        }
        if face.len() == before {
            break;
        }
    }
    if face.is_empty() {
        return Some(Err("it lies on a face that is not flat: SolidCraft has a picture on a flat face only"));
    }
    // a triangle off the plane that reaches into the picture
    let into = |t: &[usize]| [0, 1].iter().all(|i| t.iter().any(|k| places[*k][*i] > 0.001) && t.iter().any(|k| places[*k][*i] < 0.999));
    let bent = rest.iter().any(|t| into(t));
    // a round face goes on past its facet in the middle by a small turn
    let turned = |t: &[usize]| {
        let [a, b, e] = [corners[t[0]], corners[t[1]], corners[t[2]]];
        let less = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
        let across = cross(less(b, a), less(e, a));
        dot(across, normal).abs() / dot(across, across).sqrt()
    };
    let round = rest.iter().any(|t| t.iter().filter(|k| face.contains(k)).count() == 2 && turned(t) > ROUND);
    // its sides as they would be if it were square: `sized` gives them the picture's
    let low = [0, 1, 2].map(|k| middle[k] - (x[k] + y[k]) / 2.0);
    let corner = |by: [f64; 3]| [0, 1, 2].map(|k| (low[k] + by[k]) * MM);
    let corners = [corner([0.0; 3]), corner(x), corner(y)];
    Some(Ok((Picture { component: None, name, decal: true, corners, normal, under: Under::Face(Some(middle.map(|v| v * MM))), opacity, visible, bent, round, data: Vec::new() }, file)))
}

/// Gives a decal, which the file has as a square of the same area, the sides of its picture.
fn sized(p: &mut Picture, [w, h]: [u32; 2]) {
    let long = (f64::from(w) / f64::from(h)).sqrt();
    let [low, right, up] = p.corners;
    let half = |to: [f64; 3], by: f64| [0, 1, 2].map(|k| (to[k] - low[k]) * by);
    let (old, new) = ([half(right, 0.5), half(up, 0.5)], [half(right, 0.5 * long), half(up, 0.5 / long)]);
    let from = [0, 1, 2].map(|k| low[k] + old[0][k] + old[1][k] - new[0][k] - new[1][k]);
    p.corners = [from, [0, 1, 2].map(|k| from[k] + 2.0 * new[0][k]), [0, 1, 2].map(|k| from[k] + 2.0 * new[1][k])];
}

/// The canvases and decals in effect of the design in the archive `data`.
pub fn read(data: &[u8]) -> Pictures {
    let mut out = Pictures::default();
    let Ok((_, meta, bulk)) = structure::streams(data) else { return out };
    let Ok(meta) = structure::meta(&meta) else { return out };
    let Ok(design) = Design::new(&meta, &bulk) else { return out };
    let mut all = design.of(CANVAS);
    all.extend(design.of(DECAL));
    if all.is_empty() {
        return out;
    }
    let states: BTreeSet<u64> = design.of(STATE).into_iter().collect();
    // the byte that says a feature is suppressed is also 1 for a canvas nothing came after
    let names: BTreeSet<u64> = design.of(ITEM_NAME).into_iter().collect();
    all.retain(|f| {
        let d = design.bytes(*f);
        let off = structure::references_at(d, &names, design.version).last().is_some_and(|&(_, p)| p >= 2 && d[p - 2..p] == [1, 0]);
        !off && structure::out_of_effect(d, &states, design.version) != Some(true)
    });
    let members = crate::zip::members(data).unwrap_or_default();
    let file = |object: u64| {
        let d = design.bytes(object);
        let name = Cursor { d, p: structure::header(d, object)?.1 + 2 }.s16()?;
        let member = members.iter().find(|m| m.name.contains("Images.BlobParts/") && m.name.rsplit('/').next() == Some(&name))?;
        crate::zip::read(data, member).ok()
    };
    for (&f, component) in all.iter().zip(components_of(&design, &all)) {
        let on_plane = design.group(f) == CANVAS;
        let kind = if on_plane { "Canvas" } else { "Decal" };
        let record = design.refs_of(f, if on_plane { ON_PLANE } else { ON_FACE });
        let read = |id: u64| if on_plane { canvas(&design, id).map(Ok) } else { decal(&design, id) };
        let (mut picture, object) = match record.first().and_then(|id| read(*id)) {
            Some(Ok(read)) => read,
            Some(Err(why)) => {
                out.left.push((kind.to_string(), why));
                continue;
            }
            None => {
                out.left.push((kind.to_string(), "it is not read"));
                continue;
            }
        };
        match Some(object).filter(|o| design.group(*o) == FILE_NAME).and_then(file) {
            None => out.left.push((picture.name, "its picture is not in the file")),
            Some(data) => match pixels(&data) {
                None => out.left.push((picture.name, "its picture is neither PNG nor JPEG")),
                Some(size) => {
                    if picture.decal {
                        sized(&mut picture, size);
                    }
                    out.read.push(Picture { component, data, ..picture });
                }
            },
        }
    }
    out
}

/// The face of the answer `around` that a picture on the plane `plane` lies on, `at` the point
/// and its number among those asked for: its name and a point of it. `Err`: whether a flat face
/// is there, which then has no name of its own.
pub(crate) fn face_under(plane: &Frame, at: Option<([f64; 3], usize)>, around: &Value) -> Result<(String, [f64; 3]), bool> {
    if at.is_some_and(|(p, k)| names::curved(k, p, around)) {
        return Err(false);
    }
    names::seat(*plane, at, true, around).map(|s| (s.name, s.at)).ok_or_else(|| names::any_flat(plane, around))
}

/// A plane of SolidCraft's origin that is the plane through `at` with the normal `n`.
pub(crate) fn origin_plane(at: [f64; 3], n: [f64; 3]) -> Option<(&'static str, [[f64; 3]; 3])> {
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let all = [[[0.0; 3], x, y], [[0.0; 3], x, z.map(|v| -v)], [[0.0; 3], y, z]];
    let same = |p: &&Frame| dot(at, planes::normal(p)).abs() < 1e-6 && dot(n, planes::normal(p)).abs() > 1.0 - 1e-9;
    let p = *all.iter().find(same)?;
    Some((planes::origin(&p)?, p))
}

/// SolidCraft's usual axes in the plane through `at` with the normal `n`.
pub(crate) fn any_axes(at: [f64; 3], n: [f64; 3]) -> [[f64; 3]; 3] {
    planes::usual(at, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Pictures {
        read(&std::fs::read(format!("{}/../../tests/fixtures/fusion/pictures/{name}.f3d", env!("CARGO_MANIFEST_DIR"))).unwrap())
    }

    fn close(a: [f64; 3], b: [f64; 3]) {
        assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1e-3), "{a:?} {b:?}");
    }

    #[test]
    fn a_canvas_stands_where_its_corners_are_and_a_suppressed_one_does_not() {
        let all = fixture("suppressed");
        let names: Vec<(&str, bool)> = all.read.iter().map(|p| (p.name.as_str(), p.decal)).collect();
        assert_eq!((names, all.left.len()), (vec![("Kept", false), ("On top", true)], 0));
        close(all.read[0].corners[0], [-8.75, -4.375, 0.0]);
        close(all.read[0].corners[1], [8.75, -4.375, 0.0]);
        close(all.read[0].corners[2], [-8.75, 4.375, 0.0]);
        assert_eq!((all.read[0].opacity, all.read[0].visible, pixels(&all.read[0].data)), (0.5, true, Some([80, 40])));
        // upside down: its lower corners stand above
        let turned = &fixture("mirrored").read[0];
        close(turned.corners[0], [-8.75, 4.375, 0.0]);
        close(turned.corners[2], [-8.75, -4.375, 0.0]);
    }

    #[test]
    fn a_decal_has_the_sides_of_its_picture_and_knows_a_flat_face_from_a_round_one() {
        let all = fixture("decals");
        let told: Vec<(&str, bool, bool)> = all.read.iter().map(|p| (p.name.as_str(), p.bent, p.round)).collect();
        assert_eq!(told[..2], [("Turned", false, false), ("Over the edge", true, false)]);
        assert_eq!((told[2].0, told[2].2), ("Round", true));
        // 25.495 mm by 12.748 mm, turned by 0.4 about (20, 15, 20)
        close(all.read[0].corners[0], [10.7407, 4.1650, 20.0]);
        close(all.read[0].corners[1], [34.2233, 14.0933, 20.0]);
        close(all.read[0].corners[2], [5.7766, 15.9063, 20.0]);
    }

    #[test]
    fn the_size_of_a_picture_is_read_from_its_file() {
        let jpeg = [0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc0, 0, 11, 8, 0, 40, 0, 80, 1];
        assert_eq!(pixels(&jpeg), Some([80, 40]));
        assert_eq!((pixels(&jpeg[..9]), pixels(b"BM123456"), pixels(b"")), (None, None, None));
    }
}
