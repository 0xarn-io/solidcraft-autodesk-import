//! A sketch's dimensions and constraints (docs/fusion/FORMAT.md "A sketch's constraints" and
//! "A sketch's dimensions", docs/fusion/MAPPING.md "Dimensions and constraints of a sketch").

use super::*;

const POINT: &str = "C2CEDAE7";
const CONSTRAINT: &str = "60403D47";
/// The kinds of dimensions, each with its class version and the bytes between its last
/// attribute and the byte that says it is driven.
const DIMENSIONS: [(&str, u32, usize); 4] = [("8C780195", 3, 129), ("6EEAFDE5", 1, 146), ("8EDAC24D", 0, 153), ("664AD49F", 0, 153)];

const COINCIDENT: u64 = 0x1;
const COLLINEAR: u64 = 0x2;
const CONCENTRIC: u64 = 0x4;
const PARALLEL: u64 = 0x10;
const PERPENDICULAR: u64 = 0x20;
const HORIZONTAL: u64 = 0x40;
const VERTICAL: u64 = 0x80;
const TANGENT: u64 = 0x100;
const SYMMETRIC: u64 = 0x400;
const EQUAL: u64 = 0x800;
const MIDPOINT: u64 = 0x1000;

const ALIGNED: u64 = 0x4000;
const ANGLE: u64 = 0x8000;
const DIAMETER: u64 = 0x1_0000;
const RADIUS: u64 = 0x2_0000;
const ACROSS: u64 = 0x40_0000;
const UP: u64 = 0x80_0000;

/// How far, mm, the file's places may be from what a constraint asks for.
const OFF: f64 = 1e-4;
/// The same for a direction, radians.
const TURNED: f64 = 1e-6;

/// The most curves of a sketch whose dimensions are read: SolidCraft solves it each time.
const MOST: usize = 1000;

/// A sketch with its dimensions.
pub(super) struct Dimensioned {
    pub(super) sketch: Value,
    /// The parameter items its dimensions name.
    pub(super) items: Vec<u64>,
    /// Whether every constraint and dimension of the file is in it, and its points are free.
    pub(super) whole: bool,
}

struct Constraint {
    kind: u64,
    of: Vec<u64>,
}

struct Dimension {
    kind: u64,
    of: Vec<u64>,
    item: u64,
    driven: bool,
}

/// The constraints and the dimensions the sketch lists.
fn listed_in(design: &Design, sketch: u64) -> Option<[Vec<u64>; 2]> {
    let d = design.bytes(sketch);
    let mut c = Cursor { d, p: fields(d)? };
    c.s16()?;
    c.take(8)?;
    let mut out = [Vec::new(), Vec::new()];
    for list in &mut out {
        if c.u8()? != 1 {
            return None;
        }
        for _ in 0..c.count(11)? {
            list.push(design.reference(&mut c)?.id()?);
        }
    }
    Some(out)
}

fn references(design: &Design, c: &mut Cursor) -> Option<Vec<u64>> {
    (0..c.count(11)?).map(|_| design.reference(c)?.id()).collect()
}

fn constraint(design: &Design, id: u64) -> Option<Constraint> {
    if design.group(id) != CONSTRAINT || design.class_version(id) != 3 {
        return None;
    }
    let d = design.bytes(id);
    let mut c = Cursor { d, p: fields(d)? };
    design.reference(&mut c)?;
    let (kind, of) = (c.u64()?, references(design, &mut c)?);
    c.take(1)?;
    (c.p == d.len()).then_some(Constraint { kind, of })
}

fn dimension(design: &Design, id: u64) -> Option<Dimension> {
    let &(_, version, before) = DIMENSIONS.iter().find(|k| k.0 == design.group(id))?;
    if design.class_version(id) != version {
        return None;
    }
    let d = design.bytes(id);
    let from = fields(d)? + before;
    let driven = match d.get(from)? {
        0 => false,
        1 => true,
        _ => return None,
    };
    let [item] = design.refs_of(id, ITEM)[..] else { return None };
    let mut told = Vec::from([1]);
    told.extend(item.to_le_bytes());
    let at = find(d, &told, from + 9)?;
    let kind = Cursor { d, p: at - 8 }.u64()?;
    let mut c = Cursor { d, p: at };
    design.reference(&mut c)?;
    Some(Dimension { kind, of: references(design, &mut c)?, item, driven })
}

