//! A sketch's dimensions, constraints, offsets and patterns (docs/fusion/FORMAT.md "A
//! sketch's constraints" and the sections behind it, docs/fusion/MAPPING.md "Dimensions and
//! constraints of a sketch").

use super::*;

const POINT: &str = "C2CEDAE7";
const CONSTRAINT: &str = "60403D47";
const OFFSET_CURVES: &str = "D3BD153B";
const SMOOTH: &str = "24DB790E";
const CONTROL_POLYGON: &str = "73762C3B";
const RECTANGULAR: &str = "40800FB9";
const CIRCULAR_PATTERN: &str = "8269E861";
const ELLIPSE_AXIS: &str = "58751243";
const TANGENT_SIZE: &str = "A9E23439";
/// A projection of a sketch, what it made, the copy of a picked corner and the mark of a
/// sketch's curve.
const PROJECTION: &str = "F1451EC8";
const PROJECTED: &str = "CA72DD8E";
const CORNER: &str = "994C518A";
const SKETCH_TOKEN: &str = "CB4F4CC2";
/// The kinds of dimensions, each with its class version and the bytes between its last
/// attribute and the byte that says it is driven; none: it stands in front of the colour.
const DIMENSIONS: [(&str, u32, Option<usize>); 5] = [("8C780195", 3, Some(129)), ("6EEAFDE5", 1, Some(146)), ("8EDAC24D", 0, Some(153)), ("664AD49F", 0, Some(153)), (TANGENT_SIZE, 0, None)];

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
const POLYGON: u64 = 0x2000;

const ALIGNED: u64 = 0x4000;
const ANGLE: u64 = 0x8000;
const DIAMETER: u64 = 0x1_0000;
const RADIUS: u64 = 0x2_0000;
const ACROSS: u64 = 0x40_0000;
const UP: u64 = 0x80_0000;
const MAJOR: u64 = 0x100_0000;
const MINOR: u64 = 0x200_0000;
const RINGS: u64 = 0x800_0000;
const AXIS_DIAMETER: u64 = 0x2_0000_0000;
const TO_EDGE: u64 = 0x40_0000_0000;
const OFFSET: u64 = 0x10_0000_0000;

/// How far, mm, the file's places may be from what a constraint asks for.
const OFF: f64 = 1e-4;
/// The same for a direction, radians.
const TURNED: f64 = 1e-6;
/// How far apart, mm, places of the file are one in the tables.
const ONE: f64 = 2e-5;

/// The most curves of a sketch whose dimensions are read: SolidCraft solves it each time.
const MOST: usize = 1000;

/// How far, mm, an edge of SolidCraft's may be from the file's to be the same.
const SAME_EDGE: f64 = 1e-3;

/// What a sketch says of a projection that is fixed where the file has it.
const FROM_BODY: &str = "an edge taken from a body";
const FROM_SKETCH: &str = "a curve taken from another sketch";

/// What a curve or a point of a sketch is the projection of, in the component's coordinates, mm.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// An edge of a body: its start, its middle and its end.
    Edge([[f64; 3]; 3]),
    Corner([f64; 3]),
    /// A curve of another sketch: the place of that feature and the curve's id there.
    Curve(usize, String),
}

impl Source {
    fn kind(&self) -> &'static str {
        match self {
            Source::Curve(..) => FROM_SKETCH,
            _ => FROM_BODY,
        }
    }
}

/// A curve of a sketch's tables, or a point, with what it is taken from.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    /// The number of the curve; none: the point `points[0]`.
    pub curve: Option<usize>,
    /// The points of the tables that are its own.
    pub points: Vec<usize>,
    pub from: Source,
}

/// What of a sketch does not follow the file's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rest {
    /// The place of the sketch among the features.
    pub sketch: usize,
    /// What is fixed where the file has it, by kind.
    pub unread: Vec<&'static str>,
    /// Its projections, fixed until SolidCraft's names of their sources are known.
    pub taken: Vec<Taken>,
}

impl Rest {
    /// The kinds of what is fixed.
    pub(super) fn fixed(&self) -> BTreeSet<&'static str> {
        self.unread.iter().copied().chain(self.taken.iter().map(|t| t.from.kind())).collect()
    }
}

/// Where a sketch stands and what its projections may name.
pub(super) struct Around<'a> {
    /// The sketch's feature in the file.
    pub(super) feature: u64,
    /// Its origin (mm) and its two directions.
    pub(super) plane: [[f64; 3]; 3],
    /// A curve of a sketch before it (the sketch's object, the curve's number): the place of
    /// that feature, the curve's id there, and its start, middle and end.
    pub(super) curve_of: &'a dyn Fn(u64, u64) -> Option<(usize, String, [[f64; 3]; 3])>,
}

impl Around<'_> {
    /// The place `p` seen along the sketch's normal.
    fn seen(&self, p: [f64; 3]) -> V2 {
        let v = [0, 1, 2].map(|k| p[k] - self.plane[0][k]);
        [dot(v, self.plane[1]), dot(v, self.plane[2])]
    }
}

/// What the projections of a sketch made (docs/fusion/FORMAT.md "Projected curves"): by the
/// object of each curve or point its source with that one's start, middle and end as the sketch
/// sees them, or the kind of a source that is not read.
type Sources = HashMap<u64, Result<(Source, [V2; 3]), &'static str>>;

fn projections(design: &Design, around: &Around) -> Sources {
    let mut out = HashMap::new();
    for p in design.refs_of(around.feature, PROJECTION) {
        let Some(made) = design.refs_of(p, PROJECTED).first().and_then(|m| made_by(design, *m)) else { continue };
        let picks: Vec<u64> = design.refs_of(p, PROFILE).first().and_then(|h| held(design, *h)).unwrap_or_default();
        for (token, object) in &made {
            let kind = if design.group(*token) == SKETCH_TOKEN { FROM_SKETCH } else { FROM_BODY };
            let of = match (&picks[..], made.len()) {
                (&[one], 1) => source_of(design, around, one),
                _ => None,
            };
            let of = of.or_else(|| of_a_face(design, *token));
            out.insert(*object, of.map(|(of, at)| (of, at.map(|p| around.seen(p)))).ok_or(kind));
        }
    }
    out
}

/// What a projection made (`CA72DD8E`): the mark of each source with the sketch's object.
fn made_by(design: &Design, id: u64) -> Option<Vec<(u64, u64)>> {
    if design.class_version(id) != 0 {
        return None;
    }
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    if c.take(2)? != [0, 0] {
        return None;
    }
    (0..c.count(19)?).map(|_| Some((design.reference(&mut c)?.id()?, c.u64()?))).collect()
}

/// The edge of a projected face that has the mark `token`: its copy ends with it.
fn of_a_face(design: &Design, token: u64) -> Option<(Source, [[f64; 3]; 3])> {
    let copies = [STRAIGHT_EDGE, CIRCULAR_EDGE].into_iter().flat_map(|class| design.of(class));
    let mut with = copies.filter(|copy| design.refs(*copy).contains(&token)).filter_map(|copy| edge_source(design, copy));
    let one = with.next()?;
    // the same edge may be picked elsewhere too
    with.all(|o| (0..3).all(|k| apart(o.1[k], one.1[k]) <= SAME_EDGE)).then_some(one)
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    let v = [0, 1, 2].map(|k| a[k] - b[k]);
    dot(v, v).sqrt()
}

fn edge_source(design: &Design, copy: u64) -> Option<(Source, [[f64; 3]; 3])> {
    let at = |t: f64| edge_at(design, copy, copy, t).ok().map(|e| e.0);
    let at = [at(0.0)?, at(0.5)?, at(1.0)?];
    Some((Source::Edge(at), at))
}

/// What the pick `pick` of a projection names, with its start, middle and end.
fn source_of(design: &Design, around: &Around, pick: u64) -> Option<(Source, [[f64; 3]; 3])> {
    if design.group(pick) == PLANE_SELECTION {
        let (sketch, curve) = sketch_pick(design, line_selection(design, pick)?.0)?;
        return (around.curve_of)(sketch, curve).map(|(place, id, at)| (Source::Curve(place, id), at));
    }
    let &[copy] = &selection_copies(design, pick, true)?[..] else { return None };
    match design.group(copy) {
        STRAIGHT_EDGE | CIRCULAR_EDGE => edge_source(design, copy),
        CORNER => {
            let d = design.bytes(copy);
            let v: [f64; 3] = f64s(&mut Cursor { d, p: structure::header(d, copy)?.1 + 2 })?;
            let at = v.map(|x| x * MM);
            Some((Source::Corner(at), [at; 3]))
        }
        _ => None,
    }
}

/// Whether the edge seen from `s` over `m` to `e` runs as `piece`, either way.
fn runs_as(piece: &Piece, [s, m, e]: [V2; 3]) -> bool {
    let near = |a: V2, b: V2| off(a, b) <= OFF;
    match piece {
        Piece::Arc { c, r, .. } if full(piece) => near(s, e) && near([(s[0] + m[0]) / 2.0, (s[1] + m[1]) / 2.0], *c) && (off(s, m) / 2.0 - r).abs() <= OFF,
        Piece::Line(..) | Piece::Arc { .. } => near(m, piece.at(0.5)) && (near(s, piece.at(0.0)) && near(e, piece.at(1.0)) || near(s, piece.at(1.0)) && near(e, piece.at(0.0))),
        _ => false,
    }
}

/// An edge of SolidCraft's: its body, its name, its start, middle and end, its length.
struct Named<'a> {
    body: &'a Value,
    name: &'a str,
    at: [[f64; 3]; 3],
    length: Option<f64>,
}

impl Named<'_> {
    /// Whether it does not end in `p`, a point on it.
    fn runs_through(&self, p: [f64; 3]) -> bool {
        apart(self.at[0], self.at[2]) <= SAME_EDGE || [self.at[0], self.at[2]].iter().all(|end| apart(*end, p) > SAME_EDGE)
    }

    /// Whether the point `p` is on it: on the line or the arc its three points and its length
    /// say it is, or else in its middle.
    fn holds(&self, p: [f64; 3]) -> bool {
        let [s, m, e] = self.at;
        let less = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| a[k] - b[k]);
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let is = |length: f64| self.length.is_some_and(|l| (l - length).abs() <= SAME_EDGE);
        if apart(p, m) <= SAME_EDGE {
            return true;
        }
        let long = apart(s, e);
        if long > SAME_EDGE && is(long) {
            let t = dot(less(p, s), less(e, s)) / (long * long);
            return (0.0..=1.0).contains(&t) && apart(p, [0, 1, 2].map(|k| s[k] + t * (e[k] - s[k]))) <= SAME_EDGE;
        }
        if long <= SAME_EDGE {
            // a full circle: its plane is not told
            let r = apart(s, m) / 2.0;
            return is(2.0 * PI * r) && (apart(p, [0, 1, 2].map(|k| (s[k] + m[k]) / 2.0)) - r).abs() <= SAME_EDGE;
        }
        // the arc from s over m to e: its middle, halfway, is on the line from the chord's to the centre
        let half = [0, 1, 2].map(|k| (s[k] + e[k]) / 2.0);
        let rise = apart(m, half);
        if rise <= SAME_EDGE {
            return false;
        }
        let r = (long * long / 4.0 + rise * rise) / (2.0 * rise);
        let up = less(m, half).map(|c| c / rise);
        let centre = [0, 1, 2].map(|k| m[k] - r * up[k]);
        let across = less(e, s).map(|c| c / long);
        let turn = (long / 2.0).atan2(r - rise);
        if !is(2.0 * turn * r) {
            return false;
        }
        let v = less(p, centre);
        let (x, y) = (dot(v, up), dot(v, across));
        let on = [0, 1, 2].map(|k| centre[k] + x * up[k] + y * across[k]);
        apart(p, on) <= SAME_EDGE && (x.hypot(y) - r).abs() <= SAME_EDGE && y.atan2(x).abs() <= turn
    }
}

/// SolidCraft's names of the edges that hold the points `picked`, each on one edge of `edges`
/// (of its body `body`, where that is told) whose name no other edge there has. None: one of them is not found so.
pub(super) fn edge_names(picked: &[[f64; 3]], body: Option<&str>, edges: &Value) -> Option<Vec<String>> {
    let edges: Vec<Named> = named_edges(edges).into_iter().filter(|n| body.is_none_or(|b| n.body == b)).collect();
    let of = |p: &[f64; 3]| {
        // where one runs on through the point others end at, as a circle does at its cylinder's
        // seam, that one is meant
        let found: Vec<&Named> = edges.iter().filter(|n| n.holds(*p)).collect();
        let on: Vec<&Named> = found.iter().copied().filter(|n| found.len() > 1 && n.runs_through(*p)).collect();
        let [one] = (if on.is_empty() { &found } else { &on })[..] else { return None };
        (!one.name.is_empty() && edges.iter().filter(|n| n.name == one.name).count() == 1).then(|| one.name.to_string())
    };
    picked.iter().map(of).collect()
}

/// The one straight edge along the line `axis` (a point, its direction), the longest of several:
/// the edge, when no other there has its name.
pub(super) fn edge_along(axis: &[[f64; 3]; 2], edges: &Value) -> Option<Axle> {
    let edges = named_edges(edges);
    let off = |p: [f64; 3]| {
        let d = super::cross([0, 1, 2].map(|k| p[k] - axis[0][k]), axis[1]);
        super::dot(d, d).sqrt()
    };
    let on = edges.iter().filter(|n| n.at.iter().all(|p| off(*p) <= SAME_EDGE) && edges.iter().filter(|o| o.name == n.name).count() == 1 && !n.name.is_empty());
    let one = on.max_by(|a, b| apart(a.at[0], a.at[2]).total_cmp(&apart(b.at[0], b.at[2])))?;
    let way = super::unit([0, 1, 2].map(|k| one.at[2][k] - one.at[0][k]));
    Some(Axle { at: one.at[1], name: one.name.to_string(), way })
}

/// The edges that end in the point `at`, when each has a name no other edge has.
pub(super) fn edges_at(at: [f64; 3], edges: &Value) -> Option<Vec<Axle>> {
    let edges = named_edges(edges);
    let ends = |n: &&Named| [n.at[0], n.at[2]].iter().any(|p| apart(*p, at) <= SAME_EDGE);
    let alone = |n: &Named| !n.name.is_empty() && edges.iter().filter(|o| o.name == n.name).count() == 1;
    let found: Vec<&Named> = edges.iter().filter(ends).collect();
    let axle = |n: &&Named| Axle { at: n.at[1], name: n.name.to_string(), way: super::unit([0, 1, 2].map(|k| n.at[2][k] - n.at[0][k])) };
    (found.len() > 1 && found.iter().all(|n| alone(n))).then(|| found.iter().map(axle).collect())
}

