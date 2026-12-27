//! The joints of a Fusion file as SolidCraft joints (docs/fusion/MAPPING.md "Joints"): each
//! with its two frames, its offset, angle, limits and where it stands, beside the rigid group
//! that holds every part. Written only when it holds where the file places the parts, which a
//! design of stand-ins proves ([`autodesk_core::joints`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use autodesk_core::joints::{self as saved, Tree};
use serde_json::{json, Value};

use crate::history::joints::{Freedom, Joint, Kind, Limit, Link};
use crate::selfcheck::Host;

type Matrix = [[f64; 4]; 4];

/// How far a joint's fixed freedoms may be from zero where the parts stand, mm and radians:
/// SolidCraft reports a joint that is further off as a conflict.
const MM: f64 = 1e-4;
const RADIANS: f64 = 1e-6;
/// The most joints a report item names.
const NAMED: usize = 12;

/// A joint and where its sides are in the design that is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The design it is from.
    pub design: usize,
    pub joint: Joint,
    /// For each side the occurrences' ids from the design's root.
    pub paths: Vec<Vec<u64>>,
}

/// What holds the occurrences of the design that is written.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Assembly {
    pub joints: Vec<Placed>,
    pub links: Vec<(usize, Link)>,
    pub grounded: Vec<u64>,
    /// The joints with a side on an occurrence that is not in the design, by name.
    pub unplaced: Vec<String>,
}

fn word(kind: Kind) -> &'static str {
    match kind {
        Kind::Rigid => "Rigid",
        Kind::Revolute => "Revolute",
        Kind::Slider => "Slider",
        Kind::Cylindrical => "Cylindrical",
        Kind::PinSlot => "Pin-slot",
        Kind::Planar => "Planar",
        Kind::Ball => "Ball",
        Kind::Group => "Rigid Group",
    }
}

/// The joint's name: the user's, else its kind and number, as Fusion shows it in English.
pub fn name_of(joint: &Joint) -> String {
    match &joint.name {
        Some(name) => name.chars().take(128).collect(),
        None => format!("{} {}", word(joint.kind), joint.number),
    }
}

/// SolidCraft's word, the axes of the joint's frame that are z and x in SolidCraft, and for
/// each of SolidCraft's values the freedom that gives it (0 to 2 the turns, 3 to 5 the slides).
fn layout(joint: &Joint) -> (&'static str, [usize; 2], Vec<usize>) {
    let turn = (0..3).find(|&k| joint.free[k].is_some());
    let slide = (0..3).find(|&k| joint.free[k + 3].is_some());
    let next = |k: usize| [k, (k + 1) % 3];
    match (joint.kind, turn, slide) {
        (Kind::Revolute, Some(k), _) => ("revolute", next(k), vec![k]),
        (Kind::Slider, _, Some(k)) => ("slider", next(k), vec![k + 3]),
        (Kind::Cylindrical, Some(k), _) => ("cylindrical", next(k), vec![k, k + 3]),
        (Kind::PinSlot, Some(k), Some(along)) => ("pin_slot", [k, along], vec![k, along + 3]),
        (Kind::Planar, Some(k), _) => ("planar", next(k), vec![(k + 1) % 3 + 3, (k + 2) % 3 + 3, k]),
        (Kind::Ball, ..) => ("ball", [2, 0], Vec::new()),
        _ => ("rigid", [2, 0], Vec::new()),
    }
}

fn column(m: &Matrix, k: usize) -> [f64; 3] {
    [m[0][k], m[1][k], m[2][k]]
}

/// `m`'s inverse after which `n`: where the frame `n` stands in the frame `m`.
fn within(m: &Matrix, n: &Matrix) -> Matrix {
    let mut out = [[0.0; 4]; 4];
    for (i, row) in out.iter_mut().enumerate().take(3) {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| m[k][i] * (n[k][j] - if j == 3 { m[k][3] } else { 0.0 })).sum();
        }
    }
    out[3][3] = 1.0;
    out
}