/// Where a point stands, mm, and whether nothing but the constraints holds it: it is neither
/// fixed by the user nor projected.
fn point(design: &Design, id: u64) -> Option<(V2, bool)> {
    if design.group(id) != POINT || design.class_version(id) != 11 {
        return None;
    }
    let d = design.bytes(id);
    let mut c = Cursor { d, p: fields(d)? };
    design.reference(&mut c)?;
    let free = c.take(8)?.iter().all(|b| *b == 0);
    let [x, y, z]: [f64; 3] = f64s(&mut c)?;
    (z.abs() <= FLAT).then_some(([x * MM, y * MM], free))
}

/// Whether a line, circle or arc is neither fixed by the user nor projected.
fn curve_free(design: &Design, curve: &Curve) -> Option<bool> {
    let id = curve.object;
    let d = design.bytes(id);
    let mut c = Cursor { d, p: fields(d)? };
    let refs = match (design.group(id), &curve.piece) {
        (LINE, _) if design.class_version(id) == 2 => 2,
        (CIRCLE, piece) if design.class_version(id) == 0 => if full(piece) { 1 } else { 3 },
        _ => return None,
    };
    c.take(96)?;
    for _ in 0..refs {
        design.reference(&mut c)?;
    }
    // a circle has the places of an arc's ends, empty
    if design.group(id) == CIRCLE && refs == 1 {
        c.take(2)?;
    }
    Some(c.take(7)?.iter().all(|b| *b == 0))
}

/// The sketch being written: the tables of [`tables`] and the curves they were made of.
struct Drawing<'a> {
    design: &'a Design<'a>,
    curves: &'a [Curve],
    sketch: Value,
    places: Vec<V2>,
    index: HashMap<u64, usize>,
    items: Vec<u64>,
    params: &'a HashMap<u64, &'a Parameter>,
}

