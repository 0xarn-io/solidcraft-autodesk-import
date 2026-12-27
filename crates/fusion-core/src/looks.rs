//! The appearances and materials of a Fusion design (docs/fusion/FORMAT.md "Appearances and
//! materials", docs/fusion/MAPPING.md "Appearances and materials"): what the design's asset
//! package says of each ([`Package`]), what each body wears ([`of_design`]), and both
//! written into the SolidCraft design ([`apply`]).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

use serde_json::{json, Map, Value};

use crate::history::called::Called;
use crate::history::Around;
use crate::selfcheck::Host;
use crate::structure::{self, Cursor};
use crate::{zip, Blob};

/// The body object, and the record of an occurrence with an appearance of its own.
const BODY: &str = "D3937028-C20C-4E65-B010-94AD418A5C20";
const PLACED: &str = "10506394";
const OCCURRENCE: &str = "CE2913AA-CFE0-4F04-9102-24424ED3BCFA";
/// The attribute of a face with an appearance of its own.
pub(crate) const FACE_MARK: &[u8] = b"NEUTRON_Material_attrib_def";
/// What the package adds to an appearance's id for the record Fusion shows it by.
const SHOWN: &str = "_POST2015";
/// What the id of an appearance ends in that a body has from its material.
const OF_MATERIAL: &str = "_physmat_aspects";
/// The page of a record file, and its head in front of the pages.
const PAGE: usize = 0x88;
const HEAD: usize = 16;
/// The unit of a density, kg/m³.
const DENSITY: u32 = 0x0001_1001;
/// How opaque a see-through appearance is written: Fusion gives the colour light has after a
/// distance in the material, SolidCraft takes one number.
const SEE_THROUGH: f64 = 0.35;
/// The refraction index SolidCraft's own opaque looks have.
const IOR: f64 = 1.5;
/// The longest text of a record.
const MAX_TEXT: usize = 4096;

/// The mean colour (of the light, as sRGB) of the images Fusion's own appearances take their
/// colour from, by the image's name in the file: the file names an image and does not hold it.
const IMAGES: [(&str, [u8; 3]); 18] = [
    ("copper_raw_color.jpg", [226, 167, 153]),
    ("fabric_wire_grey.png", [131, 128, 125]),
    ("fabric_wire_light_brown.png", [163, 137, 99]),
    ("fabric_wire_white.png", [166, 165, 165]),
    ("foam04_color.jpg", [111, 109, 98]),
    ("galvanized_small_color.jpg", [208, 211, 208]),
    ("granite_base_color.jpg", [150, 149, 145]),
    ("granite_blue_pearl_color.jpg", [47, 50, 53]),
    ("granite_red_color.jpg", [145, 115, 96]),
    ("leather_aged_color.jpg", [157, 125, 103]),
    ("paper_base.png", [232, 232, 232]),
    ("polystyrene3_color.png", [231, 231, 231]),
    ("wood_bamboo_light_color.jpg", [215, 178, 116]),
    ("wood_cherry3_color.jpg", [159, 79, 41]),
    ("wood_mahogany_color.jpg", [104, 51, 34]),
    ("wood_oak_color.jpg", [182, 153, 113]),
    ("wood_pine_color.jpg", [231, 190, 135]),
    ("wood_walnut_color.jpg", [69, 37, 15]),
];

/// The materials SolidCraft has of its own (g/cm³): their names are taken.
const BUILT_IN: [(&str, f64); 14] = [
    ("Default", 1.29),
    ("Steel", 7.85),
    ("Stainless Steel", 8.0),
    ("Aluminum", 2.7),
    ("Brass", 8.5),
    ("Copper", 8.96),
    ("Titanium", 4.43),
    ("Cast Iron", 7.2),
    ("ABS Plastic", 1.06),
    ("PLA", 1.24),
    ("Nylon", 1.14),
    ("Polycarbonate", 1.2),
    ("Oak", 0.75),
    ("Glass", 2.5),
];

/// An appearance as SolidCraft can hold it.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub name: String,
    pub color: [u8; 3],
    pub opacity: f64,
    /// Its roughness; none for a see-through look, and none for a metal: SolidCraft's view
    /// shows a metal with a finish nearly black where nothing bright is reflected, Fusion's in
    /// its own colour (docs/fusion/MAPPING.md).
    pub roughness: Option<f64>,
    /// The image its colour stands for.
    pub image: Option<String>,
}

impl Look {
    fn json(&self) -> Value {
        let mut out = json!({ "name": self.name, "color": self.color, "opacity": self.opacity });
        if let Some(roughness) = self.roughness {
            out["pbr"] = json!({ "metallic": 0.0, "roughness": roughness, "dielectric_ior": IOR });
        }
        out
    }

    /// Its name and colour in a report.
    fn words(&self) -> String {
        let [r, g, b] = self.color;
        format!("\"{}\" #{r:02x}{g:02x}{b:02x}", self.name)
    }
}

/// A physical material.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub name: String,
    /// g/cm³.
    pub density: Option<f64>,
}

/// What a design's asset package holds, by the asset's id in upper case; an appearance that
/// cannot be carried over by its name and why.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Package {
    pub looks: BTreeMap<String, Worn>,
    pub materials: BTreeMap<String, Material>,
}

fn text(c: &mut Cursor) -> Option<String> {
    let n = c.u32()? as usize;
    if n > MAX_TEXT {
        return None;
    }
    Some(String::from_utf8_lossy(c.take(n)?).into_owned())
}

/// The assets connected to a property.
fn connected(c: &mut Cursor) -> Option<Vec<String>> {
    if c.u8()? == 0 {
        return Some(Vec::new());
    }
    c.u8()?;
    let n = c.count(4)?;
    (0..n).map(|_| Some(text(c)?.to_uppercase())).collect()
}

/// A colour with what is connected to it. Its colour space changes nothing: Fusion shows the
/// numbers as they are.
fn color(c: &mut Cursor) -> Option<([f64; 3], Vec<String>)> {
    let v = [c.f64()?, c.f64()?, c.f64()?];
    c.f64()?;
    let connected = connected(c)?;
    c.u32()?;
    text(c)?;
    Some((v, connected))
}