/// Whether the joint's fixed freedoms are none where the frame `one` of its first side stands
/// in the frame of the second.
fn holds(joint: &Joint, one: &Matrix) -> bool {
    let turns: Vec<usize> = (0..3).filter(|&k| joint.free[k].is_some()).collect();
    let apart = (0..3).filter(|&k| joint.free[k + 3].is_none()).any(|k| one[k][3].abs() > MM);
    let turned = match turns[..] {
        [] => (0..3).any(|i| (0..3).any(|j| i != j && one[i][j].abs() > RADIANS) || one[i][i] < 0.0),
        [k] => (0..3).any(|i| i != k && one[i][k].abs() > RADIANS) || one[k][k] < 0.0,
        _ => false,
    };
    !apart && !turned
}

/// The offset along z, the angle about it (radians) and whether the frames are alike (`true`)
/// or face each other, which put the frame `drawn` where the joint has it.
fn moved(drawn: &Matrix, frame: &Matrix) -> Option<(f64, f64, bool)> {
    let m = within(frame, drawn);
    let alike = m[2][2] > 0.0;
    let angle = m[1][0].atan2(m[0][0]);
    let ((sin, cos), side) = (angle.sin_cos(), if alike { 1.0 } else { -1.0 });
    let want = [[cos, -sin * side, 0.0, 0.0], [sin, cos * side, 0.0, 0.0], [0.0, 0.0, side, m[2][3]]];
    let same = want.iter().zip(&m).all(|(a, b)| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9));
    same.then_some((m[2][3], angle, alike))
}

fn side(path: &[u64], frame: &Matrix, [z, x]: [usize; 2]) -> Value {
    json!({ "path": path, "occurrence": path.last(), "point": column(frame, 3), "z": column(frame, z), "x": column(frame, x) })
}

/// A joint as it is asked for, and what goes into it beside SolidCraft's own numbers.
struct Ask {
    name: String,
    command: Value,
    expressions: serde_json::Map<String, Value>,
    /// Of the first pair of a joint: its place in [`Assembly::joints`].
    of: usize,
}

/// The commands for the joint (one, or for a group one for each member after its first), or
/// why there is none. `linked`: SolidCraft's parameters may stand for its numbers.
fn asked(of: usize, p: &Placed, tree: &Tree, linked: &dyn Fn(&str) -> bool) -> Result<Vec<Ask>, &'static str> {
    const NOT_THERE: &str = "one of its occurrences is not in the design";
    let j = &p.joint;
    let (kind, axes, _) = layout(j);
    let place = |k: usize, frame: &Matrix| tree.placed(&p.paths[k], frame).ok_or(NOT_THERE);
    let frames = j.sides.iter().enumerate().map(|(k, s)| place(k, &s.frame)).collect::<Result<Vec<Matrix>, _>>()?;
    let name = name_of(j);
    if j.kind == Kind::Group {
        let pairs = (1..frames.len()).map(|k| {
            if !j.suppressed && !holds(j, &within(&frames[0], &frames[k])) {
                return Err(NOT_HELD);
            }
            let command = json!({ "params": { "type": "rigid", "flip": true, "a": side(&p.paths[0], &frames[0], axes), "b": side(&p.paths[k], &frames[k], axes) } });
            let name = if k == 1 { name.clone() } else { format!("{name} ({k})") };
            Ok(Ask { name, command, expressions: Default::default(), of })
        });
        return pairs.collect();
    }
    if !j.suppressed && !holds(j, &within(&frames[1], &frames[0])) {
        return Err(NOT_HELD);
    }
    let mut params = json!({ "type": kind, "flip": true, "a": side(&p.paths[1], &frames[1], axes), "b": side(&p.paths[0], &frames[0], axes) });
    let mut expressions = serde_json::Map::new();
    // its offset and angle are numbers of the joint where SolidCraft has them on the same axis
    let drawn = j.drawn.as_ref().filter(|_| axes == [2, 0] && j.kind != Kind::Ball);
    if let Some((drawn, (offset, angle, alike))) = drawn.and_then(|d| Some((d, moved(d, &j.sides[0].frame)?))) {
        params["b"] = side(&p.paths[0], &place(0, drawn)?, axes);
        params["flip"] = json!(alike);
        params["offset"] = json!(offset);
        params["angle"] = json!(angle.to_degrees());
        let mut link = |key: &str, by: &Option<Limit>, turn: bool, value: f64| {
            let Some(Limit { value: want, parameter: Some(name) }) = by else { return };
            let off = if turn { (want - value).rem_euclid(std::f64::consts::TAU) } else { (want - value).abs() };
            if linked(name) && (off < 1e-9 || (turn && std::f64::consts::TAU - off < 1e-9)) {
                expressions.insert(key.to_string(), json!(name));
                params[key] = json!(if turn { want.to_degrees() } else { *want });
            }
        };
        link("offset", &j.offset, false, offset);
        link("angle", &j.angle, true, angle);
    }
    Ok(vec![Ask { name, command: json!({ "params": params }), expressions, of }])
}