fn off(a: V2, b: V2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl<'a> Drawing<'a> {
    fn new(design: &'a Design<'a>, curves: &'a [Curve], plain: &Value, params: &'a HashMap<u64, &'a Parameter>) -> Option<Drawing<'a>> {
        let places = plain["points"].as_array()?.iter().map(|p| Some([p["pos"][0].as_f64()?, p["pos"][1].as_f64()?])).collect::<Option<_>>()?;
        let index = curves.iter().enumerate().map(|(k, c)| (c.object, k)).collect();
        Some(Drawing { design, curves, sketch: plain.clone(), places, index, items: Vec::new(), params })
    }

    /// The point of the tables at the file's point `id`; one more when no curve ends there.
    fn point(&mut self, id: u64) -> Option<usize> {
        let (at, free) = point(self.design, id)?;
        if let Some(k) = self.places.iter().position(|p| off(*p, at) <= 2e-5) {
            return Some(k);
        }
        let points = self.sketch["points"].as_array_mut()?;
        points.push(json!({ "id": format!("p{}", points.len()), "pos": [num(at[0]), num(at[1])], "fixed": !free }));
        self.places.push(at);
        Some(self.places.len() - 1)
    }

    fn line(&self, id: u64) -> Option<usize> {
        self.index.get(&id).copied().filter(|&k| self.sketch["curves"][k]["type"] == "line")
    }

    /// A whole circle or an arc.
    fn round(&self, id: u64) -> Option<usize> {
        self.index.get(&id).copied().filter(|&k| ["circle", "arc"].iter().any(|t| self.sketch["curves"][k]["type"] == *t))
    }

    fn end(&self, curve: usize, key: &str) -> Option<usize> {
        usize::try_from(self.sketch["curves"][curve][key].as_u64()?).ok()
    }

    fn ends(&self, line: usize) -> Option<[V2; 2]> {
        Some([self.places[self.end(line, "a")?], self.places[self.end(line, "b")?]])
    }

    /// The direction of a line, at length 1.
    fn way(&self, line: usize) -> Option<V2> {
        let [a, b] = self.ends(line)?;
        let l = off(a, b);
        (l > OFF).then(|| [(b[0] - a[0]) / l, (b[1] - a[1]) / l])
    }

    /// How far `p` is from the straight line `line` runs along.
    fn beside(&self, p: V2, line: usize) -> Option<f64> {
        let (w, a) = (self.way(line)?, self.ends(line)?[0]);
        Some((w[0] * (p[1] - a[1]) - w[1] * (p[0] - a[0])).abs())
    }

    fn radius(&self, round: usize) -> Option<f64> {
        match self.curves[round].piece {
            Piece::Arc { r, .. } => Some(r),
            _ => None,
        }
    }

    fn centre(&self, round: usize) -> Option<V2> {
        Some(self.places[self.end(round, "c")?])
    }

    fn fixed_point(&self, k: usize) -> bool {
        self.sketch["points"][k]["fixed"] != false
    }

    fn fixed_curve(&self, k: usize) -> bool {
        let held = |key| self.end(k, key).is_some_and(|p| self.fixed_point(p));
        match self.sketch["curves"][k]["type"] == "circle" {
            true => held("c") && self.sketch["curves"][k]["fixed"] == true,
            false => held("a") && held("b"),
        }
    }

    fn add(&mut self, mut one: Value, param: Option<u64>) {
        let Some(list) = self.sketch["constraints"].as_array_mut() else { return };
        one["id"] = json!(format!("k{}", list.len() + 1));
        if let Some(p) = param.and_then(|i| self.params.get(&i)) {
            one["param"] = json!(p.name);
            self.items.extend(param);
        }
        list.push(one);
    }

    /// Lets go of every point and curve that the file holds by its constraints alone.
    fn release(&mut self, object: u64) -> Option<()> {
        let mut held: BTreeMap<usize, bool> = BTreeMap::new();
        for id in self.design.refs_of(object, POINT) {
            let (at, free) = point(self.design, id)?;
            // a point no curve ends at stands in the tables when a constraint names it
            if let Some(k) = self.places.iter().position(|p| off(*p, at) <= 2e-5) {
                *held.entry(k).or_default() |= !free;
            }
        }
        for (k, curve) in self.curves.iter().enumerate() {
            if curve_free(self.design, curve)? {
                continue;
            }
            for key in ["a", "b", "c"] {
                if let Some(p) = self.end(k, key) {
                    held.insert(p, true);
                }
            }
            if self.sketch["curves"][k]["type"] == "circle" {
                self.sketch["curves"][k]["fixed"] = json!(true);
            }
        }
        for (k, held) in held {
            if k > 0 && !held {
                self.sketch["points"][k]["fixed"] = json!(false);
            }
        }
        Some(())
    }

    /// Whether the file ties the points that are one in the tables, by a coincidence or by
    /// concentric circles: two that only stand at one place come apart in Fusion. Those the
    /// file fixes or projects stay where they are.
    fn tied(&self, constraints: &[Constraint]) -> Option<bool> {
        const HELD: u64 = 0;
        let mut at: BTreeMap<u64, usize> = BTreeMap::new();
        let mut held = Vec::new();
        let curves = self.curves.iter().flat_map(|c| self.design.refs_of(c.object, POINT));
        let named = constraints.iter().flat_map(|c| c.of.iter().copied()).filter(|id| self.design.group(*id) == POINT);
        for id in curves.chain(named) {
            let (place, free) = point(self.design, id)?;
            at.insert(id, self.places.iter().position(|p| off(*p, place) <= 2e-5)?);
            held.extend((!free).then_some(id));
        }
        // point 0 of the tables, the origin, is held whether or not the file names it
        at.insert(HELD, 0);
        let mut group: BTreeMap<u64, u64> = at.keys().map(|id| (*id, *id)).collect();
        let mut tie = |a: u64, b: u64| {
            if let (Some(&from), Some(&to)) = (group.get(&a), group.get(&b)) {
                group.values_mut().filter(|g| **g == from).for_each(|g| *g = to);
            }
        };
        held.iter().for_each(|id| tie(*id, HELD));
        for c in constraints {
            match (c.kind, &c.of[..]) {
                (COINCIDENT, &[a, b]) => tie(a, b),
                (CONCENTRIC, &[a, b]) => {
                    let centre = |id: u64| {
                        let c = self.end(self.round(id)?, "c")?;
                        self.design.refs_of(id, POINT).into_iter().find(|p| at.get(p) == Some(&c))
                    };
                    tie(centre(a)?, centre(b)?);
                }
                _ => {}
            }
        }
        let mut one: BTreeMap<usize, u64> = BTreeMap::new();
        Some(at.iter().all(|(id, k)| *one.entry(*k).or_insert(group[id]) == group[id]))
    }

    /// Adds the constraint; None: it is not read, or the file's places do not hold it.
    fn constrain(&mut self, c: &Constraint) -> Option<()> {
        let holds = |yes: bool| yes.then_some(());
        let one = match (c.kind, &c.of[..]) {
            (COINCIDENT, &[a, b]) => {
                let (p, on) = match (self.index.get(&a), self.index.get(&b)) {
                    (None, None) => {
                        // one point of the tables already
                        let (p, q) = (self.point(a)?, self.point(b)?);
                        return holds(p == q);
                    }
                    (None, Some(&k)) => (self.point(a)?, k),
                    (Some(&k), None) => (self.point(b)?, k),
                    _ => return None,
                };
                if ["a", "b"].iter().any(|key| self.end(on, key) == Some(p)) {
                    return Some(());
                }
                let away = match self.radius(on) {
                    Some(r) => (off(self.places[p], self.centre(on)?) - r).abs(),
                    None => self.beside(self.places[p], on)?,
                };
                holds(away <= OFF)?;
                if self.fixed_point(p) && self.fixed_curve(on) {
                    return Some(());
                }
                json!({ "type": "point_on_curve", "p": p, "c": on })
            }
            (HORIZONTAL | VERTICAL, of) => {
                let level = usize::from(c.kind == HORIZONTAL);
                let (one, p, q) = match *of {
                    [l] => {
                        let l = self.line(l)?;
                        (json!({ "type": if level == 1 { "horizontal" } else { "vertical" }, "l": l }), self.end(l, "a")?, self.end(l, "b")?)
                    }
                    [a, b] => {
                        let (p, q) = (self.point(a)?, self.point(b)?);
                        (json!({ "type": if level == 1 { "horizontal_points" } else { "vertical_points" }, "p": p, "q": q }), p, q)
                    }
                    _ => return None,
                };
                holds((self.places[p][level] - self.places[q][level]).abs() <= OFF)?;
                if p == q || self.fixed_point(p) && self.fixed_point(q) {
                    return Some(());
                }
                one
            }
            (COLLINEAR | PARALLEL | PERPENDICULAR, &[a, b]) => {
                let (a, b) = (self.line(a)?, self.line(b)?);
                let (u, v) = (self.way(a)?, self.way(b)?);
                let turn = if c.kind == PERPENDICULAR { u[0] * v[0] + u[1] * v[1] } else { u[0] * v[1] - u[1] * v[0] };
                holds(turn.abs() <= TURNED)?;
                if c.kind == COLLINEAR {
                    holds(self.beside(self.ends(b)?[0], a)? <= OFF)?;
                }
                if self.fixed_curve(a) && self.fixed_curve(b) {
                    return Some(());
                }
                let kind = match c.kind {
                    COLLINEAR => "collinear",
                    PARALLEL => "parallel",
                    _ => "perpendicular",
                };
                json!({ "type": kind, "a": a, "b": b })
            }
            (CONCENTRIC, &[a, b]) => {
                // one centre in the tables already
                let (a, b) = (self.round(a)?, self.round(b)?);
                return holds(self.end(a, "c") == self.end(b, "c"));
            }
            (TANGENT, &[a, b]) => {
                let (a, b) = if self.line(a).is_some() { (a, b) } else { (b, a) };
                let b = self.round(b)?;
                let (centre, r) = (self.centre(b)?, self.radius(b)?);
                let (a, away) = match self.line(a) {
                    Some(l) => (l, (self.beside(centre, l)? - r).abs()),
                    None => {
                        let a = self.round(a)?;
                        let (apart, s) = (off(self.centre(a)?, centre), self.radius(a)?);
                        (a, (apart - (r + s)).abs().min((apart - (r - s).abs()).abs()))
                    }
                };
                holds(away <= OFF)?;
                if self.fixed_curve(a) && self.fixed_curve(b) {
                    return Some(());
                }
                json!({ "type": "tangent", "a": a, "b": b })
            }
            (EQUAL, &[a, b]) => {
                let (a, b, apart) = match (self.line(a), self.line(b)) {
                    (Some(a), Some(b)) => {
                        let ([p, q], [s, t]) = (self.ends(a)?, self.ends(b)?);
                        (a, b, off(p, q) - off(s, t))
                    }
                    _ => {
                        let (a, b) = (self.round(a)?, self.round(b)?);
                        (a, b, self.radius(a)? - self.radius(b)?)
                    }
                };
                holds(apart.abs() <= OFF)?;
                if self.fixed_curve(a) && self.fixed_curve(b) {
                    return Some(());
                }
                json!({ "type": "equal", "a": a, "b": b })
            }
            (MIDPOINT, &[a, b]) => {
                let (p, l) = if self.index.contains_key(&a) { (b, a) } else { (a, b) };
                let (p, l) = (self.point(p)?, self.line(l)?);
                let [s, t] = self.ends(l)?;
                holds(off(self.places[p], [(s[0] + t[0]) / 2.0, (s[1] + t[1]) / 2.0]) <= OFF)?;
                if self.fixed_point(p) && self.fixed_curve(l) {
                    return Some(());
                }
                json!({ "type": "midpoint", "p": p, "l": l })
            }
            (SYMMETRIC, &[a, b, l]) => {
                let (p, q, l) = (self.point(a)?, self.point(b)?, self.line(l)?);
                let (s, t, w) = (self.places[p], self.places[q], self.way(l)?);
                holds(((t[0] - s[0]) * w[0] + (t[1] - s[1]) * w[1]).abs() <= OFF)?;
                holds(self.beside([(s[0] + t[0]) / 2.0, (s[1] + t[1]) / 2.0], l)? <= OFF)?;
                if self.fixed_point(p) && self.fixed_point(q) && self.fixed_curve(l) {
                    return Some(());
                }
                json!({ "type": "symmetric", "p": p, "q": q, "l": l })
            }
            _ => return None,
        };
        self.add(one, None);
        Some(())
    }

    /// Adds the dimension with its parameter; None as [`Drawing::constrain`].
    fn measure(&mut self, d: &Dimension) -> Option<()> {
        if d.driven {
            return Some(());
        }
        let value = self.params.get(&d.item)?.value;
        let size = if d.kind == ANGLE { value } else { value * MM };
        let holds = |is: f64| ((is - size).abs() <= OFF).then_some(());
        if size <= 0.0 {
            return None;
        }
        let one = match (d.kind, &d.of[..]) {
            (ACROSS | UP, &[a, b]) => {
                let (p, q) = (self.point(a)?, self.point(b)?);
                let along = usize::from(d.kind == UP);
                holds((self.places[p][along] - self.places[q][along]).abs())?;
                json!({ "type": if along == 1 { "distance_y" } else { "distance_x" }, "p": p, "q": q, "value": num(size) })
            }
            (ALIGNED, &[a, b]) => {
                let (line, other) = match (self.line(a), self.line(b)) {
                    (Some(l), Some(m)) => {
                        // two parallel lines: the first by its start
                        let (u, v) = (self.way(l)?, self.way(m)?);
                        if (u[0] * v[1] - u[1] * v[0]).abs() > TURNED {
                            return None;
                        }
                        (Some(m), self.end(l, "a")?)
                    }
                    (Some(l), None) => (Some(l), self.point(b)?),
                    (None, Some(l)) => (Some(l), self.point(a)?),
                    (None, None) => (None, self.point(a)?),
                };
                match line {
                    Some(l) => {
                        holds(self.beside(self.places[other], l)?)?;
                        json!({ "type": "point_line_distance", "p": other, "l": l, "value": num(size) })
                    }
                    None => {
                        let q = self.point(b)?;
                        holds(off(self.places[other], self.places[q]))?;
                        json!({ "type": "distance", "p": other, "q": q, "value": num(size) })
                    }
                }
            }
            (DIAMETER | RADIUS, &[a]) => {
                let c = self.round(a)?;
                let (kind, times) = if d.kind == DIAMETER { ("diameter", 2.0) } else { ("radius", 1.0) };
                holds(self.radius(c)? * times)?;
                json!({ "type": kind, "c": c, "value": num(size) })
            }
            (ANGLE, &[a, b]) => {
                let (a, b) = (self.line(a)?, self.line(b)?);
                let (u, v) = (self.way(a)?, self.way(b)?);
                let between = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
                // counter-clockwise from line a to line b, or to b reversed with `flip`
                let ways = [(a, b, false, between), (a, b, true, between - PI), (b, a, false, -between), (b, a, true, -between - PI)];
                let is = |w: &(usize, usize, bool, f64)| ((w.3 - size + PI).rem_euclid(TAU) - PI).abs() <= TURNED;
                let (a, b, flip, _) = ways.into_iter().find(is)?;
                let mut one = json!({ "type": "angle", "a": a, "b": b, "value": size });
                if flip {
                    one["flip"] = json!(true);
                }
                one
            }
            _ => return None,
        };
        self.add(one, Some(d.item));
        Some(())
    }
}

/// The sketch `plain`, which [`tables`] wrote of `curves`, with the dimensions and constraints
/// of the file's sketch `object`: whole when all of them are read and the file's places hold
/// each, its points then free; else with what sizes its whole circles alone, every point
/// fixed as it was. None: neither has a dimension.
pub(super) fn dimensioned(design: &Design, object: u64, curves: &[Curve], plain: &Value, params: &HashMap<u64, &Parameter>) -> Option<Dimensioned> {
    if design.version != 8 || !(1..=MOST).contains(&curves.len()) {
        return None;
    }
    let [constraints, dimensions] = listed_in(design, object)?;
    let whole = || {
        let mut to = Drawing::new(design, curves, plain, params)?;
        to.release(object)?;
        let all: Vec<Constraint> = constraints.iter().map(|id| constraint(design, *id)).collect::<Option<_>>()?;
        for one in &all {
            to.constrain(one)?;
        }
        for id in &dimensions {
            to.measure(&dimension(design, *id)?)?;
        }
        if !to.tied(&all)? {
            return None;
        }
        Some(to)
    };
    if let Some(to) = whole() {
        return Some(Dimensioned { sketch: to.sketch, items: to.items, whole: true });
    }
    let mut to = Drawing::new(design, curves, plain, params)?;
    let sized = |to: &Drawing, id: &u64| to.round(*id).filter(|&k| to.sketch["curves"][k]["type"] == "circle" && curve_free(design, &curves[k]) == Some(true)).is_some();
    for d in dimensions.iter().filter_map(|id| dimension(design, *id)) {
        if [DIAMETER, RADIUS].contains(&d.kind) && d.of.iter().all(|id| sized(&to, id)) {
            let _ = to.measure(&d);
        }
    }
    if to.items.is_empty() {
        return None;
    }
    for c in constraints.iter().filter_map(|id| constraint(design, *id)) {
        if c.kind == EQUAL && c.of.iter().all(|id| sized(&to, id)) {
            let _ = to.constrain(&c);
        }
    }
    Some(Dimensioned { sketch: to.sketch, items: to.items, whole: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `look` gives for each sketch of a design of `tests/fixtures/fusion/dimensions`, by
    /// the sketch's name, in the file's order.
    fn sketches<T>(file: &str, look: impl Fn(&Design, u64, &[Curve], &Value, &HashMap<u64, &Parameter>) -> T) -> Vec<(String, T)> {
        let data = std::fs::read(format!("{}/../../tests/fixtures/fusion/dimensions/{file}.f3d", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let (_, meta, bulk) = structure::streams(&data).unwrap();
        let meta = structure::meta(&meta).unwrap();
        let design = Design::new(&meta, &bulk).unwrap();
        let all: Vec<Parameter> = design.of(PARAMETER).into_iter().filter_map(|p| parameter(&design, p)).collect();
        let params = all.iter().filter_map(|p| Some((p.item?, p))).collect();
        let of = |s: u64| {
            let of_it = |group| design.of(group).into_iter().filter(|c| design.owner(*c) == Some(s)).filter_map(|c| curve(&design, c).ok().flatten());
            let mut curves: Vec<Curve> = SKETCH_CURVES.into_iter().flat_map(of_it).collect();
            curves.sort_by_key(|c| c.object);
            let d = design.bytes(s);
            // the sketch's name stands in front of the count of its entities
            let name = (0..d.len()).rev().find_map(|p| Cursor { d, p }.s16().filter(|t| t.len() > 2 && t.is_ascii() && t.chars().all(|c| c.is_ascii_graphic()))).unwrap_or_default();
            (name, look(&design, s, &curves, &tables(&curves), &params))
        };
        design.of(SKETCH).into_iter().map(of).collect()
    }

    /// The constraints written, without their ids, and whether the sketch is whole.
    fn written(file: &str) -> Vec<(String, Option<(Vec<Value>, bool)>)> {
        sketches(file, |design, s, curves, plain, params| {
            dimensioned(design, s, curves, plain, params).map(|d| {
                let mut all = d.sketch["constraints"].as_array().unwrap().clone();
                all.iter_mut().for_each(|k| drop(k.as_object_mut().unwrap().remove("id")));
                (all, d.whole)
            })
        })
    }

    #[test]
    fn each_kind_of_dimension_and_constraint_is_written_as_solidcraft_says_it() {
        let got = written("study");
        let one = |name: &str| got.iter().find(|x| x.0 == name).unwrap_or_else(|| panic!("no sketch {name}")).1.clone();
        let is = |name: &str, want: Value| assert_eq!(one(name), Some((want.as_array().unwrap().clone(), true)), "{name}");
        is("dist-h", json!([{ "type": "distance_x", "p": 1, "q": 2, "value": 30.0, "param": "d1" }]));
        is("dist-v", json!([{ "type": "distance_y", "p": 1, "q": 2, "value": 20.0, "param": "d2" }]));
        is("dist-a", json!([{ "type": "distance", "p": 1, "q": 2, "value": num(1300f64.sqrt()), "param": "d3" }]));
        is("dist-origin", json!([{ "type": "distance_x", "p": 0, "q": 1, "value": 10.0, "param": "d4" }, { "type": "distance_y", "p": 2, "q": 0, "value": 30.0, "param": "d5" }]));
        is("offset-lines", json!([{ "type": "horizontal", "l": 0 }, { "type": "parallel", "a": 0, "b": 1 }, { "type": "point_line_distance", "p": 1, "l": 1, "value": 20.0, "param": "d6" }]));
        is("offset-point", json!([{ "type": "point_line_distance", "p": 3, "l": 0, "value": 20.0, "param": "d7" }]));
        is("radius", json!([{ "type": "radius", "c": 0, "value": 15.0, "param": "d10" }]));
        is("diameter", json!([{ "type": "diameter", "c": 0, "value": 30.0, "param": "d11" }]));
        is("arc-radius", json!([{ "type": "radius", "c": 0, "value": 15.0, "param": "d12" }]));
        // a driven dimension measures and holds nothing
        is("driven", json!([{ "type": "diameter", "c": 0, "value": 30.0, "param": "d13" }]));
        is("c-horizontal", json!([{ "type": "horizontal", "l": 0 }]));
        is("c-vertical", json!([{ "type": "vertical", "l": 0 }]));
        is("c-vpoints", json!([{ "type": "vertical_points", "p": 1, "q": 4 }]));
        is("c-parallel", json!([{ "type": "parallel", "a": 0, "b": 1 }]));
        is("c-perpendicular", json!([{ "type": "perpendicular", "a": 0, "b": 1 }]));
        is("c-equal", json!([{ "type": "equal", "a": 0, "b": 1 }]));
        is("c-collinear", json!([{ "type": "collinear", "a": 0, "b": 1 }]));
        is("c-coincident-line", json!([{ "type": "point_on_curve", "p": 3, "c": 0 }]));
        is("c-coincident-point", json!([]));
        is("c-midpoint", json!([{ "type": "midpoint", "p": 3, "l": 0 }]));
        is("c-symmetry", json!([{ "type": "symmetric", "p": 1, "q": 3, "l": 2 }]));
        is("c-tangent", json!([{ "type": "tangent", "a": 0, "b": 2 }]));
        is("c-concentric", json!([]));
        is("c-equal-circles", json!([{ "type": "equal", "a": 0, "b": 1 }]));
        // the two lines start at one place and nothing ties them
        for name in ["angle", "angle-outer", "c-hpoints"] {
            assert_eq!(one(name), None, "{name}");
        }
        // the distance of two concentric circles is no dimension of SolidCraft's
        assert_eq!(one("concentric"), None);
    }

    #[test]
    fn what_the_file_fixes_or_measures_only_stays_so_and_a_kind_not_read_leaves_the_sketch_fixed() {
        let free = sketches("study2", |design, s, curves, plain, params| {
            dimensioned(design, s, curves, plain, params).map(|d| {
                let points = d.sketch["points"].as_array().unwrap().iter().map(|p| p["fixed"] == false).collect::<Vec<_>>();
                let circles = d.sketch["curves"].as_array().unwrap().iter().filter(|c| c["fixed"] == true).count();
                (points, circles, d.items.len())
            })
        });
        let one = |name: &str| free.iter().find(|x| x.0 == name).unwrap_or_else(|| panic!("no sketch {name}")).1.clone();
        assert_eq!(one("fixed-circle-point"), Some((vec![false, false, true], 1, 0)));
        assert_eq!(one("at-origin"), Some((vec![false], 0, 1)));
        // the lines of the last start at one place, untied
        for name in ["polygon", "ellipse", "offset-curves", "driven-lin"] {
            assert_eq!(one(name), None, "{name}");
        }
        // the first line fixed
        let fixed = sketches("study", |design, s, curves, plain, params| dimensioned(design, s, curves, plain, params).map(|d| d.sketch["points"].as_array().unwrap().iter().filter(|p| p["fixed"] == true).count()));
        assert_eq!(fixed.last().unwrap(), &("c-fixed".to_string(), Some(3)));
    }

    #[test]
    fn an_angle_runs_from_one_line_to_the_other_or_to_its_reverse() {
        let angle = |file: &str| {
            let got = written(file).remove(0).1.unwrap();
            assert!(got.1, "{file}");
            got.0.into_iter().find(|k| k["type"] == "angle").unwrap()
        };
        for (file, degrees) in [("bracket", 135.0f64), ("step", 20.0)] {
            let got = angle(file);
            assert!((got["value"].as_f64().unwrap() - degrees.to_radians()).abs() < 1e-9, "{file}: {got}");
        }
        assert_eq!((angle("bracket")["param"].clone(), angle("step")["param"].clone()), (json!("d3"), json!("d1")));
    }

    #[test]
    fn points_at_one_place_that_nothing_ties_leave_the_sketch_fixed() {
        // the first arc's centre stands on the origin, and no constraint holds it there: the
        // sizes of the whole circles alone, equal to each other
        let (constraints, whole) = written("link2").remove(0).1.unwrap();
        assert_eq!((constraints.iter().map(|k| k["type"].as_str().unwrap()).collect::<Vec<_>>(), whole), (vec!["diameter", "equal"], false));
        // edges projected twice stand where they are
        assert!(written("bracket")[1].1.as_ref().unwrap().1);
    }

    #[test]
    fn a_hexagon_stays_fixed_and_its_bore_follows_its_dimension() {
        let got = written("nut");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].1, Some((vec![json!({ "type": "diameter", "c": 6, "value": 10.0, "param": "d1" })], false)));
    }

    #[test]
    fn a_constraint_the_files_places_do_not_hold_is_not_written() {
        let wrong = sketches("plate", |design, s, curves, plain, params| {
            let [constraints, _] = listed_in(design, s).unwrap();
            let mut to = Drawing::new(design, curves, plain, params).unwrap();
            to.release(s).unwrap();
            let mut turned: Vec<Constraint> = constraints.iter().map(|c| constraint(design, *c).unwrap()).collect();
            // the first line runs across: not up
            assert_eq!(turned[0].kind, HORIZONTAL);
            turned[0].kind = VERTICAL;
            (to.constrain(&turned[0]), to.sketch["constraints"].as_array().unwrap().len())
        });
        assert_eq!(wrong[0].1, (None, 0));
    }
}