/// The one round edge of the radius `radius` about the line `axis`, in the plane across it
/// through its point, when no other edge has its name.
pub(super) fn edge_about(axis: &[[f64; 3]; 2], radius: f64, edges: &Value) -> Option<Axle> {
    let edges = named_edges(edges);
    let round = |p: [f64; 3]| (apart(p, axis[0]) - radius).abs() <= SAME_EDGE && super::dot([0, 1, 2].map(|k| p[k] - axis[0][k]), axis[1]).abs() <= SAME_EDGE;
    let mut found = edges.iter().filter(|n| n.at.iter().all(|p| round(*p)) && edges.iter().filter(|o| o.name == n.name).count() == 1 && !n.name.is_empty());
    let one = found.next().filter(|_| found.next().is_none())?;
    Some(Axle { at: one.at[1], name: one.name.to_string(), way: axis[1] })
}

/// The edges a host gives for one place of the timeline: `[{"body", "edges": [...]}]`.
fn named_edges(bodies: &Value) -> Vec<Named<'_>> {
    let place = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]);
    let mut out = Vec::new();
    for b in bodies.as_array().into_iter().flatten() {
        for e in b["edges"].as_array().into_iter().flatten() {
            if let (Some(name), Some(s), Some(m), Some(z)) = (e["name"].as_str(), place(&e["start"]), place(&e["mid"]), place(&e["end"])) {
                out.push(Named { body: &b["body"], name, at: [s, m, z], length: e["length"].as_f64() });
            }
        }
    }
    out
}

/// The faces an edge's name joins: what stands between the bars outside of brackets.
pub(super) fn faces(name: &str) -> Vec<&str> {
    let (mut out, mut deep, mut from) = (Vec::new(), 0, 0);
    for (k, c) in name.char_indices() {
        match c {
            '(' | '[' => deep += 1,
            ')' | ']' => deep -= 1,
            '|' if deep == 0 => {
                out.push(&name[from..k]);
                from = k + 1;
            }
            _ => {}
        }
    }
    out.push(&name[from..]);
    out
}

/// The link's source to the edge or the corner `from`, by SolidCraft's name; none: SolidCraft
/// has no such one there, or two.
fn link_source(from: &Source, edges: &[Named], own: &dyn Fn(&str) -> Option<String>) -> Option<Value> {
    let near = |a: [f64; 3], b: [f64; 3]| apart(a, b) <= SAME_EDGE;
    let middle = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| (a[k] + b[k]) / 2.0);
    match from {
        Source::Curve(place, id) => Some(json!({ "source": { "type": "sketch_curve", "sketch": place, "curve": id } })),
        Source::Edge(f) => {
            let same = |n: &&Named| {
                let e = &n.at;
                match (near(f[0], f[2]), near(e[0], e[2])) {
                    // a circle may start elsewhere
                    (true, true) => {
                        let (c, r) = (middle(f[0], f[1]), apart(f[0], f[1]) / 2.0);
                        near(middle(e[0], e[1]), c) && (apart(e[0], e[1]) / 2.0 - r).abs() <= SAME_EDGE
                    }
                    (false, false) => near(f[1], e[1]) && (near(f[0], e[0]) && near(f[2], e[2]) || near(f[0], e[2]) && near(f[2], e[0])),
                    _ => false,
                }
            };
            let mut found = edges.iter().filter(same);
            let one = found.next().filter(|_| found.next().is_none())?;
            Some(json!({ "source": { "type": "edge", "body": one.body, "at": one.at[1].map(num) }, "edge_name": own(one.name)? }))
        }
        Source::Corner(at) => {
            let there: Vec<&Named> = edges.iter().filter(|n| near(n.at[0], *at) || near(n.at[2], *at)).collect();
            let body = there.first()?.body;
            let mut names: BTreeSet<&str> = BTreeSet::new();
            for n in &there {
                let of = faces(n.name);
                if n.body != body || of.len() != 2 {
                    return None;
                }
                names.extend(of);
            }
            (names.len() > 2).then_some(())?;
            let name = names.into_iter().collect::<Vec<_>>().join("|");
            Some(json!({ "source": { "type": "vertex", "body": body, "at": at.map(num) }, "vertex_name": own(&name)? }))
        }
    }
}

/// Links the projections `rest` names in the sketch to their sources: `edges` are SolidCraft's in
/// front of the sketch, `own` gives a name as a history keeps it ([`placed`]). What finds no
/// source stays as it is. Whether any was linked.
pub(super) fn link(sketch: &mut Value, rest: &mut Rest, edges: &Value, own: &dyn Fn(&str) -> Option<String>) -> bool {
    let edges = named_edges(edges);
    let mut links: Vec<Value> = Vec::new();
    rest.taken.retain(|t| {
        let Some(mut one) = link_source(&t.from, &edges, own) else { return true };
        let id = format!("j{}", links.len() + 1);
        (one["id"], one["kind"]) = (json!(id), json!("project"));
        links.push(one);
        for p in &t.points {
            sketch["points"][*p]["link"] = json!(id);
        }
        if let Some(k) = t.curve {
            sketch["curves"][k]["link"] = json!(id);
            if let Some(curve) = sketch["curves"][k].as_object_mut() {
                curve.remove("fixed");
            }
        }
        false
    });
    let any = !links.is_empty();
    if any {
        sketch["links"] = json!(links);
    }
    any
}