const NOT_HELD: &str = "it does not hold where the file places the parts";

/// The two ends of the freedom for SolidCraft when the joint stands between them at `value`,
/// with the turns the joint stands off them; else why it has no limit.
fn ends(free: &Freedom, turn: bool, value: f64) -> Result<Option<[f64; 2]>, &'static str> {
    let (low, high) = match (&free.min, &free.max) {
        (None, None) => return Ok(None),
        (Some(low), Some(high)) => (low.value, high.value),
        _ => return Err("only one end is set, and a SolidCraft limit needs both"),
    };
    let shift = |by: f64| [low + by, high + by];
    let whole = std::f64::consts::TAU;
    let shifts: &[f64] = if turn { &[0.0, -whole, whole] } else { &[0.0] };
    let inside = |[a, b]: &[f64; 2]| *a - 1e-6 <= value && value <= *b + 1e-6;
    let found = shifts.iter().map(|by| shift(*by)).find(inside);
    found.map(Some).ok_or("the parts stand outside it")
}

/// Writes the joints into `json`, the design as it is handed over, and says what became of
/// each: `written` (name, type, `suppressed`), `left` (name, why), `limits` (name, why; the
/// joint is written without it), `links` and `links_left`, `grounded`, and `group`, the rigid
/// group that holds the parts. `main`: the design whose parameters the document holds.
pub fn apply(json: &mut Value, assembly: &Assembly, main: Option<usize>, mut host: Option<&mut (dyn Host + '_)>) -> Value {
    let mut about = json!({});
    if assembly == &Assembly::default() {
        return about;
    }
    let grounded: BTreeSet<u64> = assembly.grounded.iter().copied().collect();
    for o in json["occurrences"].as_array_mut().into_iter().flatten() {
        if o["id"].as_u64().is_some_and(|id| grounded.contains(&id)) {
            o["grounded"] = json!(true);
        }
    }
    about["grounded"] = json!(grounded.len());
    let tree = Tree::of(json);
    let mut left: Vec<(String, String)> = assembly.unplaced.iter().map(|n| (n.clone(), "one of its occurrences is not in the design".to_string())).collect();
    let mut asks: Vec<Ask> = Vec::new();
    for (k, p) in assembly.joints.iter().enumerate() {
        let rows: BTreeSet<&str> = p.joint.parameters.iter().filter_map(|r| r["name"].as_str()).collect();
        let linked = |name: &str| Some(p.design) == main && rows.contains(name);
        match asked(k, p, &tree, &linked) {
            Ok(all) => asks.extend(all),
            Err(why) => left.push((name_of(&p.joint), why.to_string())),
        }
    }
    // the joints that act, on their stand-ins
    let acts: Vec<usize> = (0..asks.len()).filter(|&k| !assembly.joints[asks[k].of].joint.suppressed).collect();
    let mut wrong: BTreeMap<usize, String> = BTreeMap::new();
    if !acts.is_empty() {
        let commands: Vec<Value> = acts.iter().map(|&k| asks[k].command.clone()).collect();
        let proof = saved::proof(&commands, json);
        let answer = host.as_mut().ok_or_else(|| "SolidCraft was not asked".to_string()).and_then(|h| h.settle(&proof.design)).and_then(|m| saved::held(&proof, &m));
        match answer {
            Ok(held) => {
                for (&k, _) in acts.iter().zip(&held).filter(|(_, held)| !**held) {
                    wrong.insert(k, "SolidCraft moves a part when it solves the joint where the file places the parts: it, or another joint of the same part, does not hold there".to_string());
                }
            }
            Err(why) => acts.iter().for_each(|&k| {
                wrong.insert(k, format!("not proved: {why}"));
            }),
        }
    }
    let mut next = crate::selfcheck::highest(json) + 1;
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let (mut out, mut written, mut limits) = (Vec::new(), Vec::new(), Vec::new());
    // the joint each is in the design, with its kind's values: for the links
    let mut ids: HashMap<(usize, u64), (u64, usize, Vec<f64>)> = HashMap::new();
    let mut rows: Vec<Value> = Vec::new();
    // the joints whose numbers follow parameters: the place in `out`, the command
    let mut follow: Vec<(usize, Value)> = Vec::new();
    for (k, ask) in asks.into_iter().enumerate() {
        let p = &assembly.joints[ask.of];
        let made = match wrong.remove(&k) {
            Some(why) => Err(why),
            None => tree.saved(&ask.command),
        };
        let mut joint = match made {
            Ok(joint) => joint,
            Err(why) => {
                left.push((ask.name, why));
                continue;
            }
        };
        let name = (1..).map(|n| if n == 1 { ask.name.clone() } else { format!("{} ({n})", ask.name) }).find(|n| taken.insert(n.clone())).unwrap_or_default();
        let values: Vec<f64> = joint["values"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let mut expressions = ask.expressions;
        let (_, _, slots) = layout(&p.joint);
        let has = |n: &str| p.joint.parameters.iter().any(|r| r["name"] == n) && Some(p.design) == main;
        let mut linked = vec![json!([null, null]); values.len()];
        for (at, &slot) in slots.iter().enumerate() {
            let Some(free) = &p.joint.free[slot] else { continue };
            match ends(free, slot < 3, values[at]) {
                Ok(None) => {}
                Ok(Some([low, high])) => {
                    joint["limits"][at] = json!([low, high]);
                    let by = |l: &Option<Limit>, end: f64| l.as_ref().filter(|l| (l.value - end).abs() < 1e-12).and_then(|l| l.parameter.clone()).filter(|n| has(n));
                    let pair = [by(&free.min, low), by(&free.max, high)];
                    if pair.iter().any(Option::is_some) {
                        linked[at] = json!(pair);
                    }
                }
                Err(why) => limits.push(json!({ "name": name, "why": why })),
            }
        }
        if p.joint.kind == Kind::Ball && p.joint.free.iter().flatten().any(|f| f.min.is_some() || f.max.is_some()) {
            limits.push(json!({ "name": name, "why": "Fusion limits a ball joint about other axes than SolidCraft" }));
        }
        if linked.iter().flat_map(|l| l.as_array()).flatten().any(|l| !l.is_null()) {
            expressions.insert("limits".into(), json!(linked));
        }
        if !expressions.is_empty() {
            joint["exprs"] = Value::Object(expressions);
            rows.extend(p.joint.parameters.iter().cloned());
            follow.push((out.len(), ask.command));
        }
        if p.joint.suppressed {
            joint["suppressed"] = json!(true);
        }
        ids.entry((p.design, p.joint.id)).or_insert((next, ask.of, values));
        written.push(json!({ "name": name, "type": joint["kind"], "suppressed": p.joint.suppressed }));
        joint["id"] = json!(next);
        joint["name"] = json!(name);
        next += 1;
        out.push(joint);
    }
    let mut links = Vec::new();
    let mut links_left = 0;
    for (design, link) in &assembly.links {
        let end = |k: usize| {
            let (id, of, values) = ids.get(&(*design, link.joints[k]))?;
            let joint = &assembly.joints[*of].joint;
            let slot = joint.free.iter().position(|f| f.as_ref().is_some_and(|f| f.id == link.free[k]))?;
            let at = layout(joint).2.iter().position(|s| *s == slot)?;
            Some((*id, at, values[at]))
        };
        match (end(0), end(1)) {
            (Some((a, ia, va)), Some((b, ib, vb))) if a != b => {
                let ratio = link.by[1] / link.by[0];
                links.push(json!({ "a": a, "ia": ia, "b": b, "ib": ib, "ratio": ratio, "offset": vb - ratio * va }));
            }
            _ => links_left += 1,
        }
    }
    // the parameters the joints name, and those these name
    let mut seen: BTreeSet<String> = BTreeSet::new();
    rows.retain(|r| r["name"].as_str().is_some_and(|n| seen.insert(n.to_string())));
    let mut used: BTreeSet<String> = out.iter().flat_map(|j| words(&j["exprs"])).collect();
    while let Some(more) = rows.iter().filter(|r| r["name"].as_str().is_some_and(|n| used.contains(n))).flat_map(|r| words(&r["expr"])).find(|w| seen.contains(w) && !used.contains(w)) {
        used.insert(more);
    }
    rows.retain(|r| r["name"].as_str().is_some_and(|n| used.contains(n)));
    if !follow.is_empty() {
        if let Err(why) = followed(&follow, &out, &rows, json, host) {
            follow.iter().for_each(|(k, _)| {
                out[*k].as_object_mut().map(|j| j.remove("exprs"));
            });
            rows.clear();
            about["fixed"] = json!({ "count": follow.len(), "why": why });
        }
    }
    let known: BTreeSet<String> = json["params"].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str().map(str::to_string)).collect();
    rows.retain(|r| r["name"].as_str().is_some_and(|n| !known.contains(n)));
    if !rows.is_empty() {
        match json["params"].as_array_mut() {
            Some(all) => all.extend(rows),
            None => json["params"] = json!(rows),
        }
    }
    if !out.is_empty() {
        json["assembly"]["joints"] = json!(out);
    }
    about["links"] = json!(links.len());
    if !links.is_empty() {
        json["assembly"]["links"] = json!(links);
    }
    about["group"] = json["assembly"]["rigid_groups"][0]["name"].clone();
    about["written"] = json!(written);
    about["left"] = left.into_iter().map(|(name, why)| json!({ "name": name, "why": why })).collect();
    about["limits"] = json!(limits);
    about["links_left"] = json!(links_left);
    about
}

/// Every name in the texts of `v`.
fn words(v: &Value) -> Vec<String> {
    match v {
        Value::String(text) => crate::history::words(text).into_iter().map(str::to_string).collect(),
        Value::Array(all) => all.iter().flat_map(words).collect(),
        Value::Object(all) => all.values().flat_map(words).collect(),
        _ => Vec::new(),
    }
}

/// Whether the joints of `out` that `follow` names hold on their stand-ins with their numbers
/// given by the parameters `rows`, as SolidCraft reads them.
fn followed(follow: &[(usize, Value)], out: &[Value], rows: &[Value], json: &Value, host: Option<&mut (dyn Host + '_)>) -> Result<(), String> {
    let commands: Vec<Value> = follow.iter().map(|f| f.1.clone()).collect();
    let mut proof = saved::proof(&commands, json);
    let joints = proof.design["assembly"]["joints"].as_array_mut().filter(|j| j.len() == follow.len()).ok_or("a joint has no stand-in")?;
    for (stand_in, (k, _)) in joints.iter_mut().zip(follow) {
        for key in ["limits", "exprs", "suppressed"] {
            if !out[*k][key].is_null() {
                stand_in[key] = out[*k][key].clone();
            }
        }
    }
    proof.design["params"] = json!(rows);
    let measured = host.ok_or("SolidCraft was not asked")?.settle(&proof.design)?;
    match saved::held(&proof, &measured)?.iter().all(|held| *held) {
        true => Ok(()),
        false => Err("SolidCraft works out another value from an expression".into()),
    }
}

fn counted(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// The names in `list`, those of one `why` together.
fn listed(list: &[Value]) -> String {
    let mut by: Vec<(&str, Vec<&str>)> = Vec::new();
    for v in list {
        let (why, name) = (v["why"].as_str().unwrap_or_default(), v["name"].as_str().unwrap_or_default());
        match by.iter_mut().find(|b| b.0 == why) {
            Some(b) => b.1.push(name),
            None => by.push((why, vec![name])),
        }
    }
    let names = |all: &[&str]| {
        let more = if all.len() > NAMED { format!(" and {} more", all.len() - NAMED) } else { String::new() };
        format!("{}{more}", all[..all.len().min(NAMED)].join(", "))
    };
    by.iter().map(|(why, all)| if why.is_empty() { names(all) } else { format!("{}: {why}", names(all)) }).collect::<Vec<_>>().join("; ")
}

/// The report's items for what [`apply`] did: (severity, title, subject, message, code).
pub fn items(about: &Value) -> Vec<(&'static str, &'static str, String, String, &'static str)> {
    let mut out = Vec::new();
    let list = |key: &str| about[key].as_array().cloned().unwrap_or_default();
    let written = list("written");
    if !written.is_empty() {
        let off = written.iter().filter(|j| j["suppressed"] == true).count();
        let off = if off > 0 { format!(". Suppressed, as in Fusion: {off}") } else { String::new() };
        let links = match about["links"].as_u64().unwrap_or(0) {
            0 => String::new(),
            n => format!(", with {}", counted(n as usize, "motion link")),
        };
        let group = about["group"].as_str().map(|g| format!(". The rigid group \"{g}\" holds every part where the file places it: delete it to move the parts by their joints and the joints' parameters")).unwrap_or_default();
        out.push(("info", "Fusion joints", counted(written.len(), "joint"), format!("The joints are SolidCraft joints{links}: {}{off}{group}", listed(&written)), "joint"));
    }
    let left = list("left");
    if !left.is_empty() {
        out.push(("dropped", "Joint not imported", counted(left.len(), "joint"), format!("The parts stand where the file places them. {}", listed(&left)), "joint-not-imported"));
    }
    let limits = list("limits");
    if !limits.is_empty() {
        out.push(("degraded", "Joint without a limit", counted(limits.len(), "limit"), format!("The joint is written without the limit. {}", listed(&limits)), "joint-limits"));
    }
    let fixed = &about["fixed"];
    if let Some(n) = fixed["count"].as_u64() {
        out.push(("degraded", "Joint without its parameters", counted(n as usize, "joint"), format!("The offsets, angles and limits are the numbers of the file and follow no parameter: {}", fixed["why"].as_str().unwrap_or_default()), "joint-fixed"));
    }
    let links = about["links_left"].as_u64().unwrap_or(0) as usize;
    if links > 0 {
        out.push(("dropped", "Motion link not imported", counted(links, "motion link"), "A joint it links is not in the design, or it links two motions of one joint".to_string(), "joint-link"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SolidCraft that leaves every stand-in where the design places it, but for those named.
    struct Still {
        moved: Vec<&'static str>,
        asked: Vec<Value>,
    }

    impl Host for Still {
        fn look(&mut self, _: &mut dyn FnMut(&mut dyn std::io::Write) -> std::io::Result<()>) -> Result<Value, String> {
            Err("not asked".into())
        }

        fn cancelled(&mut self) -> bool {
            false
        }

        fn settle(&mut self, design: &Value) -> Result<Value, String> {
            self.asked.push(design.clone());
            let number = |v: &Value| v.as_f64().unwrap();
            let centre = |f: &Value| -> Value {
                let o = design["occurrences"].as_array().unwrap().iter().find(|o| o["component"] == f["component"]).unwrap();
                let at: Vec<f64> = ["x", "y", "z"].iter().enumerate().map(|(k, key)| f["corner"].get(k).or(f["corner"].get(key)).map(|v| v.as_f64().or(v.as_str().and_then(|t| t.parse().ok())).unwrap()).unwrap() + 0.5).collect();
                let m = &o["transform"];
                let out: Vec<f64> = (0..3).map(|i| (0..3).map(|j| number(&m[j][i]) * at[j]).sum::<f64>() + number(&m[3][i])).collect();
                let off = if self.moved.contains(&o["name"].as_str().unwrap()) { 1.0 } else { 0.0 };
                json!([out[0] + off, out[1], out[2]])
            };
            Ok(json!({ "bodies": design["features"].as_array().unwrap().iter().map(|f| json!({ "name": f["name"], "center_of_mass": centre(f) })).collect::<Vec<_>>() }))
        }
    }

    fn opened(name: &str, moved: &[&'static str]) -> (Value, Value, Vec<Value>) {
        let path = format!("{}/../../tests/fixtures/fusion/joints/{name}.f3d", env!("CARGO_MANIFEST_DIR"));
        let read = crate::import::read(&std::fs::read(path).unwrap(), name).unwrap();
        let main = read.plan.components.first().map(|c| c.design);
        let mut written = read.write();
        let mut host = Still { moved: moved.to_vec(), asked: Vec::new() };
        let about = apply(&mut written.json, &written.assembly, main, Some(&mut host));
        (written.json, about, host.asked)
    }

    fn close(v: &Value, want: f64) {
        assert!((v.as_f64().unwrap() - want).abs() < 1e-9, "{v} {want}");
    }

    #[test]
    fn a_limit_with_both_ends_is_kept() {
        let (json, about, _) = opened("limits", &[]);
        let j = &json["assembly"]["joints"][0];
        assert_eq!((&j["kind"], &j["name"]), (&json!("cylindrical"), &json!("Cylindrical 1")));
        close(&j["values"][1], 3.0);
        close(&j["limits"][0][0], -0.3);
        assert_eq!(j["limits"][1], Value::Null);
        assert_eq!(j["exprs"]["limits"], json!([["d11", null], [null, null]]));
        assert_eq!(about["limits"].as_array().unwrap().len(), 1);
        // of its limits' parameters the one that is used
        let names: Vec<&str> = json["params"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str()).collect();
        assert_eq!(names, ["d11"]);
    }

    #[test]
    fn an_offset_and_an_angle_follow_their_parameters_and_links_their_ratio() {
        let (json, about, asked) = opened("linked", &[]);
        let j = &json["assembly"]["joints"][0];
        assert_eq!(j["name"], "Arm hinge");
        assert_eq!(j["exprs"], json!({ "offset": "d14", "angle": "d11" }));
        close(&j["offset"], 6.0);
        close(&j["angle"], 25f64.to_radians());
        let names: Vec<(&str, &str)> = json["params"].as_array().unwrap().iter().filter_map(|p| Some((p["name"].as_str()?, p["expr"].as_str()?))).collect();
        assert_eq!(names, [("gap", "3 mm"), ("turn", "25 deg"), ("d11", "turn"), ("d14", "gap * 2")]);
        let link = &json["assembly"]["links"][0];
        assert_eq!((&link["a"], &link["b"]), (&j["id"], &json["assembly"]["joints"][1]["id"]));
        close(&link["ratio"], 1.0);
        assert_eq!(about["links"], 1);
        // the second look has the expressions
        assert_eq!(asked.len(), 2);
        assert_eq!(asked[1]["assembly"]["joints"][0]["exprs"]["offset"], "d14");
        assert!(json["assembly"]["rigid_groups"][0]["members"].as_array().unwrap().len() > 1);
    }

    #[test]
    fn a_ground_a_group_and_a_suppressed_joint_are_carried_over() {
        let (json, about, asked) = opened("kinds", &[]);
        let joints = json["assembly"]["joints"].as_array().unwrap();
        let told: Vec<(&str, &str, bool)> = joints.iter().map(|j| (j["name"].as_str().unwrap(), j["kind"].as_str().unwrap(), j["suppressed"] == true)).collect();
        assert_eq!(told, [("Revolute 1", "revolute", false), ("Slider 2", "slider", false), ("Ball 3", "ball", true), ("Rigid Group 4", "rigid", false)]);
        assert_eq!((&about["grounded"], &about["left"]), (&json!(1), &json!([])), "{about}");
        // the suppressed one is not solved
        assert_eq!(asked[0]["assembly"]["joints"].as_array().unwrap().len(), 3);
        let ids: BTreeSet<u64> = joints.iter().map(|j| j["id"].as_u64().unwrap()).collect();
        assert_eq!(ids.len(), 4);
    }

    #[test]
    fn a_joint_of_a_part_that_moves_is_left_out_by_name() {
        let (json, about, _) = opened("nested", &[]);
        assert_eq!(json["assembly"]["joints"].as_array().unwrap().len(), 3);
        let (json, about_moved, _) = opened("nested", &["o1"]);
        let left = about_moved["left"].as_array().unwrap();
        assert!(!left.is_empty());
        assert_eq!(json["assembly"]["joints"].as_array().map_or(0, Vec::len) + left.len(), 3);
        assert_eq!((items(&about).len(), items(&about_moved).iter().filter(|i| i.4 == "joint-not-imported").count()), (1, 1));
    }

    #[test]
    fn a_turn_is_brought_between_its_limits() {
        let limit = |value: f64| Some(Limit { value, parameter: None });
        let free = |min, max| Freedom { id: 2, min, max };
        assert_eq!(ends(&free(None, None), true, 9.0), Ok(None));
        assert_eq!(ends(&free(limit(3.0), limit(4.0)), true, 3.5 - std::f64::consts::TAU), Ok(Some([3.0 - std::f64::consts::TAU, 4.0 - std::f64::consts::TAU])));
        assert!(ends(&free(limit(3.0), limit(4.0)), false, 5.0).is_err());
        assert!(ends(&free(limit(3.0), None), true, 3.5).is_err());
    }

    #[test]
    fn a_frame_that_was_moved_gives_back_what_moved_it() {
        let (sin, cos) = 0.5f64.sin_cos();
        let frame: Matrix = [[0.0, 0.0, 1.0, 4.0], [1.0, 0.0, 0.0, 5.0], [0.0, 1.0, 0.0, 6.0], [0.0, 0.0, 0.0, 1.0]];
        let times = |m: &Matrix| -> Matrix { std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| frame[i][k] * m[k][j]).sum())) };
        let alike = [[cos, -sin, 0.0, 0.0], [sin, cos, 0.0, 0.0], [0.0, 0.0, 1.0, 7.0], [0.0, 0.0, 0.0, 1.0]];
        let against = [[cos, sin, 0.0, 0.0], [sin, -cos, 0.0, 0.0], [0.0, 0.0, -1.0, 7.0], [0.0, 0.0, 0.0, 1.0]];
        for (by, flip) in [(alike, true), (against, false)] {
            let (offset, angle, side) = moved(&times(&by), &frame).unwrap();
            assert!((offset - 7.0).abs() < 1e-12 && (angle - 0.5).abs() < 1e-12 && side == flip);
        }
        let mut aside = alike;
        aside[0][3] = 1.0;
        assert_eq!(moved(&times(&aside), &frame), None);
    }
}