fn number(c: &mut Cursor) -> Option<(f64, Vec<String>)> {
    let v = c.f64()?;
    let connected = connected(c)?;
    text(c)?;
    Some((v, connected))
}

fn link(c: &mut Cursor) -> Option<()> {
    connected(c)?;
    text(c).map(|_| ())
}

/// A record file: its pages.
struct Pages<'a>(&'a [u8]);

impl Pages<'_> {
    /// The record that starts on the page `at`.
    fn record(&self, at: usize) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let mut at = Some(at);
        let mut first = true;
        for _ in 0..=self.0.len() / PAGE {
            let Some(page) = at else { return Some(out) };
            let from = HEAD.checked_add(page.checked_mul(PAGE)?)?;
            let page = self.0.get(from..from + PAGE)?;
            let next = i32::from_le_bytes(page[..4].try_into().ok()?);
            let used = u16::from_le_bytes([page[4], page[5]]) as usize;
            let starts = u16::from_le_bytes([page[6], page[7]]) == 1;
            if starts != first {
                return None;
            }
            out.extend(page.get(8..8 + used)?);
            first = false;
            at = usize::try_from(next).ok();
        }
        None
    }
}

/// What an appearance record shows; `from`: the records its colour is taken from.
struct Shown {
    color: [f64; 3],
    from: Vec<String>,
    metal: bool,
    clear: bool,
    roughness: Option<f64>,
}

/// Reads the values of an appearance record of the schema `schema`, `c` behind its texts.
fn shown(schema: &str, c: &mut Cursor) -> Option<Shown> {
    let mut main = None;
    if schema == "PrismGlazingSchema" {
        c.u8()?;
        color(c)?;
        main = Some(color(c)?);
        number(c)?;
    }
    c.u32()?;
    match schema {
        "PrismMetalSchema" => main = Some(color(c)?),
        "PrismOpaqueSchema" => {
            main = Some(color(c)?);
            c.u8()?;
            number(c)?;
            c.u32()?;
            c.f64()?;
            color(c)?;
            c.u32()?;
            c.f64()?;
            color(c)?;
            c.u8()?;
        }
        "PrismLayeredSchema" => {
            number(c)?;
            color(c)?;
            main = Some(color(c)?);
            number(c)?;
            number(c)?;
            c.u32()?;
            link(c)?;
            number(c)?;
            number(c)?;
        }
        "PrismTransparentSchema" | "PrismGlazingSchema" => {}
        _ => return None,
    }
    c.u32()?;
    color(c)?;
    number(c)?;
    link(c)?;
    c.u32()?;
    link(c)?;
    number(c)?;
    let (roughness, mapped) = number(c)?;
    text(c)?;
    if schema == "PrismTransparentSchema" {
        main = Some(([c.f64()?, c.f64()?, c.f64()?], Vec::new()));
        c.f64()?;
        c.u32()?;
        c.u32()?;
        c.f64()?;
        c.f64()?;
    }
    c.u32()?;
    let (color, from) = main.filter(|_| c.p == c.d.len())?;
    Some(Shown {
        color,
        from,
        metal: schema == "PrismMetalSchema",
        clear: matches!(schema, "PrismTransparentSchema" | "PrismGlazingSchema"),
        roughness: (mapped.is_empty() && roughness.is_finite()).then_some(roughness),
    })
}

/// The name of the image file a texture record names.
fn image(record: &[u8]) -> Option<String> {
    let named = |at: usize| -> Option<String> {
        let n = u32::from_le_bytes(record.get(at..at + 4)?.try_into().ok()?) as usize;
        let t = std::str::from_utf8(record.get(at + 4..at.checked_add(4)?.checked_add(n)?)?).ok()?;
        let (stem, kind) = t.rsplit_once('.')?;
        let image = ["jpg", "jpeg", "png", "tif", "tiff", "bmp"].iter().any(|k| kind.eq_ignore_ascii_case(k));
        (image && !stem.is_empty()).then(|| t.rsplit(['/', '\\', '|']).next().unwrap_or(t).to_string())
    };
    (0..record.len()).find_map(named)
}

/// The name a user reads: the asset's own, or what Fusion's library calls it where the asset
/// has its library id for a name.
fn display(mut c: Cursor, material: bool) -> Option<String> {
    text(&mut c)?;
    c.u8()?;
    let own = text(&mut c)?;
    let id = text(&mut c)?;
    c.u32()?;
    let library = (|| {
        text(&mut c)?;
        text(&mut c)?;
        text(&mut c)
    })();
    let coded = own.is_empty() || own == id || own.starts_with("Prism-") || material && own.starts_with("PrismMaterial-");
    let name = library.filter(|n| coded && !n.trim().is_empty()).unwrap_or(own);
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    // SolidCraft takes 128 bytes for a material's name
    let mut cut = name.trim();
    while cut.len() > 100 {
        cut = &cut[..cut.char_indices().next_back()?.0];
    }
    Some(cut.trim_end().to_string()).filter(|n| !n.is_empty())
}

impl Package {
    /// The packages of the design in the archive `data`.
    pub fn of(data: &[u8]) -> Package {
        let mut out = Package::default();
        for member in zip::members(data).unwrap_or_default().iter().filter(|m| m.name.ends_with(".protein")) {
            if let Ok(package) = zip::read(data, member) {
                out.add(&package);
            }
        }
        out
    }

