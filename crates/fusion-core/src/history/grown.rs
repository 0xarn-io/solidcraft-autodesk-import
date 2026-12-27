//! The records of a surface offset from faces, of a ReplaceFace and of a pattern along a path
//! (docs/fusion/FORMAT.md "SurfaceOffset", "ReplaceFace", "PathPattern").

use super::*;

pub(super) const SURFACE_OFFSET: &str = "1589BC73";
pub(super) const REPLACE_FACE: &str = "8BD31492";
pub(super) const WEB: &str = "0D9CECE3";
pub(super) const PATH_PATTERN: &str = "B0B3D9E5";
const PATH_DEFINITION: &str = "BE1FB171";
pub(super) const BOUNDARY_FILL: &str = "49004167";
const CELLS: &str = "5AC5B5CD";
pub(super) const EXTEND: &str = "D2BCAE08";
pub(super) const TRIM: &str = "FF1741AE";
const TRIM_CELLS: &str = "DA2BF3FE";
const CELL: &str = "233D4E1B";
/// A point on a path or a face ("Hole").
const SPOT: &str = "69EE2FA7";

fn one(design: &Design, c: &mut Cursor, group: &str) -> Option<u64> {
    design.reference(c)?.id().filter(|r| design.group(*r) == group)
}

/// A list of one body record: u32 0, u32 1 and the reference.
fn one_made(design: &Design, c: &mut Cursor) -> Option<u64> {
    (c.u32()? == 0 && c.u32()? == 1).then_some(())?;
    one(design, c, BODY_RECORD)
}

/// Of the SurfaceOffset `id`: the item of the distance, the body it makes, the holder of the faces.
pub(super) fn offset_surface(design: &Design, id: u64) -> Option<(u64, u64, u64)> {
    let mut c = surface_lead(design, id)?;
    // the second: smoothly joined faces too; the picks hold them
    if c.u8()? != 0 || c.u8()? > 1 {
        return None;
    }
    let distance = one(design, &mut c, ITEM)?;
    let made = one_made(design, &mut c)?;
    (c.u32()? == 0 && c.u32()? == 1).then_some(())?;
    Some((distance, made, one(design, &mut c, PROFILE)?))
}

/// Of the ReplaceFace `id`: the holder of the target and that of the faces.
pub(super) fn replaced(design: &Design, id: u64) -> Option<(u64, u64)> {
    let mut c = surface_lead(design, id)?;
    if c.u8()? > 1 || c.u32()? != 1 {
        return None;
    }
    let target = one(design, &mut c, PROFILE)?;
    (c.u32()? == 1).then_some(())?;
    Some((target, one(design, &mut c, PROFILE)?))
}

/// Of the Extend `id` of a surface: the item of the distance and the holder of the edges. `None`:
/// another layout, or one that does not go on as the surface lies.
pub(super) fn extended(design: &Design, id: u64) -> Option<(u64, u64)> {
    let mut c = surface_lead(design, id)?;
    (c.u32()? == 0 && c.u32()? == 1).then_some(())?;
    let distance = one(design, &mut c, ITEM)?;
    (c.take(8)? == [0; 8] && c.u32()? == 0 && c.u32()? == 1).then_some(())?;
    Some((distance, one(design, &mut c, PROFILE)?))
}

/// Of the Trim `id` of surfaces: the holder of what cuts and that of the bodies it trims.
pub(super) fn trimmed(design: &Design, id: u64) -> Option<(u64, u64)> {
    let mut c = surface_lead(design, id)?;
    (c.u32()? == 1).then_some(())?;
    one(design, &mut c, TRIM_CELLS)?;
    let tool = one(design, &mut c, PROFILE)?;
    (c.take(8)? == [0; 8] && c.u32()? == 0 && c.u32()? == 1).then_some(())?;
    Some((tool, one(design, &mut c, PROFILE)?))
}

/// A BoundaryFill: what it makes, of what.
#[derive(Debug, PartialEq)]
pub(super) struct Fill {
    /// As an extrude's: 4 a new body.
    pub operation: u32,
    /// The holders of the bodies between whose walls it fills, and of the planes.
    pub bodies: Vec<u64>,
    pub planes: Vec<u64>,
    /// How many cells are filled, and the bodies that gives.
    pub cells: usize,
    pub made: Vec<u64>,
}