/// A name of SolidCraft's with each feature it speaks of changed: the word `F` and its number. None: `change` gives none for one of them.
fn renamed(name: &str, mark: &str, change: &dyn Fn(u64) -> Option<String>) -> Option<String> {
    let mut out = String::with_capacity(name.len() + 8);
    let mut rest = name;
    while let Some(at) = rest.find(mark) {
        let starts = !rest[..at].chars().next_back().or(out.chars().next_back().filter(|_| at == 0)).is_some_and(|c| c.is_alphanumeric() || c == '_');
        let digits = rest[at + mark.len()..].bytes().take_while(u8::is_ascii_digit).count();
        let end = at + mark.len() + digits;
        out.push_str(&rest[..at]);
        match rest[at + mark.len()..end].parse() {
            Ok(id) if starts && !rest[end..].starts_with(|c: char| c.is_alphanumeric() || c == '_') => out.push_str(&change(id)?),
            _ => out.push_str(&rest[at..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    Some(out)
}

/// The name `name` of a design whose history starts with the feature `first`, with the places of
/// the features in the history: `F@0` is its first.
pub(super) fn placed(name: &str, first: u64) -> Option<String> {
    renamed(name, "F", &|id| Some(format!("F@{}", id.checked_sub(first)?)))
}

/// The name `name` that [`placed`] gave, in a history whose first feature is `first`.
pub(super) fn numbered(name: &str, first: u64) -> String {
    renamed(name, "F@", &|k| Some(format!("F{}", first + k))).unwrap_or_default()
}

/// The sketch's links written for a history whose first feature is `first`: the other way
/// around as [`placed`].
pub(super) fn write_links(sketch: &mut Value, first: u64) {
    for l in sketch.get_mut("links").and_then(Value::as_array_mut).into_iter().flatten() {
        if l["source"]["type"] == "sketch_curve" {
            l["source"]["sketch"] = json!(first + l["source"]["sketch"].as_u64().unwrap_or_default());
        }
        for key in ["edge_name", "vertex_name"] {
            if let Some(name) = l[key].as_str().map(|n| numbered(n, first)) {
                l[key] = json!(name);
            }
        }
    }
}

/// A sketch with its dimensions.
pub(super) struct Dimensioned {
    pub(super) sketch: Value,
    /// The parameter items its dimensions name.
    pub(super) items: Vec<u64>,
    /// What of the file is not in it, by kind: the curves and points these name are fixed.
    pub(super) unread: Vec<&'static str>,
    pub(super) regions: Followed,
    /// Its projections ([`Rest::taken`]).
    pub(super) taken: Vec<Taken>,
    /// The points holes are put on: the number in the file's sketch, the id and the place here.
    pub(super) marks: Vec<(u64, String, V2)>,
}

/// The regions of a sketch, by which a profile is named by its curves and so follows them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Followed {
    /// All curves cut them.
    all: Vec<regions::Region>,
    /// The curves that are no construction geometry in the file do.
    solid: Vec<regions::Region>,
    /// The curves that are.
    dashed: Vec<usize>,
}

impl Followed {
    fn of(curves: &[Curve], sketch: &Value) -> Followed {
        let nothing = |k: usize| sketch["curves"][k]["construction"] == true;
        let found = |keep: &dyn Fn(usize) -> bool| {
            let of: Vec<usize> = (0..curves.len()).filter(|&k| !nothing(k) && keep(k)).collect();
            let shapes: Vec<Shape> = of.iter().map(|&k| shape(&curves[k].piece)).collect();
            let mut all = regions::regions(&shapes).unwrap_or_default();
            all.iter_mut().for_each(|r| r.curves.iter_mut().for_each(|c| *c = of[*c]));
            all
        };
        let dashed: Vec<usize> = (0..curves.len()).filter(|&k| curves[k].construction && !nothing(k)).collect();
        let all = found(&|_| true);
        let solid = if dashed.is_empty() { Vec::new() } else { found(&|k| !curves[k].construction) };
        Followed { all, solid, dashed }
    }

    /// Has the profiles of `sketch` with the points `picks` (one list for each) follow its
    /// curves, and draws the file's construction curves as such where the profiles stay the same
    /// and nothing else uses the sketch (`alone`).
    pub(super) fn follow(&self, sketch: &mut Value, picks: &[Vec<V2>], alone: bool) {
        let same = |picks: &Vec<V2>| {
            let taken: Option<BTreeSet<usize>> = picks.iter().map(|p| regions::region_at(&self.solid, *p)).collect();
            let given: BTreeSet<usize> = picks.iter().filter_map(|p| regions::region_at(&self.all, *p)).collect();
            taken.is_some_and(|taken| (0..self.all.len()).all(|k| given.contains(&k) || regions::region_at(&self.solid, self.all[k].at).is_none_or(|s| !taken.contains(&s))))
        };
        let dash = alone && !self.dashed.is_empty() && picks.iter().all(same);
        if dash {
            self.dashed.iter().for_each(|k| sketch["curves"][*k]["construction"] = json!(true));
        }
        let of = if dash { &self.solid } else { &self.all };
        let mut follows = Vec::new();
        for p in picks.iter().flatten() {
            let Some(at) = regions::region_at(of, *p) else { continue };
            if of.iter().filter(|r| r.curves == of[at].curves).count() == 1 {
                let ids: Vec<&Value> = of[at].curves.iter().map(|k| &sketch["curves"][*k]["id"]).collect();
                follows.push(json!([p, ids]));
            }
        }
        sketch[FOLLOWS] = json!(follows);
    }
}

/// Where a sketch keeps, until it is written, the curves around each point a profile names.
pub(super) const FOLLOWS: &str = "follows";

/// The profiles `points` of the sketch by their curves, when each has some.
pub(super) fn by_curves(sketch: &Value, points: &Value) -> Option<Value> {
    let follows = sketch[FOLLOWS].as_array()?;
    let mut loops: Vec<&Value> = Vec::new();
    for p in points.as_array().filter(|p| !p.is_empty())? {
        let ids = &follows.iter().find(|f| f[0] == *p)?[1];
        if !loops.contains(&ids) {
            loops.push(ids);
        }
    }
    Some(json!({ "type": "curves", "loops": loops }))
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

/// One direction of a rectangular pattern.
#[derive(Clone, Copy)]
struct Along {
    line: Option<u64>,
    count: usize,
    centred: bool,
    /// The items of its count and its distance.
    items: [u64; 2],
}

enum Relation {
    Constraint(Constraint),
    /// Its curves, each behind the one it is the offset of.
    Offset(Vec<u64>),
    /// It says that the control points of a spline are the file's points, and holds nothing.
    ControlPolygon,
    Rectangular { along: [Along; 2], extent: bool, curves: Vec<u64> },
    Circular { angle: f64, count: usize, items: [u64; 2], centre: u64, curves: Vec<u64> },
    /// It is not read, or not carried over: what it is, and what it names.
    Unread(&'static str, Vec<u64>),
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

/// The end every relation of a sketch has: the sketch, the kind, the entities, a byte.
fn related(design: &Design, c: &mut Cursor) -> Option<Constraint> {
    design.reference(c)?;
    let (kind, of) = (c.u64()?, references(design, c)?);
    c.take(1)?;
    (c.p == c.d.len()).then_some(Constraint { kind, of })
}

fn constraint(design: &Design, id: u64) -> Option<Constraint> {
    if design.group(id) != CONSTRAINT || design.class_version(id) != 3 {
        return None;
    }
    let d = design.bytes(id);
    related(design, &mut Cursor { d, p: fields(d)? })
}

fn rectangular(design: &Design, id: u64) -> Option<Relation> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: fields(d)? };
    let flags = c.take(3)?;
    if design.class_version(id) != 5 || flags.iter().any(|f| *f > 1) {
        return None;
    }
    let lines = references(design, &mut c)?;
    if c.take(8)?.iter().any(|b| *b != 0) {
        return None;
    }
    let mut along = Vec::new();
    for k in 0..2 {
        let count = c.u32()? as usize;
        let counted = design.reference(&mut c)?.id()?;
        c.take(32)?;
        let distance = design.reference(&mut c)?.id()?;
        along.push(Along { line: lines.get(k).copied(), count, centred: flags[1 + k] == 1, items: [counted, distance] });
    }
    let of = related(design, &mut c)?;
    Some(Relation::Rectangular { along: [along[0], along[1]], extent: flags[0] == 1, curves: of.of })
}

fn circular(design: &Design, id: u64) -> Option<Relation> {
    let d = design.bytes(id);
    let mut c = Cursor { d, p: fields(d)? };
    if design.class_version(id) != 3 {
        return None;
    }
    let turned = design.reference(&mut c)?.id()?;
    let counted = design.reference(&mut c)?.id()?;
    let (angle, count) = (c.f64()?, c.u32()? as usize);
    if c.take(9)?.iter().any(|b| *b != 0) {
        return None;
    }
    let mut curves = related(design, &mut c)?.of;
    let centre = curves.pop().filter(|p| design.group(*p) == POINT)?;
    Some(Relation::Circular { angle, count, items: [counted, turned], centre, curves })
}

fn relation(design: &Design, id: u64) -> Relation {
    let plain = || {
        let d = design.bytes(id);
        related(design, &mut Cursor { d, p: fields(d)? })
    };
    let (what, read) = match design.group(id) {
        CONSTRAINT => ("a constraint", constraint(design, id).map(Relation::Constraint)),
        OFFSET_CURVES if design.class_version(id) == 0 => ("an offset", plain().map(|r| Relation::Offset(r.of))),
        OFFSET_CURVES => ("an offset", None),
        CONTROL_POLYGON => ("a control polygon", plain().map(|_| Relation::ControlPolygon)),
        SMOOTH => ("a smooth constraint", None),
        RECTANGULAR => ("a rectangular pattern", rectangular(design, id)),
        CIRCULAR_PATTERN => ("a circular pattern", circular(design, id)),
        _ => ("a constraint", None),
    };
    read.unwrap_or_else(|| Relation::Unread(what, design.refs(id)))
}

fn dimension(design: &Design, id: u64) -> Option<Dimension> {
    let &(_, version, before) = DIMENSIONS.iter().find(|k| k.0 == design.group(id))?;
    if design.class_version(id) != version {
        return None;
    }
    let d = design.bytes(id);
    let from = match before {
        Some(before) => fields(d)? + before,
        // the colour's last number, a byte, three numbers 0 and one 1
        None => {
            let mut told = vec![0, 0, 0x80, 0x3f, 1];
            told.extend([0; 24]);
            find(d, &told, fields(d)?)?.checked_sub(13)?
        }
    };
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

/// What holds a curve besides its relations.
#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Free,
    /// The user fixed it.
    Fixed,
    /// It is the projection of an edge.
    Projected,
}

/// What holds a curve; none: its bytes do not say.
fn curve_hold(design: &Design, curve: &Curve) -> Option<Hold> {
    let id = curve.object;
    let d = design.bytes(id);
    let mut c = Cursor { d, p: fields(d)? };
    match (design.group(id), &curve.piece) {
        (LINE, _) if design.class_version(id) == 2 => {
            c.take(96)?;
            design.reference(&mut c)?;
            design.reference(&mut c)?;
        }
        (CIRCLE, piece) if design.class_version(id) == 0 => {
            c.take(96)?;
            design.reference(&mut c)?;
            // a circle has the places of an arc's ends, empty
            if full(piece) {
                c.take(2)?;
            } else {
                design.reference(&mut c)?;
                design.reference(&mut c)?;
            }
        }
        (ELLIPSE, _) if curve.ellipse.is_some() && design.class_version(id) == 2 => {
            c.take(104)?;
            design.reference(&mut c)?;
            c.take(1)?;
            design.reference(&mut c)?;
            design.reference(&mut c)?;
        }
        (CONIC, _) if conic_rho(curve).is_some() && design.class_version(id) == 1 => {
            spline(design, id, &mut c)?;
            // a tolerance, two bytes, where it starts and ends, its corner and its ends with a
            // byte behind each, then the head of its second part
            c.take(26)?;
            design.reference(&mut c)?;
            for _ in 0..2 {
                design.reference(&mut c)?;
                c.take(1)?;
            }
            let head = c.take(19)?;
            if head[7..15] != id.to_le_bytes() {
                return None;
            }
        }
        _ => return None,
    }
    Some(match c.take(7)? {
        [0, 0, 0, 0, 0, 0, 0] => Hold::Free,
        [_, _, _, _, 1, _, _] => Hold::Projected,
        _ => Hold::Fixed,
    })
}

/// A place in the tables that names a point: the curve, and its key or the number among the
/// points of a spline.
#[derive(Clone, Copy)]
enum Slot {
    Key(&'static str),
    Of(usize),
}

/// The sketch being written: the tables of [`tables`] and the curves they were made of.
struct Drawing<'a> {
    design: &'a Design<'a>,
    curves: &'a [Curve],
    sketch: Value,
    places: Vec<V2>,
    /// The table's curve of each of the file's.
    index: HashMap<u64, usize>,
    /// The table's point of each of the file's.
    at: HashMap<u64, usize>,
    items: Vec<u64>,
    params: &'a HashMap<u64, &'a Parameter>,
    /// The offsets, each with whether its dimension is written.
    offsets: Vec<(Vec<u64>, bool)>,
    /// The kinds of the curves that stay as they are, for the file's points of them are not all
    /// read.
    stiff: BTreeSet<&'static str>,
    sources: &'a Sources,
    taken: Vec<Taken>,
}

fn off(a: V2, b: V2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn turn(u: V2, v: V2) -> f64 {
    u[0] * v[1] - u[1] * v[0]
}

fn along(u: V2, v: V2) -> f64 {
    u[0] * v[0] + u[1] * v[1]
}

/// Which of the file's points are one: named by the lowest number of each group.
struct Groups(BTreeMap<u64, u64>);

impl Groups {
    fn of(&self, id: u64) -> u64 {
        self.0.get(&id).copied().unwrap_or(id)
    }

    fn tie(&mut self, a: u64, b: u64) {
        let (a, b) = (self.of(a), self.of(b));
        let (to, from) = (a.min(b), a.max(b));
        if to != from {
            self.0.values_mut().filter(|g| **g == from).for_each(|g| *g = to);
        }
    }
}

/// The group of what the file holds in place, and of the origin: no object has the number.
const HELD: u64 = 0;

impl<'a> Drawing<'a> {
    /// The tables `plain` with a point for each of the file's that may move by itself, and
    /// everything free that the file holds by its relations alone, but for `held`.
    fn new(design: &'a Design<'a>, curves: &'a [Curve], plain: &Value, params: &'a HashMap<u64, &'a Parameter>, relations: &[Relation], measured: &[&Dimension], held: &BTreeSet<u64>, sources: &'a Sources, marks: &[(u64, u64)]) -> Option<Drawing<'a>> {
        let places = plain["points"].as_array()?.iter().map(|p| Some([p["pos"][0].as_f64()?, p["pos"][1].as_f64()?])).collect::<Option<_>>()?;
        let index = curves.iter().enumerate().map(|(k, c)| (c.object, k)).collect();
        let mut to = Drawing { design, curves, sketch: plain.clone(), places, index, at: HashMap::new(), items: Vec::new(), params, offsets: Vec::new(), stiff: BTreeSet::new(), sources, taken: Vec::new() };
        to.points(relations, measured, held, marks)?;
        Some(to)
    }

    /// The places of the tables where a curve names a point.
    fn slots(&self, curve: usize) -> Vec<Slot> {
        let one = &self.sketch["curves"][curve];
        let keys = ["c", "m", "a", "b", "apex"].into_iter().filter(|k| one[*k].is_u64()).map(Slot::Key);
        keys.chain((0..one["pts"].as_array().map_or(0, Vec::len)).map(Slot::Of)).collect()
    }

    fn slot(&mut self, curve: usize, slot: Slot) -> &mut Value {
        let one = &mut self.sketch["curves"][curve];
        match slot {
            Slot::Key(key) => &mut one[key],
            Slot::Of(n) => &mut one["pts"][n],
        }
    }

    /// The file's points a curve names: its own, those of the axes of an ellipse and those of
    /// the control polygon of a spline.
    fn named(&self, curve: u64) -> Vec<u64> {
        let mut out = self.design.refs_of(curve, POINT);
        for axis in self.design.refs_of(curve, ELLIPSE_AXIS) {
            out.extend(self.design.refs_of(axis, POINT));
        }
        out
    }

    /// Gives each of the file's points its place in the tables. Two that only stand at one
    /// place come apart in Fusion: they are one in the tables when they are one object, or a
    /// coincidence, a common centre or an axis they are mirrored on ties them, or when the
    /// file holds both.
    fn points(&mut self, relations: &[Relation], measured: &[&Dimension], held: &BTreeSet<u64>, marks: &[(u64, u64)]) -> Option<()> {
        let design = self.design;
        // the control points of the splines whose control polygon is the file's
        let mut polygons: HashMap<u64, Vec<u64>> = HashMap::new();
        for s in self.curves.iter().filter(|c| design.group(c.object) == SPLINE) {
            for id in design.of(CONTROL_POLYGON).into_iter().filter(|p| design.refs(*p).contains(&s.object)) {
                let sides = design.refs_of(id, HELPER_LINES[4]);
                polygons.insert(s.object, sides.into_iter().flat_map(|l| design.refs_of(l, POINT)).collect());
            }
        }
        // every slot with the file's point in it
        let mut filled: Vec<(usize, Slot, Option<u64>)> = Vec::new();
        let mut place: BTreeMap<u64, (V2, bool)> = BTreeMap::new();
        let mut stays: BTreeSet<u64> = BTreeSet::new();
        // the curves whose sources are read, and the points of the file that stand with them
        let mut sourced: BTreeMap<usize, &Source> = BTreeMap::new();
        let mut led: BTreeSet<u64> = BTreeSet::new();
        for (k, curve) in self.curves.iter().enumerate() {
            let mut ids = self.named(curve.object);
            ids.extend(polygons.get(&curve.object).into_iter().flatten());
            for id in &ids {
                place.insert(*id, point(design, *id)?);
            }
            let mut all = true;
            for slot in self.slots(k) {
                let table = usize::try_from(self.slot(k, slot).as_u64()?).ok()?;
                let at = self.places[table];
                let id = ids.iter().copied().find(|id| off(place[id].0, at) <= ONE);
                all &= id.is_some();
                filled.push((k, slot, id));
            }
            let free = match polygons.contains_key(&curve.object) {
                true => Some(Hold::Free),
                false => curve_hold(design, curve),
            };
            if free == Some(Hold::Projected) {
                match self.sources.get(&curve.object) {
                    Some(Ok((source, at))) if all && runs_as(&curve.piece, *at) => {
                        sourced.insert(k, source);
                        led.extend(ids.iter().copied());
                    }
                    Some(Err(kind)) => drop(self.stiff.insert(kind)),
                    _ => drop(self.stiff.insert(FROM_BODY)),
                }
            }
            if !all || free.is_none() {
                self.stiff.insert(match design.group(curve.object) {
                    SPLINE | PLAIN_SPLINE => "a spline through its points",
                    CONIC => "a conic",
                    ELLIPSE => "an ellipse",
                    _ => "a curve",
                });
            }
            if !all || free != Some(Hold::Free) || held.contains(&curve.object) {
                if !sourced.contains_key(&k) || held.contains(&curve.object) {
                    stays.extend(ids);
                }
                if ["circle", "ellipse"].iter().any(|t| self.sketch["curves"][k]["type"] == *t) {
                    self.sketch["curves"][k]["fixed"] = json!(true);
                }
            }
        }
        // the points only a relation, a dimension or a hole names, in the file's order
        let mut lone: Vec<u64> = Vec::new();
        let named = relations.iter().flat_map(|r| match r {
            Relation::Constraint(c) => c.of.clone(),
            Relation::Circular { centre, .. } => vec![*centre],
            _ => Vec::new(),
        });
        for id in named.chain(measured.iter().flat_map(|d| d.of.iter().copied())).chain(marks.iter().map(|m| m.1)).filter(|id| design.group(*id) == POINT) {
            if !place.contains_key(&id) {
                place.insert(id, point(design, id)?);
                lone.push(id);
            }
        }
        // the centre of an offset arc is marked too: it is its source's
        let made: BTreeSet<u64> = relations.iter().flat_map(|r| match r {
            Relation::Offset(of) => of.chunks_exact(2).filter_map(|p| self.centre_of(p[1], &place)).collect(),
            _ => Vec::new(),
        }).collect();
        // a projected corner, or an edge seen along itself
        let corners: BTreeMap<u64, &Source> = place.iter().filter(|(id, _)| !led.contains(id)).filter_map(|(id, (p, _))| match self.sources.get(id) {
            Some(Ok((source, at))) if at.iter().all(|q| off(*q, *p) <= OFF) => Some((*id, source)),
            _ => None,
        }).collect();
        led.extend(corners.keys());
        for (id, (_, free)) in &place {
            if !free && !made.contains(id) && !led.contains(id) || held.contains(id) {
                stays.insert(*id);
            }
        }
        let mut one = Groups(place.keys().map(|id| (*id, *id)).chain([(HELD, HELD)]).collect());
        stays.iter().for_each(|id| one.tie(*id, HELD));
        self.tie(relations, measured, &place, &mut one);
        // the groups at each place of the tables; the origin is held whether or not the file
        // names it
        let mut given: HashMap<(usize, u64), usize> = HashMap::from([((0, HELD), 0)]);
        // a projection has points of its own; what the file ties to one stands on the first's
        let mut leads: HashMap<u64, usize> = HashMap::new();
        for (k, _, id) in filled.iter().filter(|f| sourced.contains_key(&f.0)) {
            if let Some(group) = id.map(|id| one.of(id)).filter(|g| *g != HELD) {
                leads.entry(group).or_insert(*k);
            }
        }
        let mut own_points: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        let mut taken = BTreeSet::from([0]);
        let mut fixed: BTreeMap<usize, bool> = BTreeMap::new();
        for (k, slot, id) in filled {
            let table = usize::try_from(self.slot(k, slot).as_u64()?).ok()?;
            let group = id.map_or(HELD, |id| one.of(id));
            let led = sourced.contains_key(&k);
            // no object of the file has such a number
            let key = if led && leads.get(&group) != Some(&k) { u64::MAX - k as u64 } else { group };
            let own = self.given(&mut given, &mut taken, table, key)?;
            *self.slot(k, slot) = json!(own);
            *fixed.entry(own).or_default() |= group == HELD || led;
            if led {
                own_points.entry(k).or_default().insert(own);
            }
            if let Some(id) = id.filter(|_| key == group || group == HELD) {
                self.at.insert(id, own);
            }
        }
        for id in place.keys().filter(|id| !lone.contains(id)).chain(&lone) {
            if self.at.contains_key(id) {
                continue;
            }
            let (at, _) = place[id];
            let group = one.of(*id);
            let own = match self.places.iter().position(|p| off(*p, at) <= ONE) {
                Some(table) => self.given(&mut given, &mut taken, table, group)?,
                None => {
                    let own = self.one_more(at)?;
                    given.insert((own, group), own);
                    taken.insert(own);
                    own
                }
            };
            *fixed.entry(own).or_default() |= group == HELD;
            self.at.insert(*id, own);
        }
        for (k, source) in sourced {
            self.taken.push(Taken { curve: Some(k), points: own_points.remove(&k).into_iter().flatten().collect(), from: source.clone() });
        }
        for (id, source) in corners {
            let (own, group) = (self.at[&id], one.of(id));
            fixed.insert(own, true);
            // one that stands on a projected curve, or on what the file fixes, needs no other source
            if own != 0 && group != HELD && !self.taken.iter().any(|t| t.points.contains(&own)) {
                self.taken.push(Taken { curve: None, points: vec![own], from: source.clone() });
            }
        }
        for (k, fixed) in fixed {
            if k > 0 {
                self.sketch["points"][k]["fixed"] = json!(fixed);
            }
        }
        Some(())
    }

    /// The table's point for the group `group` at the place of the point `table`: that one for
    /// the first group there, one more for each other.
    fn given(&mut self, given: &mut HashMap<(usize, u64), usize>, taken: &mut BTreeSet<usize>, table: usize, group: u64) -> Option<usize> {
        if let Some(own) = given.get(&(table, group)) {
            return Some(*own);
        }
        let own = if taken.insert(table) { table } else { self.one_more(self.places[table])? };
        given.insert((table, group), own);
        Some(own)
    }

    fn one_more(&mut self, at: V2) -> Option<usize> {
        let points = self.sketch["points"].as_array_mut()?;
        points.push(json!({ "id": format!("p{}", points.len()), "pos": [num(at[0]), num(at[1])], "fixed": false }));
        self.places.push(at);
        Some(self.places.len() - 1)
    }

    /// The file's point at the centre of its curve `curve`.
    fn centre_of(&self, curve: u64, place: &BTreeMap<u64, (V2, bool)>) -> Option<u64> {
        let c = self.centre(*self.index.get(&curve)?)?;
        self.named(curve).into_iter().find(|p| place.get(p).is_some_and(|p| off(p.0, c) <= ONE))
    }

    /// Ties the points the relations make one.
    fn tie(&self, relations: &[Relation], measured: &[&Dimension], place: &BTreeMap<u64, (V2, bool)>, one: &mut Groups) {
        let at = |id: u64| place.get(&id).map(|p| p.0);
        let centre = |id: u64| self.centre_of(id, place);
        let near = |a: u64, b: u64| at(a).zip(at(b)).is_some_and(|(a, b)| off(a, b) <= ONE);
        let mut tie = |a: Option<u64>, b: Option<u64>| {
            if let (Some(a), Some(b)) = (a, b) {
                if near(a, b) {
                    one.tie(a, b);
                }
            }
        };
        // two circles a distance apart are about one centre
        for d in measured.iter().filter(|d| d.kind == RINGS && !d.driven) {
            if let [a, b] = d.of[..] {
                tie(centre(a), centre(b));
            }
        }
        let mut on: BTreeSet<(u64, u64)> = BTreeSet::new();
        for r in relations {
            match r {
                Relation::Constraint(c) => match (c.kind, &c.of[..]) {
                    (COINCIDENT, &[a, b]) => {
                        tie(Some(a), Some(b));
                        on.extend([(a, b), (b, a)]);
                    }
                    (CONCENTRIC, &[a, b]) => tie(centre(a), centre(b)),
                    _ => {}
                },
                Relation::Offset(of) => of.chunks_exact(2).for_each(|p| tie(centre(p[0]), centre(p[1]))),
                _ => {}
            }
        }
        // a point on the axis is its own mirror image
        for r in relations {
            if let Relation::Constraint(Constraint { kind: SYMMETRIC, of }) = r {
                if let [a, b, axis] = of[..] {
                    let ends = self.design.refs_of(axis, POINT);
                    let is_on = |p: u64| on.contains(&(p, axis)) || ends.iter().any(|e| one.of(*e) == one.of(p));
                    if near(a, b) && (is_on(a) || is_on(b)) {
                        one.tie(a, b);
                    }
                }
            }
        }
    }

    /// The table's point of the file's point `id`.
    fn point(&self, id: u64) -> Option<usize> {
        self.at.get(&id).copied()
    }

    fn is(&self, curve: usize, kinds: &[&str]) -> bool {
        kinds.iter().any(|t| self.sketch["curves"][curve]["type"] == *t)
    }

    fn line(&self, id: u64) -> Option<usize> {
        self.index.get(&id).copied().filter(|&k| self.is(k, &["line"]))
    }

    /// A whole circle or an arc.
    fn round(&self, id: u64) -> Option<usize> {
        self.index.get(&id).copied().filter(|&k| self.is(k, &["circle", "arc"]))
    }

    fn ellipse(&self, id: u64) -> Option<usize> {
        self.index.get(&id).copied().filter(|&k| self.is(k, &["ellipse"]))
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

    /// How far to the left of the straight line `line` runs along `p` is.
    fn left(&self, p: V2, line: usize) -> Option<f64> {
        let (w, a) = (self.way(line)?, self.ends(line)?[0]);
        Some(turn(w, [p[0] - a[0], p[1] - a[1]]))
    }

    /// How far `p` is from the straight line `line` runs along.
    fn beside(&self, p: V2, line: usize) -> Option<f64> {
        self.left(p, line).map(f64::abs)
    }

    fn radius(&self, round: usize) -> Option<f64> {
        match self.curves.get(round)?.piece {
            Piece::Arc { r, .. } => Some(r),
            _ => None,
        }
    }

    fn centre(&self, round: usize) -> Option<V2> {
        Some(self.places[self.end(round, "c")?])
    }

    /// The half-axes of an ellipse: the end of the longer one from the centre, its length and
    /// the length of the other.
    fn axes(&self, ellipse: usize) -> Option<(V2, f64, f64)> {
        let (c, m) = (self.centre(ellipse)?, self.places[self.end(ellipse, "m")?]);
        Some(([m[0] - c[0], m[1] - c[1]], off(c, m), self.sketch["curves"][ellipse]["r"].as_f64()?))
    }

    fn fixed_point(&self, k: usize) -> bool {
        self.sketch["points"][k]["fixed"] != false
    }

    fn fixed_curve(&self, k: usize) -> bool {
        let held = |key| self.end(k, key).is_some_and(|p| self.fixed_point(p));
        match self.is(k, &["circle", "ellipse"]) {
            true => held("c") && self.sketch["curves"][k]["fixed"] == true,
            false => held("a") && held("b"),
        }
    }

    /// Adds the constraint, with its parameter; its id.
    fn add(&mut self, mut one: Value, param: Option<u64>) -> Option<String> {
        let id = format!("k{}", self.sketch["constraints"].as_array()?.len() + 1);
        one["id"] = json!(id);
        if let Some(name) = param.and_then(|i| self.named_param(i)) {
            one["param"] = json!(name);
        }
        self.sketch["constraints"].as_array_mut()?.push(one);
        Some(id)
    }

    /// The name of the parameter of `item`, which the sketch follows from now on.
    fn named_param(&mut self, item: u64) -> Option<String> {
        let name = self.params.get(&item)?.name.clone();
        self.items.push(item);
        Some(name)
    }

    /// One more construction curve, behind the file's.
    fn draw(&mut self, mut one: Value, letter: &str) -> Option<usize> {
        let curves = self.sketch["curves"].as_array_mut()?;
        let n = curves.iter().filter(|c| c["type"] == one["type"]).count() + 1;
        one["id"] = json!(format!("{letter}{n}"));
        one["construction"] = json!(true);
        curves.push(one);
        Some(curves.len() - 1)
    }

    /// Draws the axis lines of the ellipses, as SolidCraft's own ellipse has them: the file's
    /// relations name them and their ends. What an ellipse without them that are read is: its
    /// object.
    fn axis_lines(&mut self) -> Vec<u64> {
        let whole: Vec<(usize, u64)> = self.curves.iter().enumerate().filter(|(_, c)| c.ellipse.is_some()).map(|(k, c)| (k, c.object)).collect();
        whole.into_iter().filter(|(k, id)| self.axis_lines_of(*k, *id).is_none()).map(|e| e.1).collect()
    }

    fn axis_lines_of(&mut self, ellipse: usize, id: u64) -> Option<()> {
        let axes = self.design.refs_of(id, ELLIPSE_AXIS);
        let (c, m) = (self.end(ellipse, "c")?, self.end(ellipse, "m")?);
        let mut ends = Vec::new();
        for axis in &axes {
            // a line's end stands in front of its start
            let [b, a] = self.design.refs_of(*axis, POINT)[..] else { return None };
            ends.push((*axis, self.point(a)?, self.point(b)?));
        }
        let [one, two] = ends[..] else { return None };
        let (major, minor) = if one.1 == m || one.2 == m { (one, two) } else { (two, one) };
        if major.1 != m && major.2 != m {
            return None;
        }
        let ([x, y], long, short) = self.axes(ellipse)?;
        let centre = self.places[c];
        let from = |k: usize| [self.places[k][0] - centre[0], self.places[k][1] - centre[1]];
        let opposite = |l: (u64, usize, usize)| off(from(l.1), [-from(l.2)[0], -from(l.2)[1]]) <= OFF;
        let end = from(minor.1);
        if !opposite(major) || !opposite(minor) || (end[0].hypot(end[1]) - short).abs() > OFF || (along(end, [x, y]) / long).abs() > OFF {
            return None;
        }
        let mut lines = Vec::new();
        for (axis, a, b) in [major, minor] {
            let k = self.draw(json!({ "type": "line", "a": a, "b": b }), "l")?;
            self.index.insert(axis, k);
            lines.push(k);
        }
        if !self.fixed_curve(ellipse) {
            self.add(json!({ "type": "midpoint", "p": c, "l": lines[0] }), None);
            self.add(json!({ "type": "midpoint", "p": c, "l": lines[1] }), None);
            self.add(json!({ "type": "perpendicular", "a": lines[1], "b": lines[0] }), None);
            self.add(json!({ "type": "point_on_curve", "p": minor.2, "c": ellipse }), None);
        }
        Some(())
    }

    /// Adds the relation; what of it is not carried over.
    fn relate(&mut self, r: &Relation) -> Result<(), &'static str> {
        match r {
            Relation::Constraint(c) => self.constrain(c).ok_or(match c.kind {
                POLYGON => "a polygon",
                SYMMETRIC => "a symmetry",
                TANGENT => "a tangent constraint",
                _ => "a constraint",
            }),
            // its dimension draws it
            Relation::Offset(of) => {
                self.offsets.push((of.clone(), false));
                Ok(())
            }
            Relation::ControlPolygon => Ok(()),
            Relation::Rectangular { along, extent, curves } => self.rectangular(along, *extent, curves).ok_or("a rectangular pattern"),
            Relation::Circular { angle, count, items, centre, curves } => self.circular(*angle, *count, *items, *centre, curves).ok_or("a circular pattern"),
            Relation::Unread(what, _) => Err(what),
        }
    }

    /// Adds the constraint; None: it is not read, or the file's places do not hold it.
    fn constrain(&mut self, c: &Constraint) -> Option<()> {
        let holds = |yes: bool| yes.then_some(());
        let one = match (c.kind, &c.of[..]) {
            (COINCIDENT, &[a, b]) => {
                let (id, p, on) = match (self.index.get(&a), self.index.get(&b)) {
                    // one point of the tables already
                    (None, None) => return holds(self.point(a)? == self.point(b)?),
                    (None, Some(&k)) => (b, self.point(a)?, k),
                    (Some(&k), None) => (a, self.point(b)?, k),
                    _ => return None,
                };
                if ["a", "b"].iter().any(|key| self.end(on, key) == Some(p)) {
                    return Some(());
                }
                // an end of an ellipse's axis is on it already
                if self.ellipse(id).is_some() && self.design.refs_of(id, ELLIPSE_AXIS).iter().any(|l| self.design.refs_of(*l, POINT).iter().any(|e| self.point(*e) == Some(p))) {
                    return Some(());
                }
                self.lies_on(p, on)?;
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
            // a line square to a circle runs through its centre
            (PERPENDICULAR, &[a, b]) if self.round(a).is_some() || self.round(b).is_some() => {
                let (l, r) = if self.round(a).is_some() { (self.line(b)?, self.round(a)?) } else { (self.line(a)?, self.round(b)?) };
                let p = self.end(r, "c")?;
                holds(self.beside(self.places[p], l)? <= OFF)?;
                if self.end(l, "a") == Some(p) || self.end(l, "b") == Some(p) || self.fixed_point(p) && self.fixed_curve(l) {
                    return Some(());
                }
                json!({ "type": "point_on_curve", "p": p, "c": l })
            }
            (COLLINEAR | PARALLEL | PERPENDICULAR, &[a, b]) => {
                let (a, b) = (self.line(a)?, self.line(b)?);
                let (u, v) = (self.way(a)?, self.way(b)?);
                let away = if c.kind == PERPENDICULAR { along(u, v) } else { turn(u, v) };
                holds(away.abs() <= TURNED)?;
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
                let round = |id| self.round(id).or(self.ellipse(id));
                let (a, b) = (round(a)?, round(b)?);
                return holds(self.end(a, "c") == self.end(b, "c"));
            }
            (TANGENT, &[a, b]) if self.ellipse(a).is_some() || self.ellipse(b).is_some() => {
                let (l, e) = if self.ellipse(b).is_some() { (self.line(a)?, self.ellipse(b)?) } else { (self.line(b)?, self.ellipse(a)?) };
                let ([x, y], long, short) = self.axes(e)?;
                let (w, m) = (self.way(l)?, [x / long, y / long]);
                let reach = (long * turn(w, m)).hypot(short * along(w, m));
                holds((self.beside(self.centre(e)?, l)? - reach).abs() <= OFF)?;
                if self.fixed_curve(l) && self.fixed_curve(e) {
                    return Some(());
                }
                json!({ "type": "tangent", "a": l, "b": e })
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
                let p = self.point(p)?;
                let (l, middle) = match self.line(l) {
                    Some(l) => {
                        let [s, t] = self.ends(l)?;
                        (l, [(s[0] + t[0]) / 2.0, (s[1] + t[1]) / 2.0])
                    }
                    None => {
                        let l = self.round(l).filter(|&l| self.is(l, &["arc"]))?;
                        (l, self.curves[l].piece.at(0.5))
                    }
                };
                holds(off(self.places[p], middle) <= OFF)?;
                if self.fixed_point(p) && self.fixed_curve(l) {
                    return Some(());
                }
                json!({ "type": "midpoint", "p": p, "l": l })
            }
            (SYMMETRIC, &[a, b, l]) => {
                let l = self.line(l)?;
                return match (self.line(a), self.line(b), self.round(a), self.round(b)) {
                    (Some(a), Some(b), ..) => {
                        // the lines alone, not their ends
                        let (u, v, w) = (self.way(a)?, self.way(b)?, self.way(l)?);
                        let t = along(u, w);
                        holds(turn([2.0 * t * w[0] - u[0], 2.0 * t * w[1] - u[1]], v).abs() <= TURNED)?;
                        let (p, foot) = (self.ends(a)?[0], self.ends(l)?[0]);
                        let t = along([p[0] - foot[0], p[1] - foot[1]], w);
                        let image = [2.0 * (foot[0] + t * w[0]) - p[0], 2.0 * (foot[1] + t * w[1]) - p[1]];
                        holds(self.beside(image, b)? <= OFF)?;
                        if ![a, b, l].iter().all(|k| self.fixed_curve(*k)) {
                            self.add(json!({ "type": "symmetric_lines", "a": a, "b": b, "l": l }), None);
                        }
                        Some(())
                    }
                    (_, _, Some(a), Some(b)) => {
                        holds((self.radius(a)? - self.radius(b)?).abs() <= OFF)?;
                        self.mirrored(self.end(a, "c")?, self.end(b, "c")?, l)?;
                        if !self.fixed_curve(a) || !self.fixed_curve(b) {
                            self.add(json!({ "type": "equal", "a": a, "b": b }), None);
                        }
                        Some(())
                    }
                    _ => self.mirrored(self.point(a)?, self.point(b)?, l),
                };
            }
            (POLYGON, [corners @ .., centre]) if corners.len() > 2 => return self.polygon(corners, *centre),
            _ => return None,
        };
        self.add(one, None);
        Some(())
    }

    /// Whether the point `p` lies on the curve `on`.
    fn lies_on(&self, p: usize, on: usize) -> Option<()> {
        let p = self.places[p];
        let away = if self.is(on, &["ellipse"]) {
            let ([x, y], long, short) = self.axes(on)?;
            let (c, m) = (self.centre(on)?, [x / long, y / long]);
            let d = [p[0] - c[0], p[1] - c[1]];
            ((along(d, m) / long).hypot(turn(m, d) / short) - 1.0).abs() * short
        } else if self.is(on, &["circle", "arc"]) {
            (off(p, self.centre(on)?) - self.radius(on)?).abs()
        } else {
            self.beside(p, on).filter(|_| self.is(on, &["line"]))?
        };
        (away <= OFF).then_some(())
    }

    /// Two points mirrored about the line `l`.
    fn mirrored(&mut self, p: usize, q: usize, l: usize) -> Option<()> {
        let (s, t, w) = (self.places[p], self.places[q], self.way(l)?);
        let square = along([t[0] - s[0], t[1] - s[1]], w).abs() <= OFF;
        if !square || self.beside([(s[0] + t[0]) / 2.0, (s[1] + t[1]) / 2.0], l)? > OFF {
            return None;
        }
        if p != q && !(self.fixed_point(p) && self.fixed_point(q) && self.fixed_curve(l)) {
            self.add(json!({ "type": "symmetric", "p": p, "q": q, "l": l }), None);
        }
        Some(())
    }

    /// A regular polygon: sides of one length with their corners on a circle.
    fn polygon(&mut self, corners: &[u64], centre: u64) -> Option<()> {
        let at: Vec<usize> = corners.iter().map(|p| self.point(*p)).collect::<Option<_>>()?;
        let c = self.point(centre)?;
        let n = at.len();
        let r = off(self.places[at[0]], self.places[c]);
        let side = 2.0 * r * (PI / n as f64).sin();
        let mut sides = Vec::new();
        for k in 0..n {
            let (p, q) = (at[k], at[(k + 1) % n]);
            if (off(self.places[p], self.places[c]) - r).abs() > OFF || (off(self.places[p], self.places[q]) - side).abs() > OFF {
                return None;
            }
            let joins = |l: &usize| self.is(*l, &["line"]) && [(p, q), (q, p)].contains(&(self.end(*l, "a").unwrap_or(usize::MAX), self.end(*l, "b").unwrap_or(usize::MAX)));
            sides.push((0..self.curves.len()).find(joins)?);
        }
        if at.iter().all(|p| self.fixed_point(*p)) {
            return Some(());
        }
        let circle = self.draw(json!({ "type": "circle", "c": c, "r": num(r) }), "c")?;
        for k in 1..n {
            self.add(json!({ "type": "equal", "a": sides[k - 1], "b": sides[k] }), None);
        }
        for p in at {
            self.add(json!({ "type": "point_on_curve", "p": p, "c": circle }), None);
        }
        Some(())
    }

    /// The offset whose first curve is `named` and whose distance is `size`, signed as the
    /// file has it, with its dimension; else the only one of that distance with it among the
    /// curves it is of.
    fn offset(&mut self, named: u64, size: f64, item: u64) -> Option<()> {
        let fits = |to: &Self, n: usize| {
            let (of, written) = &to.offsets[n];
            let chain = to.offset_chain(of).filter(|_| !written && of.iter().step_by(2).any(|c| *c == named))?;
            ((chain.2.abs() - size.abs()).abs() <= OFF).then_some((n, chain))
        };
        let mut all: Vec<_> = (0..self.offsets.len()).filter_map(|n| fits(self, n)).collect();
        let first = all.iter().position(|(n, _)| self.offsets[*n].0.first() == Some(&named));
        let one = first.or((all.len() == 1).then_some(0)).map(|k| all.swap_remove(k));
        if let Some((n, (sources, outputs, distance, closed))) = one {
            self.offsets[n].1 = true;
            for (k, (source, _)) in sources.iter().enumerate() {
                let out = outputs[k];
                for key in ["a", "b"] {
                    if let Some(p) = self.end(out, key) {
                        // SolidCraft puts them where the offset has them
                        self.sketch["points"][p]["fixed"] = json!(true);
                    }
                }
                if self.is(*source, &["line"]) {
                    // run as its source
                    if along(self.way(*source)?, self.way(out)?) < 0.0 {
                        let (a, b) = (self.end(out, "a")?, self.end(out, "b")?);
                        self.sketch["curves"][out]["a"] = json!(b);
                        self.sketch["curves"][out]["b"] = json!(a);
                    }
                    self.add(json!({ "type": "parallel", "a": source, "b": out }), None);
                }
            }
            let id = |to: &Self, k: usize| to.sketch["curves"][k]["id"].clone();
            let from: Vec<Value> = sources.iter().map(|(k, forward)| json!([id(self, *k), forward])).collect();
            let made: Vec<Value> = outputs.iter().map(|k| id(self, *k)).collect();
            // to the left of the chain as it runs, or with `reverse` to the right
            let reverse = (distance > 0.0) != (size > 0.0);
            self.add(json!({ "type": "offset_distance", "output": made[0], "value": num(size), "reverse": reverse }), Some(item));
            let one = json!({ "sources": from, "outputs": made, "distance": num(distance), "closed": closed });
            match self.sketch["offsets"].as_array_mut() {
                Some(all) => all.push(one),
                None => self.sketch["offsets"] = json!([one]),
            }
            return Some(());
        }
        None
    }

    /// The curves an offset is of, in the order of their chain, each with whether the chain
    /// runs along it from its `a` to its `b`; what stands for each; how far to the left; whether
    /// the chain is closed.
    #[allow(clippy::type_complexity)]
    fn offset_chain(&self, of: &[u64]) -> Option<(Vec<(usize, bool)>, Vec<usize>, f64, bool)> {
        let pairs: Vec<(usize, usize)> = of.chunks(2).map(|p| Some((*self.index.get(p.first()?)?, *self.index.get(p.get(1)?)?))).collect::<Option<_>>()?;
        let same = |k: &(usize, usize)| self.is(k.0, &["line", "arc", "circle"]) && self.sketch["curves"][k.0]["type"] == self.sketch["curves"][k.1]["type"];
        if pairs.is_empty() || !pairs.iter().all(same) {
            return None;
        }
        let (order, closed) = if let [(source, _)] = pairs[..] {
            (vec![(0, true)], self.is(source, &["circle"]))
        } else {
            let ends: Vec<[V2; 2]> = pairs.iter().map(|p| self.ends(p.0)).collect::<Option<_>>()?;
            let near = |a: V2, b: V2| off(a, b) <= ONE;
            let shared = |k: usize, e: usize| ends.iter().enumerate().any(|(n, o)| n != k && (near(o[0], ends[k][e]) || near(o[1], ends[k][e])));
            // from an open end, or from the first curve on
            let open = (0..ends.len()).find_map(|k| [0, 1].into_iter().find(|e| !shared(k, *e)).map(|e| (k, e == 0)));
            let mut order = vec![open.unwrap_or((0, true))];
            while order.len() < ends.len() {
                let (last, forward) = order[order.len() - 1];
                let here = ends[last][usize::from(forward)];
                let next = (0..ends.len()).filter(|k| order.iter().all(|o| o.0 != *k)).find_map(|k| [0, 1].into_iter().find(|e| near(ends[k][*e], here)).map(|e| (k, e == 0)))?;
                order.push(next);
            }
            (order, open.is_none())
        };
        let mut apart: Option<f64> = None;
        let mut out = (Vec::new(), Vec::new());
        for (k, forward) in order {
            let (source, made) = pairs[k];
            let to_left = if self.is(source, &["line"]) {
                let [a, b] = self.ends(made)?;
                let (one, two) = (self.left(a, source)?, self.left(b, source)?);
                (one - two).abs().le(&OFF).then_some(one)?
            } else {
                (self.end(source, "c") == self.end(made, "c")).then_some(self.radius(source)? - self.radius(made)?)?
            };
            let to_left = if forward { to_left } else { -to_left };
            if *apart.get_or_insert(to_left) - to_left > OFF || to_left - apart? > OFF {
                return None;
            }
            out.0.push((source, forward));
            out.1.push(made);
        }
        let distance = apart.filter(|d| d.abs() > OFF)?;
        Some((out.0, out.1, distance, closed))
    }

    /// The points of a curve a pattern copies, by their keys.
    fn copied(&self, curve: usize) -> Vec<(&'static str, usize)> {
        ["c", "a", "b"].into_iter().filter_map(|key| Some((key, self.end(curve, key)?))).collect()
    }

    /// The curves of a pattern by instance, the first the ones it copies.
    fn instances(&self, curves: &[u64], count: usize) -> Option<Vec<Vec<usize>>> {
        let all: Vec<usize> = curves.iter().map(|c| self.index.get(c).copied().filter(|&k| self.is(k, &["line", "arc", "circle"]))).collect::<Option<_>>()?;
        (count > 0 && count <= 500 && !all.is_empty() && all.len() % count == 0).then(|| all.chunks(all.len() / count).map(<[usize]>::to_vec).collect())
    }

    /// Writes the instances of a pattern, each its index, its curves and the numbers of its
    /// points' constraint; `kind` and the rest in `with`.
    fn pattern(&mut self, held: &[usize], made: Vec<([usize; 2], Vec<usize>, Value)>, mut with: Value) -> Option<()> {
        let id = format!("pat{}", self.sketch["patterns"].as_array().map_or(0, Vec::len) + 1);
        let name = |to: &Self, of: &str, k: usize| to.sketch[of][k]["id"].clone();
        let mut instances = Vec::new();
        for (index, curves, how) in made {
            let (mut points, mut constraints, mut done) = (Vec::new(), Vec::new(), BTreeSet::new());
            for (from, to) in held.iter().zip(&curves) {
                for ((_, p), (_, q)) in self.copied(*from).into_iter().zip(self.copied(*to)) {
                    if done.insert(p) {
                        points.push(json!([name(self, "points", p), name(self, "points", q)]));
                        let mut one = how.clone();
                        (one["type"], one["p"], one["q"]) = (json!("pattern_point"), json!(p), json!(q));
                        constraints.push(self.add(one, None)?);
                    }
                }
                if self.is(*from, &["circle"]) {
                    constraints.push(self.add(json!({ "type": "pattern_radius", "a": from, "b": to }), None)?);
                }
            }
            let curves: Vec<Value> = curves.iter().map(|k| name(self, "curves", *k)).collect();
            instances.push(json!({ "index": index, "curves": curves, "points": points, "constraints": constraints }));
        }
        with["id"] = json!(id);
        with["entities"] = held.iter().map(|k| name(self, "curves", *k)).collect();
        with["instances"] = json!(instances);
        match self.sketch["patterns"].as_array_mut() {
            Some(all) => all.push(with),
            None => self.sketch["patterns"] = json!([with]),
        }
        Some(())
    }

    /// How far each copy stands from what it copies; None: it is not the same, moved.
    fn moved(&self, held: &[usize], copy: &[usize]) -> Option<V2> {
        let mut by: Option<V2> = None;
        for (from, to) in held.iter().zip(copy) {
            let (one, two) = (self.copied(*from), self.copied(*to));
            if one.len() != two.len() || self.is(*from, &["circle"]) && (self.radius(*from)? - self.radius(*to)?).abs() > OFF {
                return None;
            }
            for ((_, p), (_, q)) in one.into_iter().zip(two) {
                let (p, q) = (self.places[p], self.places[q]);
                let d = [q[0] - p[0], q[1] - p[1]];
                if off(*by.get_or_insert(d), d) > OFF {
                    return None;
                }
            }
        }
        by
    }

    fn length(&self, item: u64) -> Option<f64> {
        self.params.get(&item).map(|p| p.value * MM)
    }

    fn rectangular(&mut self, dirs: &[Along; 2], extent: bool, curves: &[u64]) -> Option<()> {
        let [n, m] = [dirs[0].count, dirs[1].count];
        let all = self.instances(curves, n.checked_mul(m)?)?;
        let first = self.line(dirs[0].line?)?;
        let second = match dirs[1].line {
            Some(l) => Some(self.line(l)?),
            None => None,
        };
        let u = self.way(first)?;
        let v = match second {
            Some(l) => self.way(l)?,
            None => [-u[1], u[0]],
        };
        let cross = turn(u, v);
        if cross.abs() < 1e-6 {
            return None;
        }
        // how many steps each copy stands along each direction
        let mut step = [0.0; 2];
        for k in 0..2 {
            let whole = self.length(dirs[k].items[1])?;
            step[k] = if extent && dirs[k].count > 1 { whole / (dirs[k].count - 1) as f64 } else { whole };
        }
        let mut steps: Vec<[i64; 2]> = Vec::new();
        for copy in &all {
            let d = self.moved(&all[0], copy)?;
            let far = [turn(d, v) / cross, turn(u, d) / cross];
            let mut at = [0; 2];
            for k in 0..2 {
                if far[k].abs() <= OFF {
                    continue;
                }
                let times = (far[k] / step[k]).round();
                if !times.is_finite() || times.abs() > 500.0 || dirs[k].count < 2 || (times * step[k] - far[k]).abs() > OFF {
                    return None;
                }
                at[k] = times as i64;
            }
            steps.push(at);
        }
        // to one side, or by turns to both, the first to the far one
        let place = |k: usize, sign: i64, times: i64| -> Option<usize> {
            let t = sign * times;
            let at = if !dirs[k].centred { usize::try_from(t).ok()? } else if t > 0 { 2 * t as usize - 1 } else { 2 * t.unsigned_abs() as usize };
            (at < dirs[k].count).then_some(at)
        };
        let mut signs = [1; 2];
        for k in 0..2 {
            signs[k] = [1, -1].into_iter().find(|s| steps.iter().all(|at| place(k, *s, at[k]).is_some()))?;
        }
        let mut made = Vec::new();
        for (copy, at) in all.iter().zip(&steps) {
            let index = [place(0, signs[0], at[0])?, place(1, signs[1], at[1])?];
            let on = |k: usize, line: usize| json!([line, [num(at[k] as f64 * step[k]), 0.0]]);
            let how = match second {
                Some(l) => json!({ "center": null, "angle": 0.0, "offset": [0.0, 0.0], "directions": [on(0, first), on(1, l)] }),
                None if at[1] == 0 => json!({ "center": null, "angle": 0.0, "offset": [0.0, 0.0], "directions": [on(0, first), null] }),
                None => return None,
            };
            made.push((index, copy.clone(), how));
        }
        made.sort_by_key(|m| m.0);
        if made.windows(2).any(|w| w[0].0 == w[1].0) || made[0].0 != [0, 0] || made[0].1 != all[0] {
            return None;
        }
        made.remove(0);
        let side = |k: usize| if dirs[k].centred { "center" } else { "right" };
        let name = |to: &Self, l: usize| to.sketch["curves"][l]["id"].clone();
        let mut kind = json!({
            "type": "rectangular", "dir": [1.0, 0.0], "dir2": null,
            "direction": name(self, first), "direction2": second.map(|l| name(self, l)),
            "count": n, "spacing": num(step[0]), "count2": m, "spacing2": num(step[1]),
            "alignment": side(0), "alignment2": side(1), "reversed": signs[0] < 0, "reversed2": signs[1] < 0,
        });
        let mut expressions = json!({});
        let id = format!("pat{}", self.sketch["patterns"].as_array().map_or(0, Vec::len) + 1);
        let mut spacings = Vec::new();
        for (k, (row, count, spacing)) in [("row", "count", "spacing"), ("row2", "count2", "spacing2")].into_iter().enumerate() {
            if let Some(name) = self.named_param(dirs[k].items[0]) {
                expressions[count] = json!(name);
            }
            let distance = dirs[k].items[1];
            if extent {
                let name = self.named_param(distance)?;
                kind[row] = json!({ "distance": "count_extent", "extent": name });
            } else if dirs[k].count > 1 {
                let mut one = json!({ "type": "pattern_spacing", "pattern": id, "value": num(step[k]) });
                if k == 1 {
                    one["second"] = json!(true);
                }
                spacings.push((one, distance));
            } else if let Some(name) = self.named_param(distance) {
                expressions[spacing] = json!(name);
            }
        }
        self.pattern(&all[0], made, json!({ "kind": kind, "expressions": expressions }))?;
        for (one, item) in spacings {
            self.add(one, Some(item));
        }
        Some(())
    }

    fn circular(&mut self, angle: f64, count: usize, items: [u64; 2], centre: u64, curves: &[u64]) -> Option<()> {
        let all = self.instances(curves, count)?;
        let c = self.point(centre)?;
        // all the way round the last one stands a step in front of the first
        let whole = (angle.abs() - TAU).abs() <= 1e-9;
        let step = angle / if whole { count } else { count.checked_sub(1).filter(|n| *n > 0)? } as f64;
        let mut made = Vec::new();
        for (k, copy) in all.iter().enumerate().skip(1) {
            let turned = step * k as f64;
            let (sin, cos) = turned.sin_cos();
            for (from, to) in all[0].iter().zip(copy) {
                let (one, two) = (self.copied(*from), self.copied(*to));
                if one.len() != two.len() || self.is(*from, &["circle"]) && (self.radius(*from)? - self.radius(*to)?).abs() > OFF {
                    return None;
                }
                for ((_, p), (_, q)) in one.into_iter().zip(two) {
                    let (p, o) = (self.places[p], self.places[c]);
                    let d = [p[0] - o[0], p[1] - o[1]];
                    if off([o[0] + cos * d[0] - sin * d[1], o[1] + sin * d[0] + cos * d[1]], self.places[q]) > OFF {
                        return None;
                    }
                }
            }
            made.push(([k, 0], copy.clone(), json!({ "center": c, "angle": turned, "offset": [0.0, 0.0], "directions": [null, null] })));
        }
        let kind = json!({ "type": "circular", "center": self.sketch["points"][c]["id"], "count": count, "angle": num(angle.to_degrees()), "alignment": "right", "reversed": false });
        let mut with = json!({ "kind": kind });
        if let Some(name) = self.named_param(items[0]) {
            with["count_expression"] = json!(name);
        }
        if let Some(name) = self.named_param(items[1]) {
            with["expressions"] = json!({ "angle": name });
        }
        self.pattern(&all[0], made, with)
    }

    /// Adds the dimension with its parameter; None as [`Drawing::constrain`]. One that the
    /// file drives by the sketch, or whose ends stay where they are, only measures.
    fn measure(&mut self, d: &Dimension) -> Option<()> {
        let value = self.params.get(&d.item)?.value;
        let size = if d.kind == ANGLE { value } else { value * MM };
        if d.kind == OFFSET {
            return self.offset(*d.of.first()?, size, d.item);
        }
        let (mut one, held) = self.measured(d.kind, &d.of, size)?;
        if d.driven || held {
            one["driven"] = json!(true);
            self.add(one, None);
        } else {
            self.add(one, Some(d.item));
        }
        Some(())
    }

    /// The dimension as SolidCraft says it, and whether all it measures is fixed.
    fn measured(&self, kind: u64, of: &[u64], size: f64) -> Option<(Value, bool)> {
        let holds = |is: f64| ((is - size).abs() <= OFF).then_some(());
        if size < 0.0 || size == 0.0 && ![ACROSS, UP].contains(&kind) {
            return None;
        }
        let point = |p: usize| self.fixed_point(p);
        Some(match (kind, of) {
            (ACROSS | UP, &[a, b]) => {
                let (p, q) = (self.point(a)?, self.point(b)?);
                let along = usize::from(kind == UP);
                holds((self.places[p][along] - self.places[q][along]).abs())?;
                (json!({ "type": if along == 1 { "distance_y" } else { "distance_x" }, "p": p, "q": q, "value": num(size) }), point(p) && point(q))
            }
            (ALIGNED, &[a, b]) => {
                let (line, other) = match (self.line(a), self.line(b)) {
                    (Some(l), Some(m)) => {
                        // two parallel lines: the first by its start
                        if turn(self.way(l)?, self.way(m)?).abs() > TURNED {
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
                        (json!({ "type": "point_line_distance", "p": other, "l": l, "value": num(size) }), point(other) && self.fixed_curve(l))
                    }
                    None => {
                        let q = self.point(b)?;
                        holds(off(self.places[other], self.places[q]))?;
                        (json!({ "type": "distance", "p": other, "q": q, "value": num(size) }), point(other) && point(q))
                    }
                }
            }
            (AXIS_DIAMETER, &[axis, of]) => {
                let l = self.line(axis)?;
                let p = match self.line(of) {
                    Some(m) => {
                        if turn(self.way(l)?, self.way(m)?).abs() > TURNED {
                            return None;
                        }
                        self.end(m, "a")?
                    }
                    None => self.point(of)?,
                };
                holds(2.0 * self.beside(self.places[p], l)?)?;
                (json!({ "type": "linear_diameter", "p": p, "l": l, "value": num(size) }), point(p) && self.fixed_curve(l))
            }
            (DIAMETER | RADIUS, &[a]) => {
                let c = self.round(a)?;
                let (name, times) = if kind == DIAMETER { ("diameter", 2.0) } else { ("radius", 1.0) };
                holds(self.radius(c)? * times)?;
                (json!({ "type": name, "c": c, "value": num(size) }), self.fixed_curve(c))
            }
            (MAJOR | MINOR, &[a]) => {
                let e = self.ellipse(a)?;
                let (_, long, short) = self.axes(e)?;
                let is = |r: f64| (r - size).abs() <= OFF;
                // the file's first half-axis may be the shorter one by now
                let major = if kind == MAJOR { is(long) } else { is(long) && !is(short) };
                let one = if major {
                    json!({ "type": "distance", "p": self.end(e, "c")?, "q": self.end(e, "m")?, "value": num(size) })
                } else {
                    holds(short)?;
                    json!({ "type": "radius", "c": e, "value": num(size) })
                };
                (one, self.fixed_curve(e))
            }
            (RINGS, &[a, b]) => {
                let (a, b) = (self.round(a)?, self.round(b)?);
                let (r, s) = (self.radius(a)?, self.radius(b)?);
                holds((r - s).abs())?;
                if self.end(a, "c") != self.end(b, "c") {
                    return None;
                }
                let (inner, outer) = if r < s { (a, b) } else { (b, a) };
                (json!({ "type": "circle_circle_distance", "a": inner, "b": outer, "value": num(size), "circles": "nested" }), self.fixed_curve(a) && self.fixed_curve(b))
            }
            (TO_EDGE, &[a, b]) => {
                let (a, b) = if self.round(b).is_some() { (a, b) } else { (b, a) };
                let c = self.round(b)?;
                let (centre, r) = (self.centre(c)?, self.radius(c)?);
                let is = |v: f64| (v - size).abs() <= OFF;
                if let Some(o) = self.round(a) {
                    let (apart, s) = (off(self.centre(o)?, centre), self.radius(o)?);
                    let how = [(apart - s - r, "apart"), (apart + s + r, "overall"), (apart + s - r, "far_a"), (apart - s + r, "far_b")].into_iter().find(|w| is(w.0))?.1;
                    let mut one = json!({ "type": "circle_circle_distance", "a": o, "b": c, "value": num(size) });
                    if how != "apart" {
                        one["circles"] = json!(how);
                    }
                    return Some((one, self.fixed_curve(o) && self.fixed_curve(c)));
                }
                let (apart, mut one, held) = match self.line(a) {
                    Some(l) => (self.beside(centre, l)?, json!({ "type": "line_circle_distance", "l": l, "c": c }), self.fixed_curve(l)),
                    None => {
                        let p = self.point(a)?;
                        (off(self.places[p], centre), json!({ "type": "point_circle_distance", "p": p, "c": c }), point(p))
                    }
                };
                one["value"] = json!(num(size));
                if is(apart + r) {
                    one["far"] = json!(true);
                } else {
                    holds(apart - r)?;
                }
                (one, held && self.fixed_curve(c))
            }
            (ANGLE, &[a, b]) => {
                let (a, b) = (self.line(a)?, self.line(b)?);
                let (u, v) = (self.way(a)?, self.way(b)?);
                let between = turn(u, v).atan2(along(u, v));
                // counter-clockwise from line a to line b, or to b reversed with `flip`
                let ways = [(a, b, false, between), (a, b, true, between - PI), (b, a, false, -between), (b, a, true, -between - PI)];
                let is = |w: &(usize, usize, bool, f64)| ((w.3 - size + PI).rem_euclid(TAU) - PI).abs() <= TURNED;
                let (a, b, flip, _) = ways.into_iter().find(is)?;
                let mut one = json!({ "type": "angle", "a": a, "b": b, "value": size });
                if flip {
                    one["flip"] = json!(true);
                }
                (one, self.fixed_curve(a) && self.fixed_curve(b))
            }
            _ => return None,
        })
    }

    /// The curves and points of the sketch among `ids`, those the entities there stand on too.
    fn entities(&self, ids: &[u64]) -> Vec<u64> {
        let mut out = Vec::new();
        for id in ids {
            let group = self.design.group(*id);
            if group == POINT || self.index.contains_key(id) && !HELPER_LINES.contains(&group) {
                out.push(*id);
            } else if HELPER_LINES.contains(&group) {
                out.extend(self.design.refs_of(*id, POINT));
                out.extend(self.curves.iter().map(|c| c.object).filter(|c| self.design.refs(*id).contains(c)));
            }
        }
        out
    }
}

/// Has the features `out`, the first with the id `first`, name their profiles by the curves the
/// sketches keep for them.
pub(super) fn write_profiles(out: &mut [Value], first: u64) {
    fn name(v: &mut Value, kept: &HashMap<u64, Value>) {
        let of = v.get("sketch").and_then(Value::as_u64).and_then(|s| kept.get(&s));
        if let Some(curves) = of.filter(|_| v["profiles"]["type"] == "points").and_then(|s| by_curves(s, &v["profiles"]["points"])) {
            v["profiles"] = curves;
        }
        match v {
            Value::Object(o) => o.values_mut().for_each(|v| name(v, kept)),
            Value::Array(a) => a.iter_mut().for_each(|v| name(v, kept)),
            _ => {}
        }
    }
    let mut kept = HashMap::new();
    for (k, f) in out.iter_mut().enumerate() {
        if let Some(follows) = f.get_mut("sketch").and_then(Value::as_object_mut).and_then(|s| s.remove(FOLLOWS)) {
            kept.insert(first + k as u64, json!({ FOLLOWS: follows }));
        }
    }
    if !kept.is_empty() {
        out.iter_mut().filter(|f| f["type"] != "sketch").for_each(|f| name(f, &kept));
    }
}

/// How the features of `written` other than itself use the sketch with the id `id`: the points of
/// each profile, and whether nothing else names it.
pub(super) fn uses(written: &[Value], id: u64) -> (Vec<Vec<V2>>, bool) {
    fn look(v: &Value, id: u64, picks: &mut Vec<Vec<V2>>, alone: &mut bool) {
        match v {
            Value::Object(o) => {
                let points = &v["profiles"]["points"];
                let picked = v["sketch"] == id && v["profiles"]["type"] == "points" && v["thin"].is_null();
                if picked {
                    let of = |p: &Value| Some([p[0].as_f64()?, p[1].as_f64()?]);
                    picks.push(points.as_array().into_iter().flatten().filter_map(of).collect());
                }
                o.iter().filter(|(key, _)| !(picked && *key == "sketch")).for_each(|(_, v)| look(v, id, picks, alone));
            }
            Value::Array(a) => a.iter().for_each(|v| look(v, id, picks, alone)),
            v => *alone &= *v != id,
        }
    }
    let (mut picks, mut alone) = (Vec::new(), true);
    written.iter().filter(|f| f["id"] != id).for_each(|f| look(f, id, &mut picks, &mut alone));
    (picks, alone)
}

/// The sketch `plain`, which [`tables`] wrote of `curves`, with the dimensions and relations
/// of the file's sketch `object`. What a relation that is not read names, or one the file's
/// places do not hold, stays fixed. None: nothing of it could follow anything.
/// `around` says where it stands; without it every projection stays fixed.
pub(super) fn dimensioned(design: &Design, object: u64, curves: &[Curve], plain: &Value, params: &HashMap<u64, &Parameter>, around: Option<&Around>) -> Option<Dimensioned> {
    let numbers = holes::marked(design, object);
    if design.version != 8 || curves.len() > MOST || curves.is_empty() && numbers.is_empty() {
        return None;
    }
    // the number and the object of each point a hole or a construction point is put on
    let own = |p: &u64| design.refs_of(*p, SKETCH).contains(&object);
    let marks: Vec<(u64, u64)> = match numbers.is_empty() {
        true => Vec::new(),
        false => design.of(POINT).into_iter().filter(own).filter_map(|p| Some((attribute(design.bytes(p), b"pt_tag").filter(|n| numbers.contains(n))?, p))).collect(),
    };
    let [relations, dimensions] = listed_in(design, object)?;
    let relations: Vec<Relation> = relations.into_iter().map(|id| relation(design, id)).collect();
    let dimensions: Vec<(u64, Option<Dimension>)> = dimensions.into_iter().map(|id| (id, dimension(design, id))).collect();
    let measured: Vec<&Dimension> = dimensions.iter().filter_map(|d| d.1.as_ref()).collect();
    let sources = around.map(|a| projections(design, a)).unwrap_or_default();
    let mut held: BTreeSet<u64> = BTreeSet::new();
    // what is not read is known after the first time
    for _ in 0..4 {
        let mut to = Drawing::new(design, curves, plain, params, &relations, &measured, &held, &sources, &marks)?;
        let mut unread: BTreeMap<&'static str, Vec<u64>> = BTreeMap::new();
        for ellipse in to.axis_lines() {
            unread.entry("an ellipse without its axes").or_default().push(ellipse);
        }
        for r in &relations {
            if let Err(what) = to.relate(r) {
                unread.entry(what).or_default().extend(match r {
                    Relation::Constraint(c) => c.of.clone(),
                    Relation::Rectangular { curves, .. } | Relation::Circular { curves, .. } => curves.clone(),
                    Relation::Unread(_, of) => of.clone(),
                    Relation::Offset(_) | Relation::ControlPolygon => Vec::new(),
                });
            }
        }
        for (id, d) in &dimensions {
            // one that only measures holds nothing
            let read = match d {
                Some(d) => to.measure(d).is_some() || d.driven,
                None => false,
            };
            if !read {
                unread.entry("a dimension").or_default().extend(d.as_ref().map_or_else(|| design.refs(*id), |d| d.of.clone()));
            }
        }
        for (of, _) in to.offsets.iter().filter(|o| !o.1) {
            unread.entry("an offset").or_default().extend(of);
        }
        for kind in &to.stiff {
            unread.entry(*kind).or_default();
        }
        let more: BTreeSet<u64> = unread.values().flat_map(|ids| to.entities(ids)).filter(|id| !held.contains(id)).collect();
        if more.is_empty() {
            let regions = Followed::of(curves, plain);
            let free = |p: &Value| p["fixed"] == false;
            let moves = to.sketch["points"].as_array()?.iter().any(free) || !to.items.is_empty() || !to.taken.is_empty();
            let place = |k: usize| Some((to.sketch["points"][k]["id"].as_str()?.to_string(), to.places[k]));
            let marks = marks.iter().filter_map(|(n, p)| to.at.get(p).and_then(|k| place(*k)).map(|(id, at)| (*n, id, at))).collect();
            return moves.then(|| Dimensioned { marks, sketch: to.sketch, items: to.items, unread: unread.into_keys().collect(), regions, taken: to.taken });
        }
        held.extend(more);
    }
    None
}

/// Changes every text of the sketch's patterns that is an expression, a name of a parameter.
pub(super) fn pattern_expressions(sketch: &mut Value, change: &mut dyn FnMut(&str) -> String) {
    let mut change = |text: Option<&mut Value>| {
        if let Some(text) = text.filter(|t| t.is_string()) {
            *text = json!(change(text.as_str().unwrap_or_default()));
        }
    };
    let Some(all) = sketch.get_mut("patterns").and_then(Value::as_array_mut) else { return };
    for p in all {
        change(p.get_mut("count_expression"));
        p.get_mut("expressions").and_then(Value::as_object_mut).into_iter().flatten().for_each(|(_, e)| change(Some(e)));
        for row in ["row", "row2"] {
            change(p.get_mut("kind").and_then(|k| k.get_mut(row)).and_then(|r| r.get_mut("extent")));
        }
    }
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

    /// The constraints written, without their ids, and what of the sketch is not read.
    fn written(file: &str) -> Vec<(String, Option<(Vec<Value>, Vec<&'static str>)>)> {
        sketches(file, |design, s, curves, plain, params| {
            dimensioned(design, s, curves, plain, params, None).map(|d| {
                let mut all = d.sketch["constraints"].as_array().unwrap().clone();
                all.iter_mut().for_each(|k| drop(k.as_object_mut().unwrap().remove("id")));
                (all, d.unread)
            })
        })
    }

    #[test]
    fn each_kind_of_dimension_and_constraint_is_written_as_solidcraft_says_it() {
        let got = written("study");
        let one = |name: &str| got.iter().find(|x| x.0 == name).unwrap_or_else(|| panic!("no sketch {name}")).1.clone();
        let is = |name: &str, want: Value| assert_eq!(one(name), Some((want.as_array().unwrap().clone(), vec![])), "{name}");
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
        is("driven", json!([{ "type": "diameter", "c": 0, "value": 30.0, "param": "d13" }, { "type": "radius", "c": 0, "value": 15.0, "driven": true }]));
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
        for name in ["angle", "angle-outer", "c-hpoints", "concentric"] {
            assert!(one(name).is_some_and(|x| x.1.is_empty()), "{name}");
        }
        is("concentric", json!([{ "type": "circle_circle_distance", "a": 0, "b": 1, "value": 7.5, "circles": "nested", "param": "d15" }]));
    }

    /// The constraints of a file's last sketch in short: each kind, a run of one kind once, with
    /// the parameter it follows.
    fn in_short(constraints: &[Value]) -> String {
        let mut out: Vec<(String, usize)> = Vec::new();
        for k in constraints {
            let mut one = k["type"].as_str().unwrap().to_string();
            for circles in k["circles"].as_str() {
                one += &format!(" {circles}");
            }
            if k["far"] == true {
                one += " far";
            }
            match k["param"].as_str() {
                Some(p) => one += &format!(" = {p}"),
                None if k["driven"] == true => one += " driven",
                None => {}
            }
            match out.last_mut() {
                Some(last) if last.0 == one => last.1 += 1,
                _ => out.push((one, 1)),
            }
        }
        out.into_iter().map(|(one, n)| if n > 1 { format!("{one} x{n}") } else { one }).collect::<Vec<_>>().join(", ")
    }

    #[test]
    fn curves_that_belong_together_follow_each_other() {
        for (file, want) in [
            ("hexnut", "equal x5, point_on_curve x6, vertical, point_line_distance = d1, diameter = d2"),
            ("equalell", "midpoint x2, perpendicular, point_on_curve, midpoint x2, perpendicular, point_on_curve, horizontal x2, tangent, horizontal, distance = d1, distance = d2, radius = d3, point_line_distance = d4, distance_x = d5, distance_x = d6"),
            ("symcurves", "vertical, point_on_curve, horizontal, point_on_curve, symmetric_lines, symmetric, equal, distance_x = d1, distance_x = d2, point_line_distance = d3, diameter = d4, distance_x = d5, point_line_distance = d6"),
            ("lindia", "horizontal x2, vertical, horizontal, vertical, vertical_points x2, distance_x = d1, linear_diameter = d2, linear_diameter = d3"),
            ("tandist", "horizontal, vertical x2, distance_x = d1, distance_y = d2, distance_y = d3, diameter = d4, line_circle_distance = d5, line_circle_distance = d6"),
            ("cirfar", "horizontal, vertical, horizontal, vertical, horizontal_points, distance_x = d1, distance_y = d2, diameter = d3, distance_x = d4, distance_y = d5, diameter = d6, circle_circle_distance overall = d7"),
            ("drivenkinds", "midpoint x2, perpendicular, point_on_curve, horizontal_points, diameter = d1, diameter = d2, circle_circle_distance nested driven, diameter = d4, distance_x = d5, circle_circle_distance driven, distance driven, radius driven"),
            ("framein", "horizontal, vertical, horizontal, vertical, distance_x = d1, distance_y = d2, parallel x4, offset_distance = d3"),
            ("slotoff", "tangent x4, parallel, horizontal, diameter = d1, distance_x = d2, parallel x2, offset_distance = d3"),
            ("rectext", "horizontal, vertical, horizontal, vertical, pattern_point, pattern_radius, pattern_point, pattern_radius, pattern_point, pattern_radius, distance_x = d1, distance_y = d2, diameter = d3, distance_x = d4, distance_y = d5"),
            ("rectsym", "horizontal, vertical, horizontal, vertical, pattern_point, pattern_radius, pattern_point, pattern_radius, pattern_spacing = d8, distance_x = d1, distance_y = d2, diameter = d3, distance_x = d4, distance_y = d5"),
            ("circpart", "horizontal_points, pattern_point, pattern_radius, pattern_point, pattern_radius, pattern_point, pattern_radius, diameter = d1, diameter = d2, distance_x = d3"),
            ("patshape", "horizontal, vertical, horizontal, vertical, horizontal, vertical, pattern_point x15, pattern_spacing = d9, pattern_spacing = d10, distance_x = d1, distance_y = d2, distance_x = d3, distance_y = d4, distance_x = d5, distance_y = d6"),
            ("conic", "horizontal, vertical x2, distance_x = d1, distance_y = d2, distance_y = d3"),
            ("cvspline", "horizontal, vertical x2, distance_x = d1, distance_y = d2, distance_y = d3, distance_x = d4, distance_y = d5, distance_x = d6, distance_y = d7"),
            ("untied", "horizontal, vertical, horizontal, vertical, horizontal, vertical, horizontal, distance_x = d1, distance_y = d2, diameter = d3, distance_x = d4, distance_y = d5, distance_x = d6, distance_x = d7, distance_y = d8, distance_x = d9, distance_y = d10"),
        ] {
            let (constraints, unread) = written(file).pop().unwrap().1.unwrap();
            assert_eq!((in_short(&constraints).as_str(), unread), (want, vec![]), "{file}");
        }
    }

    /// The offsets, or the patterns, of a file's last sketch.
    fn lists(file: &str, key: &str) -> Value {
        sketches(file, |design, s, curves, plain, params| dimensioned(design, s, curves, plain, params, None).unwrap().sketch[key].clone()).pop().unwrap().1
    }

    #[test]
    fn an_offset_and_a_pattern_are_kept_as_such() {
        assert_eq!(lists("framein", "offsets"), json!([{ "sources": [["l1", true], ["l2", true], ["l3", true], ["l4", true]], "outputs": ["l5", "l6", "l7", "l8"], "distance": 5.0, "closed": true }]));
        let pattern = |file: &str| lists(file, "patterns")[0].clone();
        let extent = pattern("rectext");
        assert_eq!(extent["kind"]["row"]["distance"], "count_extent");
        assert!(extent["kind"]["row"]["extent"].is_string() && extent["expressions"]["count"].is_string());
        let centred = pattern("rectsym");
        assert_eq!((&centred["kind"]["alignment"], &centred["kind"]["alignment2"]), (&json!("center"), &json!("right")));
        let round = pattern("circpart");
        assert_eq!((&round["kind"]["count"], &round["kind"]["angle"], &round["count_expression"], &round["expressions"]["angle"]), (&json!(4), &json!(135.0), &json!("d4"), &json!("d5")));
        assert_eq!(round["instances"].as_array().unwrap().len(), 3);
        // a count SolidCraft has under another name, and one that is not kept
        let mut sketch = json!({ "patterns": [round] });
        pattern_expressions(&mut sketch, &mut |name| if name == "d4" { "d4_2".into() } else { "135 deg".into() });
        assert_eq!((&sketch["patterns"][0]["count_expression"], &sketch["patterns"][0]["expressions"]["angle"]), (&json!("d4_2"), &json!("135 deg")));
    }

    #[test]
    fn what_is_not_read_holds_only_what_it_names() {
        let (constraints, unread) = written("fitspline").pop().unwrap().1.unwrap();
        assert_eq!(unread, ["a spline through its points"]);
        assert!(constraints.iter().any(|k| k["param"] == "d1"));
        let (constraints, unread) = written("onface").pop().unwrap().1.unwrap();
        assert_eq!(unread, ["an edge taken from a body"]);
        assert_eq!(in_short(&constraints), "diameter = d5, point_line_distance = d6, point_line_distance = d7");
    }

    /// The last sketch of a file, on the plane `z` = 10 (or `z`), with its projections.
    fn projected(file: &str, z: f64) -> Dimensioned {
        let found = sketches(file, |design, s, curves, plain, params| {
            let feature = design.of(SKETCH_FEATURE).into_iter().find(|f| design.refs(*f).contains(&s)).unwrap_or_default();
            // the curves of another sketch: a line from (0, 0) to its number
            let curve_of = |_: u64, number: u64| Some((1, format!("l{number}"), [[0.0; 3], [number as f64 / 2.0, 0.0, 0.0], [number as f64, 0.0, 0.0]]));
            let around = Around { feature, plane: [[0.0, 0.0, z], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], curve_of: &curve_of };
            dimensioned(design, s, curves, plain, params, Some(&around))
        });
        found.into_iter().next_back().unwrap().1.unwrap()
    }

    /// The edges of a plate of 60 x 40 x 10 as SolidCraft gives them, its features from `F7` on.
    fn plate() -> Value {
        let edge = |name: &str, s: [f64; 3], e: [f64; 3]| {
            let mid = [0, 1, 2].map(|k| (s[k] + e[k]) / 2.0);
            json!({ "name": name, "start": s, "mid": mid, "end": e })
        };
        json!([{ "body": "Body1", "edges": [
            edge("F7:side:l1|F7:top", [0.0, 0.0, 10.0], [60.0, 0.0, 10.0]), edge("F7:side:l2|F7:top", [60.0, 0.0, 10.0], [60.0, 40.0, 10.0]),
            edge("F7:side:l3|F7:top", [60.0, 40.0, 10.0], [0.0, 40.0, 10.0]), edge("F7:side:l4|F7:top", [0.0, 40.0, 10.0], [0.0, 0.0, 10.0]),
            edge("F7:side:l2|F7:side:l3", [60.0, 40.0, 0.0], [60.0, 40.0, 10.0]), edge("F7:side:l1|F7:bottom", [0.0, 0.0, 0.0], [60.0, 0.0, 0.0]),
        ] }])
    }

    #[test]
    fn a_projected_outline_is_linked_to_the_edges_it_is_taken_from() {
        let got = projected("pjface", 10.0);
        assert!(got.unread.is_empty());
        let lines: Vec<&Taken> = got.taken.iter().filter(|t| t.curve.is_some()).collect();
        assert_eq!((got.taken.len(), lines.len()), (4, 4));
        // each line has two points of its own, fixed until it is linked
        let own: BTreeSet<usize> = lines.iter().flat_map(|t| t.points.iter().copied()).collect();
        assert_eq!(own.len(), 8);
        assert!(own.iter().all(|p| *p > 0 && got.sketch["points"][*p]["fixed"] == true));
        let mut rest = Rest { sketch: 3, unread: got.unread.clone(), taken: got.taken.clone() };
        assert_eq!(rest.fixed(), BTreeSet::from([FROM_BODY]));
        let mut sketch = got.sketch.clone();
        assert!(link(&mut sketch, &mut rest, &plate(), &|n| placed(n, 5)));
        assert!(rest.fixed().is_empty());
        for (t, l) in lines.iter().zip(sketch["links"].as_array().unwrap()) {
            assert_eq!(sketch["curves"][t.curve.unwrap()]["link"], l["id"]);
            assert!(t.points.iter().all(|p| sketch["points"][*p]["link"] == l["id"]));
            assert!(l["edge_name"].as_str().unwrap().starts_with("F@2:side:l"), "{l}");
        }
        write_links(&mut sketch, 11);
        assert!(sketch["links"].as_array().unwrap().iter().all(|l| l["edge_name"].as_str().unwrap().ends_with("|F13:top")));
        // an edge SolidCraft does not have there, or has twice, leaves the line as it is
        let mut other = plate();
        other[0]["edges"][0]["mid"][2] = json!(9.0);
        let twice = other[0]["edges"][1].clone();
        other[0]["edges"].as_array_mut().unwrap().push(twice);
        let (mut sketch, mut rest) = (got.sketch.clone(), Rest { taken: got.taken.clone(), ..Rest::default() });
        assert!(link(&mut sketch, &mut rest, &other, &|n| placed(n, 5)));
        assert_eq!((rest.taken.len(), sketch["links"].as_array().unwrap().len()), (2, 2));
        // none at all
        let (mut sketch, mut rest) = (got.sketch.clone(), Rest { taken: got.taken.clone(), ..Rest::default() });
        assert!(!link(&mut sketch, &mut rest, &Value::Null, &|n| placed(n, 5)));
        assert_eq!(sketch, got.sketch);
        // seen from another plane they do not run as the lines
        assert_eq!(projected("pjface", 10.0).taken, projected("pjface", 0.0).taken);
    }

    #[test]
    fn a_picked_edge_is_named_by_the_one_edge_that_holds_its_point() {
        let mut edges = plate();
        for e in edges[0]["edges"].as_array_mut().unwrap() {
            let at = |k: &str| [0, 1, 2].map(|n| e[k][n].as_f64().unwrap());
            e["length"] = json!(apart(at("start"), at("end")));
        }
        let r = 5.0;
        let half = r / 2f64.sqrt();
        let more = [
            json!({ "name": "arc", "start": [r, 0.0, 20.0], "mid": [half, half, 20.0], "end": [0.0, r, 20.0], "length": r * PI / 2.0 }),
            json!({ "name": "circle", "start": [30.0, 20.0, 10.0], "mid": [20.0, 20.0, 10.0], "end": [30.0, 20.0, 10.0], "length": 10.0 * PI }),
            json!({ "name": "spline", "start": [0.0, 0.0, 30.0], "mid": [5.0, 5.0, 30.0], "end": [10.0, 0.0, 30.0], "length": 40.0 }),
        ];
        edges[0]["edges"].as_array_mut().unwrap().extend(more);
        let names = |edges: &Value, body: Option<&str>, at: &[[f64; 3]]| edge_names(at, body, edges);
        let one = |at: [f64; 3]| names(&edges, None, &[at]).map(|n| n[0].clone());
        // a point anywhere on a line, an arc or a circle; of another curve its middle
        assert_eq!(one([3.0, 0.0, 10.0]).as_deref(), Some("F7:side:l1|F7:top"));
        assert_eq!(one([r * 0.2f64.cos(), r * 0.2f64.sin(), 20.0]).as_deref(), Some("arc"));
        assert_eq!(one([25.0, 25.0, 10.0]).as_deref(), Some("circle"));
        assert_eq!(one([5.0, 5.0, 30.0]).as_deref(), Some("spline"));
        // beside them, behind the arc's end, or on the corner of three
        for at in [[3.0, 0.1, 10.0], [r * 0.2f64.cos(), -r * 0.2f64.sin(), 20.0], [2.0, 0.0, 30.0], [60.0, 40.0, 10.0]] {
            assert_eq!(one(at), None);
        }
        // all of them or none, in their order
        let two = [[30.0, 40.0, 10.0], [60.0, 40.0, 5.0]];
        assert_eq!(names(&edges, Some("Body1"), &two), Some(vec!["F7:side:l3|F7:top".to_string(), "F7:side:l2|F7:side:l3".to_string()]));
        assert_eq!(names(&edges, None, &[two[0], [1.0; 3]]), None);
        // of the body that is told; a name two edges have names neither
        assert_eq!(names(&edges, Some("Body2"), &two), None);
        let mut twice = json!([edges[0].clone(), edges[0].clone()]);
        twice[1]["body"] = json!("Body2");
        for e in twice[1]["edges"].as_array_mut().unwrap() {
            for k in ["start", "mid", "end"] {
                e[k][0] = json!(e[k][0].as_f64().unwrap() + 100.0);
            }
        }
        assert_eq!((names(&twice, None, &two), names(&twice, Some("Body1"), &two).is_some()), (None, true));
    }

    #[test]
    fn a_projected_corner_and_the_curves_of_another_sketch_are_linked() {
        let got = projected("pjvert", 10.0);
        let [Taken { curve: None, points, from: Source::Corner(at) }] = &got.taken[..] else { panic!("{:?}", got.taken) };
        assert!(apart(*at, [60.0, 40.0, 10.0]) < 1e-9 && points.len() == 1);
        let (mut sketch, mut rest) = (got.sketch.clone(), Rest { taken: got.taken.clone(), ..Rest::default() });
        assert!(link(&mut sketch, &mut rest, &plate(), &|n| placed(n, 7)));
        assert_eq!((&sketch["links"][0]["source"]["type"], &sketch["links"][0]["vertex_name"]), (&json!("vertex"), &json!("F@0:side:l2|F@0:side:l3|F@0:top")));
        // the curve of the other sketch does not run as the line here: it is named and stays
        let got = projected("pjsk", 0.0);
        assert!(got.taken.is_empty() && got.unread == [FROM_BODY], "{:?}", got.unread);
        let mut sketch = json!({ "curves": [{ "type": "circle", "c": 1, "fixed": true }], "points": [{}, {}] });
        let mut rest = Rest { taken: vec![Taken { curve: Some(0), points: vec![1], from: Source::Curve(2, "c1".into()) }], ..Rest::default() };
        assert_eq!(rest.fixed(), BTreeSet::from([FROM_SKETCH]));
        assert!(link(&mut sketch, &mut rest, &Value::Null, &|_| None));
        write_links(&mut sketch, 10);
        assert_eq!(sketch["links"], json!([{ "id": "j1", "kind": "project", "source": { "type": "sketch_curve", "sketch": 12, "curve": "c1" } }]));
        assert_eq!((&sketch["curves"][0], &sketch["points"][1]), (&json!({ "type": "circle", "c": 1, "link": "j1" }), &json!({ "link": "j1" })));
    }

    #[test]
    fn a_name_of_solidcrafts_moves_with_its_features() {
        assert_eq!(faces("F1:+z|F2:blend(F1:+x|F1:+y)"), ["F1:+z", "F2:blend(F1:+x|F1:+y)"]);
        assert_eq!(placed("F5:+z|F12:blend(F5:+x|F6:side:F1a_F7)", 5).as_deref(), Some("F@0:+z|F@7:blend(F@0:+x|F@1:side:F1a_F7)"));
        // a feature in front of the history
        assert_eq!(placed("F4:+z|F5:+x", 5), None);
        // a circle that starts elsewhere is the same, one of another size is not
        let round = |a: f64, r: f64| [0.0, 0.5, 1.0].map(|t: f64| [r * (a + TAU * t).cos(), r * (a + TAU * t).sin(), 0.0]);
        for (edge, same) in [(round(1.0, 5.0), true), (round(0.0, 5.1), false)] {
            let edges = json!([{ "body": "B", "edges": [{ "name": "F5:a|F5:b", "start": edge[0], "mid": edge[1], "end": edge[2] }] }]);
            assert_eq!(link_source(&Source::Edge(round(0.0, 5.0)), &named_edges(&edges), &|n| placed(n, 5)).is_some(), same);
        }
    }

    #[test]
    fn a_profile_is_named_by_the_curves_around_it() {
        let square = |x0: f64, x1: f64| [[x0, x0], [x1, x0], [x1, x1], [x0, x1]];
        let mut curves: Vec<Curve> = Vec::new();
        for corners in [square(0.0, 10.0), square(2.0, 4.0)] {
            curves.extend((0..4).map(|k| drawn(Piece::Line(corners[k], corners[(k + 1) % 4]))));
        }
        // a construction line across the outer square
        curves.push(Curve { construction: true, ..drawn(Piece::Line([0.0, 7.0], [10.0, 7.0])) });
        let plain = tables(&curves);
        let regions = Followed::of(&curves, &plain);
        // both sides of the line are picked: it is no edge of the profile
        let mut sketch = plain.clone();
        let picks = vec![vec![[1.0, 5.0], [5.0, 8.0]]];
        regions.follow(&mut sketch, &picks, true);
        assert_eq!(sketch["curves"][8]["construction"], true);
        assert_eq!(by_curves(&sketch, &json!([[1.0, 5.0], [5.0, 8.0]])), Some(json!({ "type": "curves", "loops": [["l1", "l2", "l3", "l4"]] })));
        // one side alone, or a sketch something else uses: the line stays a line
        for (picks, alone) in [(vec![vec![[5.0, 8.0]]], true), (picks, false)] {
            let mut sketch = plain.clone();
            regions.follow(&mut sketch, &picks, alone);
            assert_eq!(sketch["curves"][8]["construction"], false);
        }
        // a point no loop is kept for: the profile keeps its points
        assert_eq!(by_curves(&sketch, &json!([[50.0, 8.0]])), None);
        let mut out = vec![json!({ "id": 7, "type": "sketch", "sketch": sketch }), json!({ "id": 8, "type": "extrude", "sketch": 7, "profiles": { "type": "points", "points": [[1.0, 5.0], [5.0, 8.0]] } })];
        assert_eq!(uses(&out, 7), (vec![vec![[1.0, 5.0], [5.0, 8.0]]], true));
        write_profiles(&mut out, 7);
        assert_eq!((&out[0]["sketch"][FOLLOWS], &out[1]["profiles"]["type"]), (&Value::Null, &json!("curves")));
    }

    fn drawn(piece: Piece) -> Curve {
        Curve { object: 0, primary: None, secondary: None, piece, ellipse: None, elliptic: false, conic: false, height: 0.0, construction: false }
    }

    #[test]
    fn what_the_file_fixes_or_measures_only_stays_so_and_a_kind_not_read_leaves_the_sketch_fixed() {
        let free = sketches("study2", |design, s, curves, plain, params| {
            dimensioned(design, s, curves, plain, params, None).map(|d| {
                let points = d.sketch["points"].as_array().unwrap().iter().map(|p| p["fixed"] == false).collect::<Vec<_>>();
                let circles = d.sketch["curves"].as_array().unwrap().iter().filter(|c| c["fixed"] == true).count();
                (points, circles, d.items.len())
            })
        });
        let one = |name: &str| free.iter().find(|x| x.0 == name).unwrap_or_else(|| panic!("no sketch {name}")).1.clone();
        assert_eq!(one("fixed-circle-point"), Some((vec![false, false, true], 1, 0)));
        assert_eq!(one("at-origin"), Some((vec![false], 0, 1)));
        // nothing is fixed but the origin, the first
        for (name, items) in [("polygon", 0), ("ellipse", 2), ("offset-curves", 1), ("driven-lin", 2)] {
            let (points, circles, dimensions) = one(name).unwrap();
            assert!(points.iter().take(5).skip(1).all(|free| *free) && !points[0], "{name}");
            assert_eq!((circles, dimensions), (0, items), "{name}");
        }
        // the first line fixed
        let fixed = sketches("study", |design, s, curves, plain, params| dimensioned(design, s, curves, plain, params, None).map(|d| d.sketch["points"].as_array().unwrap().iter().filter(|p| p["fixed"] == true).count()));
        assert_eq!(fixed.last().unwrap(), &("c-fixed".to_string(), Some(3)));
    }

    #[test]
    fn an_angle_runs_from_one_line_to_the_other_or_to_its_reverse() {
        let angle = |file: &str| {
            let got = written(file).remove(0).1.unwrap();
            assert!(got.1.is_empty(), "{file}");
            got.0.into_iter().find(|k| k["type"] == "angle").unwrap()
        };
        for (file, degrees) in [("bracket", 135.0f64), ("step", 20.0)] {
            let got = angle(file);
            assert!((got["value"].as_f64().unwrap() - degrees.to_radians()).abs() < 1e-9, "{file}: {got}");
        }
        assert_eq!((angle("bracket")["param"].clone(), angle("step")["param"].clone()), (json!("d3"), json!("d1")));
    }

    #[test]
    fn points_at_one_place_that_nothing_ties_are_two_points() {
        // the first arc's centre stands on the origin, and no constraint holds it there
        let centre = sketches("link2", |design, s, curves, plain, params| {
            let d = dimensioned(design, s, curves, plain, params, None).unwrap();
            let arc = d.sketch["curves"].as_array().unwrap().iter().find(|c| c["type"] == "arc").unwrap().clone();
            d.sketch["points"][arc["c"].as_u64().unwrap() as usize].clone()
        });
        assert_eq!((&centre[0].1["pos"], &centre[0].1["fixed"]), (&json!([0.0, 0.0]), &json!(false)));
        // edges projected twice stand where they are
        assert_eq!(written("bracket")[1].1.as_ref().unwrap().1, ["an edge taken from a body"]);
        let (constraints, unread) = written("nut").remove(0).1.unwrap();
        assert_eq!((in_short(&constraints).as_str(), unread), ("equal x5, point_on_curve x6, diameter = d1", vec![]));
    }

    #[test]
    fn a_constraint_the_files_places_do_not_hold_is_not_written() {
        let wrong = sketches("plate", |design, s, curves, plain, params| {
            let [constraints, _] = listed_in(design, s).unwrap();
            let none = Sources::new();
            let mut to = Drawing::new(design, curves, plain, params, &[], &[], &BTreeSet::new(), &none, &[]).unwrap();
            let mut turned: Vec<Constraint> = constraints.iter().map(|c| constraint(design, *c).unwrap()).collect();
            // the first line runs across: not up
            assert_eq!(turned[0].kind, HORIZONTAL);
            turned[0].kind = VERTICAL;
            (to.constrain(&turned[0]), to.sketch["constraints"].as_array().unwrap().len())
        });
        assert_eq!(wrong[0].1, (None, 0));
    }
}