    fn add(&mut self, package: &[u8]) {
        let members = zip::members(package).unwrap_or_default();
        let read = |name: &str| {
            let member = members.iter().find(|m| m.name.rsplit('/').next() == Some(name))?;
            zip::read(package, member).ok()
        };
        let (Some(toc), Some(values), Some(names)) = (read("AssetTableOfContents.bin"), read("InstanceProperties.bin"), read("DefinitionIteratorProperties.bin")) else {
            return;
        };
        let (values, names) = (Pages(&values), Pages(&names));
        // (id in upper case, page of its name, page of its values, schema)
        let mut assets: Vec<(String, usize, usize, String)> = Vec::new();
        let mut c = Cursor { d: &toc, p: 0 };
        while c.p < toc.len() {
            let mut entry = || {
                let id = text(&mut c)?.to_uppercase();
                text(&mut c)?;
                Some((id, c.u32()? as usize, c.u32()? as usize, text(&mut c)?))
            };
            let Some(entry) = entry() else { break };
            assets.push(entry);
        }
        let record = |id: &str| assets.iter().find(|a| a.0 == id).and_then(|a| Some((a, values.record(a.2)?)));
        for (id, name, value, schema) in &assets {
            let Some(d) = values.record(*value) else { continue };
            let mut c = Cursor { d: &d, p: 0 };
            // the schema, the asset, its id in the library, the library, one more
            if (0..5).any(|_| text(&mut c).is_none()) {
                continue;
            }
            let called = |material| names.record(*name).and_then(|d| display(Cursor { d: &d, p: 0 }, material));
            if schema == "PhysMatSchema" {
                let parts = ids(&d, 1).into_iter().map(|(_, id)| id.to_uppercase());
                let density = parts.filter_map(|i| record(&i)).filter(|(a, _)| a.3.starts_with("Structural")).find_map(|(_, d)| density(&d));
                if let Some(name) = called(true) {
                    self.materials.insert(id.clone(), Material { name, density });
                }
            } else if schema.starts_with("Prism") {
                let name = called(false).unwrap_or_else(|| "Fusion appearance".into());
                let look = shown(schema, &mut c).ok_or_else(|| (name.clone(), format!("a {schema} that is not read"))).and_then(|s| {
                    let image = s.from.iter().find_map(|i| record(i).and_then(|(_, d)| image(&d)));
                    let mean = |file: &str| IMAGES.iter().find(|i| i.0.eq_ignore_ascii_case(file)).map(|i| i.1);
                    let color = match (&image, s.from.is_empty()) {
                        (_, true) => s.color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8),
                        (Some(file), _) => mean(file).ok_or_else(|| (name.clone(), format!("its colour is the image {file}, which the file does not hold")))?,
                        (None, _) => return Err((name.clone(), "its colour comes from a pattern that is not read".into())),
                    };
                    let roughness = s.roughness.unwrap_or(0.5).clamp(0.0, 1.0);
                    Ok(Look {
                        name: name.clone(),
                        color,
                        opacity: if s.clear { SEE_THROUGH } else { 1.0 },
                        roughness: (!s.clear && !s.metal).then_some((roughness * 1000.0).round() / 1000.0),
                        image,
                    })
                });
                self.looks.insert(id.clone(), look);
            }
        }
    }

    /// The record Fusion shows the appearance `id` by.
    fn look(&self, id: &str) -> Option<&Worn> {
        let id = id.to_uppercase();
        self.looks.get(&format!("{id}{SHOWN}")).or_else(|| self.looks.get(&id))
    }
}

/// The density (g/cm³) of a structural record: the first of its numbers that has the unit of
/// one, which stands right behind the damping.
fn density(d: &[u8]) -> Option<f64> {
    let mut c = Cursor { d, p: 0 };
    for _ in 0..5 {
        text(&mut c)?;
    }
    let unit = |at: usize| d.get(at..at + 4).is_some_and(|b| b == DENSITY.to_le_bytes());
    let at = (c.p..c.p + 40).find(|&at| unit(at))?;
    let v = Cursor { d, p: at + 4 }.f64()? / 1000.0;
    (v > 0.0 && v <= 1000.0).then(|| (v * 1e6).round() / 1e6)
}

/// The GUIDs written as texts of 36 characters of `width` bytes each in `d`, with where each
/// starts.
fn ids(d: &[u8], width: usize) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut p = 0;
    let read = |p: usize| -> Option<String> {
        if d.get(p..p + 4)? != 36u32.to_le_bytes() {
            return None;
        }
        let t = d.get(p + 4..p + 4 + 36 * width)?;
        let guid = t.chunks(width).enumerate().all(|(k, c)| c[1..].iter().all(|b| *b == 0) && if matches!(k, 8 | 13 | 18 | 23) { c[0] == b'-' } else { c[0].is_ascii_hexdigit() });
        guid.then(|| t.iter().step_by(width).map(|b| *b as char).collect())
    };
    while p < d.len() {
        match read(p) {
            Some(id) => {
                out.push((p, id));
                p += 4 + 36 * width;
            }
            None => p += 1,
        }
    }
    out
}

/// An appearance something wears, or the name of one that is not carried over and why.
pub type Worn = Result<Look, (String, String)>;

/// What a body wears.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dress {
    /// The appearance, the body's own (`own`) or its material's.
    pub look: Option<Worn>,
    pub own: bool,
    pub material: Option<Material>,
    /// The faces with an appearance of their own: the mark each has in the body's blob.
    pub faces: Vec<(String, Worn)>,
    /// The file hides the body.
    pub hidden: bool,
    /// Its object, and what the file calls it.
    pub body: u64,
    pub called: Option<Called>,
}

/// What a design's bodies wear, by the ids of their body objects, and its placements with an
/// appearance: the occurrences from the root component down.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Clothes {
    pub bodies: BTreeMap<u64, Dress>,
    pub placed: Vec<(Vec<u64>, Worn)>,
    /// The occurrences the file hides, each by the occurrences from the root component down.
    pub hidden: Vec<Vec<u64>>,
}