pub(super) fn boundary_fill(design: &Design, id: u64) -> Option<Fill> {
    let mut c = surface_lead(design, id)?;
    let list = |c: &mut Cursor, group: &str| (0..c.count(1)?).map(|_| one(design, c, group)).collect::<Option<Vec<u64>>>();
    let operation = c.u32()?;
    (c.u32()? == 0).then_some(())?;
    // the bodies may go with it: by the features of the timeline named here
    let removed = list(&mut c, REMOVE_BODY)?;
    if (c.u8()? == 0) != removed.is_empty() {
        return None;
    }
    let bodies = list(&mut c, PROFILE)?;
    let planes = list(&mut c, PROFILE)?;
    one(design, &mut c, CELLS)?;
    let cells = list(&mut c, CELL)?.len();
    (c.u32()? == 0).then_some(())?;
    let made = list(&mut c, BODY_RECORD)?;
    Some(Fill { operation, bodies, planes, cells, made })
}

/// The centre of mass of the solid body with the record `record`, mm, as the file keeps it.
pub(super) fn centre(design: &Design, record: u64) -> Option<[f64; 3]> {
    let body = body_record(design, record)?.0;
    let d = design.bytes(body);
    let mut c = Cursor { d, p: 19 };
    (c.take(2)? == [0, 0]).then_some(())?;
    c.s16()?;
    c.u32()?;
    let [area, _, x, y, z]: [f64; 5] = f64s(&mut c)?;
    (area > 0.0 && [x, y, z].iter().all(|v| v.is_finite())).then(|| [x, y, z].map(|v| v * MM))
}

#[derive(Debug, PartialEq)]
pub(super) struct PathPattern {
    pub made: Vec<u64>,
    pub count: u64,
    pub distance: u64,
    /// Whether the copies turn with the path.
    pub turns: bool,
    pub path: u64,
    /// Where on the path what it repeats stands: a share of it.
    pub start: f64,
    /// The way from one to the next, cm.
    pub step: f64,
    /// As a rectangular pattern's: 2 bodies, 1 features.
    pub kind: u32,
    pub extent: bool,
    pub objects: u64,
}

/// The pattern along a path `id`; `None`: another layout, or instances left out.
pub(super) fn path_pattern(design: &Design, id: u64) -> Option<PathPattern> {
    let (definition, made) = pattern_head(design, id, PATH_DEFINITION)?;
    let d = design.bytes(definition);
    let mut c = Cursor { d, p: structure::header(d, definition)?.1 };
    if c.u8()? != 1 || c.u32()? != 2 {
        return None;
    }
    let count = design.reference(&mut c)?.id()?;
    (c.u32()? == 0).then_some(())?;
    let distance = one(design, &mut c, ITEM)?;
    if c.take(5)? != [0; 5] {
        return None;
    }
    // the middle of what it repeats
    let _: [f64; 3] = f64s(&mut c)?;
    let [1, 0, turns @ (0 | 1), 0] = c.take(4)?[..] else { return None };
    let path = one(design, &mut c, PROFILE)?;
    let [step]: [f64; 1] = f64s(&mut c)?;
    (one(design, &mut c, ITEM)? == distance).then_some(())?;
    one(design, &mut c, SPOT)?;
    let [start]: [f64; 1] = f64s(&mut c)?;
    for _ in 0..c.count(11)? {
        one(design, &mut c, BODY_RECORD)?;
    }
    if c.take(8)? != [0; 8] || c.u32()? != 2 {
        return None;
    }
    let kind = c.u32()?;
    (c.u32()? == u32::MAX).then_some(())?;
    let extent = c.u8()?;
    // each copy: its number and its operation
    for _ in 0..c.count(16)? {
        c.take(16)?;
    }
    for _ in 0..c.count(11)? {
        design.reference(&mut c)?;
    }
    if design.reference(&mut c)?.id()? != count || design.reference(&mut c)?.id()? != id || extent > 1 {
        return None;
    }
    let objects = one(design, &mut c, PROFILE)?;
    (c.u32()? == 0).then_some(())?;
    Some(PathPattern { made, count, distance, turns: turns == 1, path, start, step, kind, extent: extent == 1, objects })
}