/// What the body object `d` says its body wears: in front of the material the faces, each
/// mark in front of its appearance, behind it the appearance of the body.
fn dress(d: &[u8], package: &Package) -> Dress {
    let mut out = Dress::default();
    let mut before: Option<String> = None;
    let of_material: Vec<u8> = OF_MATERIAL.encode_utf16().flat_map(u16::to_le_bytes).collect();
    for (at, id) in ids(d, 2) {
        if let Some(material) = package.materials.get(&id.to_uppercase()).filter(|_| out.material.is_none()) {
            out.material = Some(material.clone());
            before = None;
        } else if let Some(look) = package.look(&id) {
            match (&out.material, before.take()) {
                (None, Some(mark)) => out.faces.push((mark, look.clone())),
                (Some(_), _) if out.look.is_none() => {
                    out.own = !d[at..].windows(of_material.len()).any(|w| w == of_material);
                    out.look = Some(look.clone());
                }
                _ => {}
            }
        } else {
            before = Some(id);
        }
    }
    out
}

/// What the bodies and placements of the design in the archive `data` wear.
pub fn of_design(data: &[u8]) -> Clothes {
    let mut out = Clothes::default();
    let package = Package::of(data);
    let Ok((_, meta, bulk)) = structure::streams(data) else { return out };
    let Ok(meta) = structure::meta(&meta) else { return out };
    let Ok(objects) = structure::objects(&meta, &bulk) else { return out };
    let of = |guid: &str| -> BTreeSet<u64> { meta.classes.iter().filter(|c| c.guid.starts_with(guid)).flat_map(|c| c.objects.iter().copied()).collect() };
    let (hidden, paths, mut names) = crate::history::views::hidden(data);
    out.hidden = paths;
    for id in of(BODY) {
        if let Some(d) = objects.get(&id) {
            out.bodies.insert(id, Dress { hidden: hidden.contains(&id), body: id, called: names.remove(&id), ..dress(d, &package) });
        }
    }
    let occurrences = of(OCCURRENCE);
    for d in of(PLACED).iter().filter_map(|id| objects.get(id)) {
        let Some((at, look)) = ids(d, 2).into_iter().find_map(|(at, id)| Some((at, package.look(&id)?.clone()))) else { continue };
        // the path stands in front of the appearance
        let path: Vec<u64> = structure::references_at(&d[..at], &occurrences, meta.version).into_iter().map(|r| r.0).collect();
        if !path.is_empty() {
            out.placed.push((path, look));
        }
    }
    out
}

/// A body of the design with what it wears.
#[derive(Debug, Clone)]
pub struct Body {
    /// Its component in the SolidCraft design.
    pub component: u64,
    /// What SolidCraft measured of it alone (`volume`, `center` in mm), for each piece; none
    /// when it was not asked.
    pub pieces: Vec<Value>,
    pub dress: Dress,
    /// For each of [`Dress::faces`] the points on the faces with that mark (mm, the
    /// component's coordinates).
    pub points: Vec<Vec<[f64; 3]>>,
}

/// Where a component is placed in the design: rotation by rows and translation in mm, and the
/// appearance the placement has or one it is in.
#[derive(Debug, Clone)]
pub struct Place {
    pub rotation: [[f64; 3]; 3],
    pub translation: [f64; 3],
    pub look: Option<Worn>,
}

impl Place {
    /// The point of the component that stands at `p` in the design.
    pub(crate) fn back(&self, p: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| (0..3).map(|k| self.rotation[k][i] * (p[k] - self.translation[k])).sum())
    }

    pub(crate) fn put(&self, p: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|i| (0..3).map(|k| self.rotation[i][k] * p[k]).sum::<f64>() + self.translation[i])
    }
}

/// Everything worn in a design that is written.
#[derive(Debug, Clone, Default)]
pub struct Wardrobe {
    pub bodies: Vec<Body>,
    pub places: BTreeMap<u64, Vec<Place>>,
}

/// The appearance of each placement of the chains `chain` of occurrences (design, object id)
/// from the root down, by the overrides `placed` of each design: the innermost holds.
pub fn override_of<'a>(chain: &[(usize, u64)], placed: &'a BTreeMap<usize, Vec<(Vec<u64>, Worn)>>) -> Option<&'a Worn> {
    (0..chain.len()).rev().find_map(|end| {
        let ends = |design: usize, path: &[u64]| path.len() <= end + 1 && chain[end + 1 - path.len()..=end].iter().zip(path).all(|(c, p)| *c == (design, *p));
        placed.get(&chain[end].0)?.iter().rfind(|(path, _)| ends(chain[end].0, path)).map(|p| &p.1)
    })
}

/// The points on the faces of `blob` with a mark, by the mark; an empty list where none is
/// found.
pub(crate) fn marked(blob: &Blob) -> BTreeMap<String, Vec<[f64; 3]>> {
    let mut out: BTreeMap<String, Vec<[f64; 3]>> = BTreeMap::new();
    let Ok((parsed, stream)) = crate::parsed(blob) else { return out };
    for face in autodesk_core::brep::marked_faces(&parsed, &stream, FACE_MARK) {
        let point = crate::history::marked_point(&face);
        out.entry(face.mark.to_uppercase()).or_default().extend(point);
    }
    out
}

/// The value most of `of` have, the first of several.
fn most<T: PartialEq>(of: impl Iterator<Item = T>) -> Option<T> {
    let mut count: Vec<(T, usize)> = Vec::new();
    for v in of {
        match count.iter_mut().find(|c| c.0 == v) {
            Some(c) => c.1 += 1,
            None => count.push((v, 1)),
        }
    }
    let best = count.iter().map(|c| c.1).max()?;
    count.into_iter().find(|c| c.1 == best).map(|c| c.0)
}

/// How near (mm, and of the volume) a body SolidCraft lists must be to the stored one.
const NEAR: f64 = 0.02;
const SAME_VOLUME: f64 = 1e-4;

/// For each body and piece of `bodies` its name among `listed`, the bodies of an
/// `inspect.measure` of the whole design, and the placement it stands at there: SolidCraft
/// names the copies of the other placements by the same name with the placement behind it.
fn names<'a>(wardrobe: &Wardrobe, listed: &'a [Value]) -> Vec<Vec<Option<(&'a str, usize)>>> {
    let place = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]);
    let all: Vec<(&str, f64, [f64; 3])> = listed.iter().filter_map(|b| {
        let own = crate::selfcheck::as_sheet(b);
        Some((b["name"].as_str()?, own["volume_mm3"].as_f64()?, place(&own["center_of_mass"])?))
    }).collect();
    let mut taken: BTreeSet<&str> = BTreeSet::new();
    let mut find = |body: &Body, piece: &Value| {
        let (volume, center) = (piece["volume"].as_f64()?, place(&piece["center"])?);
        let mut found: Vec<(&str, usize)> = Vec::new();
        for (k, at) in wardrobe.places.get(&body.component)?.iter().enumerate() {
            let want = at.put(center);
            let here = |b: &&(&'a str, f64, [f64; 3])| !taken.contains(b.0) && (b.1 - volume).abs() <= SAME_VOLUME * volume.abs().max(1.0) && (0..3).all(|i| (b.2[i] - want[i]).abs() <= NEAR);
            found.extend(all.iter().filter(here).map(|b| (b.0, k)));
        }
        let best = found.into_iter().min_by_key(|f| f.0.len())?;
        taken.insert(best.0);
        Some(best)
    };
    wardrobe.bodies.iter().map(|b| b.pieces.iter().map(|p| find(b, p)).collect()).collect()
}

/// Writes what the bodies wear into `document`. A component gets the look most of its bodies
/// have; what is said of one body or face needs the name SolidCraft gives it: from `listed`,
/// the bodies it measured in this very document, or else by opening it once with `host`.
/// `looks`: false leaves the appearances out (the option `status_colors`) and writes the
/// materials alone. Returned: what was written, for the report ([`items`]).
pub fn apply(document: &mut Value, wardrobe: &Wardrobe, listed: Option<Vec<Value>>, mut host: Option<&mut dyn Host>, looks: bool) -> Value {
    let in_document: BTreeSet<u64> = document["components"].as_array().into_iter().flatten().filter_map(|c| c["id"].as_u64()).collect();
    let mut used: Vec<(Look, usize)> = Vec::new();
    let mut unknown: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut note = |worn: &Worn| match worn {
        Ok(look) => match used.iter_mut().find(|u| u.0 == *look) {
            Some(u) => u.1 += 1,
            None => used.push((look.clone(), 1)),
        },
        Err(why) => *unknown.entry(why.clone()).or_insert(0) += 1,
    };
    let mut of_component: BTreeMap<u64, Look> = BTreeMap::new();
    let mut placements_differ = 0usize;
    // the look of each body, as its component's most common placement shows it
    let mut wears: Vec<Option<Look>> = vec![None; wardrobe.bodies.len()];
    for id in wardrobe.bodies.iter().map(|b| b.component).collect::<BTreeSet<u64>>() {
        let own: Vec<usize> = (0..wardrobe.bodies.len()).filter(|k| wardrobe.bodies[*k].component == id).collect();
        let places = wardrobe.places.get(&id).map(Vec::as_slice).unwrap_or_default();
        let placed = most(places.iter().map(|p| p.look.as_ref())).flatten();
        if own.iter().any(|k| !wardrobe.bodies[*k].dress.own) {
            placements_differ += places.iter().filter(|p| p.look.as_ref() != placed).count();
        }
        for &k in &own {
            let dress = &wardrobe.bodies[k].dress;
            let worn = if dress.own { dress.look.as_ref() } else { placed.or(dress.look.as_ref()) };
            worn.into_iter().for_each(&mut note);
            wears[k] = worn.and_then(|w| w.as_ref().ok()).cloned();
        }
        if let Some(look) = most(own.iter().filter_map(|k| wears[*k].as_ref())) {
            of_component.insert(id, look.clone());
        }
    }
    let faces: usize = wardrobe.bodies.iter().map(|b| b.dress.faces.len()).sum();
    wardrobe.bodies.iter().flat_map(|b| &b.dress.faces).for_each(|f| note(&f.1));
    let mut report = json!({
        "looks": used.iter().map(|(l, n)| json!({ "look": l.words(), "count": n, "image": l.image, "clear": l.opacity < 1.0 })).collect::<Vec<Value>>(),
        "unknown": unknown.iter().map(|((name, why), n)| json!({ "name": name, "why": why, "count": n })).collect::<Vec<Value>>(),
        "placements_differ": placements_differ,
        "faces": faces,
        "written": looks,
    });
    // what one body wears, by its number
    let apart: Vec<usize> = (0..wears.len()).filter(|k| looks && wears[*k].is_some() && wears[*k].as_ref() != of_component.get(&wardrobe.bodies[*k].component)).collect();
    let with_material = wardrobe.bodies.iter().filter(|b| b.dress.material.is_some()).count();
    let hidden: Vec<usize> = (0..wears.len()).filter(|k| wardrobe.bodies[*k].dress.hidden).collect();
    let asks = !apart.is_empty() || !hidden.is_empty() || with_material > 0 || looks && faces > 0;
    let listed = match (asks, listed, host.as_mut()) {
        (false, _, _) => Ok(Vec::new()),
        (_, Some(listed), _) => Ok(listed),
        (_, None, None) => Err("SolidCraft was not asked for the bodies' names".to_string()),
        (_, None, Some(host)) => {
            let staged = &*document;
            host.look(&mut |out: &mut dyn Write| serde_json::to_writer(out, staged).map_err(std::io::Error::other)).map(|r| r["bodies"].as_array().cloned().unwrap_or_default())
        }
    };
    if let Err(why) = &listed {
        report["unnamed"] = json!(why);
    }
    let listed = listed.unwrap_or_default();
    let named = names(wardrobe, &listed);
    let found = |k: usize| named[k].iter().flatten().map(|n| n.0);
    // the bodies that are not shown
    for &k in &hidden {
        crate::history::views::hide(document, wardrobe.bodies[k].component, &found(k).collect::<Vec<_>>());
    }
    report["hidden_missed"] = json!(hidden.iter().filter(|k| found(**k).next().is_none()).count());
    // the materials
    let mut materials: Vec<(String, Option<f64>, usize)> = Vec::new();
    let mut taken: BTreeMap<String, (Material, bool)> = BTreeMap::new();
    let mut of_body = Map::new();
    let mut missed = 0usize;
    for (k, body) in wardrobe.bodies.iter().enumerate() {
        let Some(m) = &body.dress.material else { continue };
        if found(k).next().is_none() {
            missed += 1;
            continue;
        }
        let Some(density) = m.density else { continue };
        let called = material_name(m, density, &mut taken);
        for body in found(k) {
            of_body.insert(body.to_string(), json!(called));
        }
        match materials.iter_mut().find(|x| x.0 == called) {
            Some(x) => x.2 += 1,
            None => materials.push((called, Some(density), 1)),
        }
    }
    report["materials"] = json!(materials.iter().map(|(name, density, n)| json!({ "name": name, "density_g_cm3": density, "count": n })).collect::<Vec<Value>>());
    report["materials_missed"] = json!(missed);
    if !of_body.is_empty() {
        document["materials"] = Value::Object(of_body);
        let made: Vec<Value> = taken.iter().filter(|(_, (_, built_in))| !built_in).map(|(name, (m, _))| json!({ "name": name, "density": m.density })).collect();
        if !made.is_empty() {
            document["user_materials"] = json!(made);
        }
    }
    if !looks {
        return report;
    }
    let mut worn = Map::new();
    let all: Map<String, Value> = of_component.iter().filter(|(id, _)| in_document.contains(id)).map(|(id, look)| (id.to_string(), look.json())).collect();
    if !all.is_empty() {
        worn.insert("components".into(), Value::Object(all));
    }
    let bodies: Map<String, Value> = apart.iter().flat_map(|&k| found(k).map(|n| (n.to_string(), k)).collect::<Vec<_>>()).filter_map(|(n, k)| Some((n, wears[k].as_ref()?.json()))).collect();
    report["bodies_missed"] = json!(apart.iter().filter(|k| found(**k).next().is_none()).count());
    if !bodies.is_empty() {
        worn.insert("bodies".into(), Value::Object(bodies));
    }
    let (faces, missed) = face_looks(document, wardrobe, &named, &mut host);
    report["faces_missed"] = json!(missed);
    if !faces.is_empty() {
        worn.insert("faces".into(), json!(faces));
    }
    if !worn.is_empty() {
        document["appearances"] = Value::Object(worn);
    }
    report
}

/// The name the material `m` goes by: its own unless another one or one of SolidCraft's has
/// it with another density.
fn material_name(m: &Material, density: f64, taken: &mut BTreeMap<String, (Material, bool)>) -> String {
    for k in 1.. {
        let name = if k == 1 { m.name.clone() } else { format!("{} ({k})", m.name) };
        let built_in = BUILT_IN.iter().find(|b| b.0.eq_ignore_ascii_case(&name));
        if let Some((own, dense)) = built_in {
            if (dense - density).abs() > 1e-9 {
                continue;
            }
            taken.insert(own.to_string(), (m.clone(), true));
            return own.to_string();
        }
        match taken.iter().find(|t| t.0.eq_ignore_ascii_case(&name)) {
            Some((own, (other, _))) if other.density == m.density => return own.clone(),
            Some(_) => {}
            None => {
                taken.insert(name.clone(), (m.clone(), false));
                return name;
            }
        }
    }
    unreachable!("the numbers do not end")
}

/// The faces with a look of their own as the document lists them, each by the point and,
/// where SolidCraft tells it, by the name of the face, which keeps the look on it when the
/// body changes; and how many are not placed.
fn face_looks(document: &Value, wardrobe: &Wardrobe, named: &[Vec<Option<(&str, usize)>>], host: &mut Option<&mut dyn Host>) -> (Vec<Value>, usize) {
    // (body's name, the point in the component, the point in the design, the look)
    let mut found: Vec<(&str, [f64; 3], [f64; 3], &Look)> = Vec::new();
    let mut missed = 0;
    for (body, names) in wardrobe.bodies.iter().zip(named) {
        for ((_, worn), points) in body.dress.faces.iter().zip(&body.points) {
            let Ok(look) = worn else { continue };
            // a body of several pieces: which of them has the face is not told
            let [Some((name, at))] = names[..] else {
                missed += 1;
                continue;
            };
            if points.is_empty() {
                missed += 1;
            }
            let place = &wardrobe.places[&body.component][at];
            found.extend(points.iter().map(|p| (name, *p, place.put(*p), look)));
        }
    }
    let mut own: BTreeMap<String, Vec<[f64; 3]>> = BTreeMap::new();
    for f in &found {
        own.entry(f.0.to_string()).or_default().push(f.2);
    }
    let at = document["features"].as_array().map_or(0, Vec::len);
    let told = match host.as_mut().filter(|_| !found.is_empty()) {
        Some(host) => {
            let asked = Around { at, faces: true, own: own.clone(), ..Around::default() };
            host.around(&mut |out| serde_json::to_writer(out, document).map_err(std::io::Error::other), &[asked]).ok().and_then(|mut r| r.pop()).unwrap_or_default()
        }
        None => Value::Null,
    };
    let mut nth: BTreeMap<&str, usize> = BTreeMap::new();
    let looks = found.iter().map(|&(body, point, there, look)| {
        let k = nth.entry(body).or_insert(0);
        *k += 1;
        let mut out = json!({ "body": body, "point": point.map(autodesk_core::geom::num), "look": look.json() });
        if let Some(name) = crate::history::face_name(*k - 1, there, body, &told) {
            out["name"] = json!(name);
        }
        out
    });
    (looks.collect(), missed)
}

/// The most appearances or materials one item names.
const MOST_NAMED: usize = 12;

fn listed(of: &[Value], one: impl Fn(&Value) -> String) -> String {
    let mut out: Vec<String> = of.iter().take(MOST_NAMED).map(one).collect();
    if of.len() > MOST_NAMED {
        out.push(format!("and {} more", of.len() - MOST_NAMED));
    }
    out.join("; ")
}

fn counted(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The report's items for what [`apply`] wrote: (severity, title, subject, message, code).
pub fn items(about: &Value) -> Vec<(&'static str, &'static str, String, String, &'static str)> {
    let mut out = Vec::new();
    let n = |key: &str| about[key].as_u64().unwrap_or(0);
    let list = |key: &str| about[key].as_array().cloned().unwrap_or_default();
    let count = |v: &Value| v["count"].as_u64().unwrap_or(0);
    let text = |v: &Value, key: &str| v[key].as_str().unwrap_or_default().to_string();
    let (looks, written) = (list("looks"), about["written"] == true);
    if !looks.is_empty() {
        let named = listed(&looks, |l| format!("{} × {}", text(l, "look"), count(l)));
        let clear = if looks.iter().any(|l| l["clear"] == true) { format!(". A see-through one is written {:.0} % opaque: SolidCraft has one number for it", SEE_THROUGH * 100.0) } else { String::new() };
        let message = match written {
            true => format!("The bodies and faces have the colours of their Fusion appearances: {named}{clear}"),
            false => format!("Not shown while the option \"Colour by import result\" is on: its colours take the place of the Fusion appearances. Without the option: {named}"),
        };
        out.push(("info", "Fusion appearances", counted(looks.len() as u64, "appearance", "appearances"), message, "appearance"));
    }
    let images: Vec<Value> = looks.iter().filter(|l| l["image"].is_string()).cloned().collect();
    if !images.is_empty() && written {
        out.push(("degraded", "Images of appearances not carried over", counted(images.len() as u64, "appearance", "appearances"), format!("The Fusion file names these images and does not hold them; the appearance has the mean colour of the image instead: {}", listed(&images, |l| format!("{}: {}", text(l, "look"), text(l, "image")))), "appearance-image"));
    }
    let unknown = list("unknown");
    if !unknown.is_empty() {
        out.push(("degraded", "Appearance not known", counted(unknown.len() as u64, "appearance", "appearances"), format!("These bodies or faces keep SolidCraft's default colour: {}", listed(&unknown, |u| format!("\"{}\" × {}: {}", text(u, "name"), count(u), text(u, "why")))), "appearance-unknown"));
    }
    if n("placements_differ") > 0 && written {
        out.push(("degraded", "Appearance of single placements", counted(n("placements_differ"), "placement", "placements"), "Fusion gives these placements of a component another appearance than the others. SolidCraft has one for all placements of a component: they have the one most of them have in Fusion".to_string(), "appearance-placement"));
    }
    let missed = n("bodies_missed") + n("faces_missed");
    if missed > 0 && written {
        let why = about["unnamed"].as_str().map(|w| format!(" ({w})")).unwrap_or_default();
        out.push(("degraded", "Appearance not placed", counted(missed, "body or face", "bodies and faces"), format!("The appearances of {} bodies and {} faces are not set, because the body or face is not found in the design{why}: they have their component's", n("bodies_missed"), n("faces_missed")), "appearance-not-placed"));
    }
    let materials = list("materials");
    if !materials.is_empty() {
        out.push(("info", "Fusion materials", counted(materials.len() as u64, "material", "materials"), format!("The bodies have their Fusion material by name and density, so that their mass is Fusion's: {}. The other values of a material (strength, thermal) are not carried over", listed(&materials, |m| format!("\"{}\" {} g/cm³ × {}", text(m, "name"), m["density_g_cm3"], count(m)))), "material"));
    }
    if n("materials_missed") > 0 {
        let why = about["unnamed"].as_str().map(|w| format!(" ({w})")).unwrap_or_default();
        out.push(("degraded", "Material not set", counted(n("materials_missed"), "body", "bodies"), format!("These bodies have SolidCraft's default material and density, because they are not found in the design{why}"), "material-not-set"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!("{}/../../tests/fixtures/fusion/appearances/{name}.f3d", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn look(name: &str, color: [u8; 3]) -> Look {
        Look { name: name.into(), color, opacity: 1.0, roughness: None, image: None }
    }

    /// `appearances/kinds.f3d`: a metal, a see-through plastic, oak (an image) and carbon
    /// fibre (a coat over a colour), each with the values Fusion's own interface gives.
    #[test]
    fn the_kinds_of_an_appearance() {
        let package = Package::of(&fixture("kinds"));
        let named = |name: &str| package.looks.values().flatten().find(|l| l.name == name).unwrap_or_else(|| panic!("{name}")).clone();
        assert_eq!(named("Anodized - red glossy"), look("Anodized - red glossy", [218, 89, 89]));
        let clear = named("Plastic - acrylic clear");
        assert_eq!((clear.color, clear.opacity, clear.roughness), ([246, 246, 243], SEE_THROUGH, None));
        let oak = named("Wood - oak");
        assert_eq!((oak.color, oak.image.as_deref()), ([182, 153, 113], Some("wood_oak_color.jpg")));
        let carbon = named("Carbon fiber plain weave");
        assert_eq!((carbon.color, carbon.roughness), ([25, 25, 25], Some(0.077)));
        let steel = package.materials.values().next().unwrap();
        assert_eq!((steel.name.as_str(), steel.density), ("Steel, mill finish", Some(7.85)));
        // each body wears its own
        let clothes = of_design(&fixture("kinds"));
        assert_eq!(clothes.bodies.len(), 4);
        assert!(clothes.bodies.values().all(|d| d.own && d.faces.is_empty() && d.material.is_some()));
    }

    /// `appearances/priority.f3d`: the component Uno is placed twice, the first placement
    /// white; its Body1 is yellow with one blue face, its Body2 has nothing of its own.
    #[test]
    fn a_face_goes_before_its_body_and_a_body_before_its_placement() {
        let data = fixture("priority");
        let clothes = of_design(&data);
        let mut read = crate::import::read(&data, "priority").unwrap();
        for (k, b) in read.bodies.iter_mut().enumerate() {
            // what SolidCraft measures of each alone, as far as the names need it
            b.alone = Some(json!({ "bodies": [{ "volume": 1000.0 * (k + 1) as f64, "center": [1.0, 2.0, 3.0] }] }));
        }
        let name = |w: &Worn| w.as_ref().unwrap().name.clone();
        assert_eq!(clothes.placed.iter().map(|p| (p.0.len(), name(&p.1))).collect::<Vec<_>>(), [(1, "Paint - enamel white glossy".to_string())]);
        let wardrobe = read.write().wardrobe;
        let of = |own: bool| wardrobe.bodies.iter().position(|b| b.dress.own == own).unwrap();
        let (yellow, plain) = (of(true), of(false));
        let faces = &wardrobe.bodies[yellow];
        assert_eq!((name(faces.dress.look.as_ref().unwrap()), name(&faces.dress.faces[0].1)), ("Paint - enamel yellow glossy".into(), "Paint - enamel blue glossy".into()));
        // the point is on the face at y = 20
        assert!(matches!(faces.points[..], [ref p] if p.len() == 1 && (p[0][1] - 20.0).abs() < 1e-6), "{:?}", faces.points);
        let listed: Vec<Value> = [yellow, plain].iter().enumerate().flat_map(|(n, &k)| {
            let (id, piece) = (wardrobe.bodies[k].component, &wardrobe.bodies[k].pieces[0]);
            wardrobe.places[&id].iter().enumerate().map(move |(at, place)| {
                let more = if at == 0 { String::new() } else { format!(" (Uno:{})", at + 1) };
                json!({ "name": format!("Body{}{more}", n + 1), "volume_mm3": piece["volume"], "center_of_mass": place.put([1.0, 2.0, 3.0]) })
            }).collect::<Vec<Value>>()
        }).collect();
        let component = wardrobe.bodies[0].component;
        let new = || json!({ "components": [{ "id": component }], "features": [] });
        let mut document = new();
        let report = apply(&mut document, &wardrobe, Some(listed.clone()), None, true);
        let looks = &document["appearances"];
        // one of the two looks is the component's, the other body has its own
        assert_eq!(looks["components"][component.to_string()]["name"], if yellow < plain { "Paint - enamel yellow glossy" } else { "Paint - enamel white glossy" });
        assert_eq!(looks["bodies"].as_object().unwrap().len(), 1);
        assert_eq!((&looks["faces"][0]["body"], &looks["faces"][0]["look"]["name"]), (&json!("Body1"), &json!("Paint - enamel blue glossy")));
        assert_eq!(document["materials"], json!({ "Body1": "Steel, mill finish", "Body2": "Steel, mill finish" }));
        assert_eq!(document["user_materials"], json!([{ "name": "Steel, mill finish", "density": 7.85 }]));
        assert_eq!((&report["placements_differ"], &report["faces_missed"], &report["bodies_missed"]), (&json!(1), &json!(0), &json!(0)));
        let codes: Vec<&str> = items(&report).iter().map(|i| i.4).collect();
        assert_eq!(codes, ["appearance", "appearance-placement", "material"]);
        // with the colours of the import result only the materials are written
        let mut document = new();
        let report = apply(&mut document, &wardrobe, Some(listed), None, false);
        assert!(document["appearances"].is_null() && document["materials"].is_object());
        assert!(items(&report)[0].3.starts_with("Not shown while"));
        // without the bodies' names the components have a look, and the rest is named
        let mut document = new();
        let report = apply(&mut document, &wardrobe, None, None, true);
        assert!(document["appearances"]["components"].is_object() && document["materials"].is_null());
        let codes: Vec<&str> = items(&report).iter().map(|i| i.4).collect();
        assert_eq!(codes, ["appearance", "appearance-placement", "appearance-not-placed", "material-not-set"]);
    }

    #[test]
    fn the_innermost_placement_holds() {
        let worn = |n: &str| -> Worn { Ok(look(n, [1, 2, 3])) };
        let placed = BTreeMap::from([(0, vec![(vec![5], worn("outer")), (vec![5, 7], worn("inner"))]), (1, vec![(vec![9], worn("linked"))])]);
        let of = |chain: &[(usize, u64)]| override_of(chain, &placed).map(|w| w.as_ref().unwrap().name.clone());
        assert_eq!(of(&[(0, 5)]).as_deref(), Some("outer"));
        assert_eq!(of(&[(0, 5), (0, 7)]).as_deref(), Some("inner"));
        assert_eq!(of(&[(0, 5), (0, 8)]).as_deref(), Some("outer"));
        // the same placement inside another one is not the one the path names
        assert_eq!(of(&[(0, 6), (0, 7)]), None);
        assert_eq!(of(&[(0, 6), (1, 9)]).as_deref(), Some("linked"));
    }

    #[test]
    fn a_material_keeps_its_density_under_any_name() {
        let mut taken = BTreeMap::new();
        let mut name = |n: &str, d: f64| material_name(&Material { name: n.into(), density: Some(d) }, d, &mut taken);
        // SolidCraft's own, when it is the same
        assert_eq!(name("steel", 7.85), "Steel");
        assert_eq!(name("Steel", 7.8), "Steel (2)");
        assert_eq!(name("Steel", 7.8), "Steel (2)");
        assert_eq!(name("Steel", 7.7), "Steel (3)");
        assert_eq!(name("Lead", 11.3), "Lead");
        assert_eq!(name("LEAD", 11.3), "Lead");
    }

    /// Damaged packages give nothing and do not fail.
    #[test]
    fn a_damaged_package() {
        let data = fixture("kinds");
        let member = zip::members(&data).unwrap().into_iter().find(|m| m.name.ends_with(".protein")).unwrap();
        let package = zip::read(&data, &member).unwrap();
        for cut in [0, 10, package.len() / 2, package.len() - 1] {
            let mut out = Package::default();
            out.add(&package[..cut]);
        }
        // a chain of pages that runs in a circle
        let mut pages = vec![0u8; HEAD + PAGE];
        pages[HEAD + 6] = 1;
        assert_eq!(Pages(&pages).record(0), None);
        assert_eq!(Pages(&pages).record(usize::MAX), None);
    }
}
