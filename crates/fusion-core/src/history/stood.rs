//! A feature that is not built here stands as what it did to the solids: the bodies the file
//! keeps from before it and from after it (docs/fusion/MAPPING.md "A feature that stands as its
//! result").

use super::*;
use std::cell::{OnceCell, RefCell};

/// How a feature's result is put into a body: the pieces of what it took away, which are cut from
/// the body, and of what it added, which are joined to it, each by what SolidCraft puts behind the
/// name of the first. With neither the stored body takes the body's place.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Way {
    pub cut: Vec<String>,
    pub join: Vec<String>,
}

/// A body as the file keeps it from one step of its history.
#[derive(Debug, Clone, PartialEq)]
pub struct Stored {
    /// Its record in the blob, the same through all steps, and the key the design lists it by.
    pub record: usize,
    pub key: Option<i32>,
    /// As STEP.
    pub text: Rc<str>,
    /// Of a surface body its open shells and faces.
    pub surfaces: [usize; 2],
    /// Of a surface body points on its edges, mm, and the surface of each of its faces.
    pub around: Vec<[f64; 3]>,
    pub on: Vec<Surface>,
}

/// The steps of the history behind the bodies of one blob, the oldest first.
#[derive(Debug, Clone, PartialEq)]
pub struct Trail {
    pub blob: usize,
    /// The features each step is of ([`makers_of_steps`]).
    pub makers: Vec<Vec<u64>>,
    /// The records of the bodies after each step.
    pub bodies: Vec<BTreeSet<usize>>,
    /// The design's body objects by the keys it lists them by.
    pub keys: BTreeMap<u64, u64>,
}

/// The features that stand as their results, by their objects: whether whole bodies take the
/// place of those they changed, and why they are not built.
pub type Stands = BTreeMap<u64, (bool, String)>;

/// Reading one component with features that stand as their results.
pub struct Standing<'a> {
    pub component: Option<u64>,
    pub features: RefCell<Stands>,
    pub data: Rc<Vec<u8>>,
    /// Which way gives the second body from the first.
    pub way: RefCell<&'a mut dyn FnMut(&Stored, &Stored) -> Way>,
    pub trails: OnceCell<Vec<Trail>>,
}

/// What a feature did: the bodies before it and after it, and the steps' records of them.
pub(super) struct Result_ {
    pub trail: usize,
    pub before: Vec<Stored>,
    pub after: Vec<Stored>,
}

impl Trail {
    /// The one of the design's records `among` that is of the stored body `body` by its key.
    pub(super) fn record(&self, design: &Design, body: &Stored, among: &[u64]) -> Option<u64> {
        let object = self.keys.get(&u64::try_from(body.key?).ok()?)?;
        let mut of = among.iter().filter(|r| body_record(design, **r).is_some_and(|b| b.0 == *object));
        of.next().copied().filter(|_| of.next().is_none())
    }
}

impl Standing<'_> {
    pub(super) fn holds(&self, f: u64) -> bool {
        self.features.borrow().contains_key(&f)
    }

    /// Lets the feature the reading was refused at stand as its result, or every feature of a kind
    /// that is not read; false: there is none more.
    pub(super) fn add(&self, design: &Design, list: &[u64], at: Option<u64>, why: &Refusal) -> bool {
        let mut features = self.features.borrow_mut();
        let new: Vec<u64> = match at {
            Some(f) => vec![f],
            None if why.code == "feature-kind" => list.iter().copied().filter(|f| !is_read(design.group(*f)) && !failed(design, *f)).collect(),
            None => Vec::new(),
        };
        let had = features.len();
        for f in new {
            let message = match at {
                Some(_) => why.message.clone(),
                None => "its kind is not read yet".into(),
            };
            features.entry(f).or_insert((false, message));
        }
        features.len() > had
    }

    pub(super) fn trails(&self) -> &[Trail] {
        self.trails.get_or_init(|| crate::trails(&self.data))
    }

    /// Of each feature of `list` that a step is of the blob and the step that holds the bodies
    /// after it.
    pub(super) fn course(&self, design: &Design, list: &[u64]) -> Vec<(u64, usize, usize)> {
        let of = |f: &u64| self.trails().iter().find_map(|t| Some((*f, t.blob, steps_of(design, t, list, *f)?[1])));
        list.iter().filter_map(of).collect()
    }

    /// A point on the one piece the Trim `f` of `list` leaves of the surface body `body`, cut by
    /// the surface body `tool` (their records): of those on the edges of what is left the one
    /// farthest from the faces of the tool.
    pub(super) fn kept_piece(&self, design: &Design, list: &[u64], f: u64, body: u64, tool: u64) -> Option<[f64; 3]> {
        let result = self.result(design, list, f).ok()??;
        let trail = &self.trails()[result.trail];
        let of = |all: &[Stored], record: u64| all.iter().position(|b| trail.record(design, b, &[body, tool]) == Some(record));
        let (tool, left) = (&result.before[of(&result.before, tool)?], &result.after[of(&result.after, body)?]);
        let off = |p: &[f64; 3]| tool.on.iter().map(|s| s.distance(*p)).try_fold(f64::MAX, |least, d| Some(least.min(d?)));
        let far = left.around.iter().filter_map(|p| Some((off(p)?, *p))).max_by(|a, b| a.0.total_cmp(&b.0));
        far.filter(|(d, _)| left.surfaces[0] == 1 && !tool.on.is_empty() && *d > 0.01).map(|(_, p)| p)
    }

    /// The bodies before and after the feature `f` of `list`; none: no step is of it.
    pub(super) fn result(&self, design: &Design, list: &[u64], f: u64) -> std::result::Result<Option<Result_>, String> {
        let Some((trail, steps)) = self.trails().iter().enumerate().find_map(|(k, t)| Some((k, steps_of(design, t, list, f)?))) else { return Ok(None) };
        let blob = self.trails()[trail].blob;
        let mut read = crate::bodies_at(&self.data, blob, &steps)?;
        let after = read.pop().unwrap_or_default();
        let before = read.pop().unwrap_or_default();
        Ok(Some(Result_ { trail, before, after }))
    }
}

/// The steps of `trail`, counted from 1, that hold the bodies before the feature `f` and after it:
/// a step no feature of `list` is named by goes with the one before it, but for as many as there
/// are features behind it that leave no name.
fn steps_of(design: &Design, trail: &Trail, list: &[u64], f: u64) -> Option<[usize; 2]> {
    let of = |k: usize| trail.makers[k].iter().filter(|m| list.contains(m)).copied().collect::<Vec<u64>>();
    let first = (0..trail.makers.len()).find(|k| of(*k).contains(&f))?;
    let mut last = first;
    while last + 1 < trail.makers.len() && of(last + 1).iter().all(|m| *m == f) {
        last += 1;
    }
    let mut empty = (first + 1..=last).rev().take_while(|k| of(*k).is_empty()).count();
    // the features that leave no name on a face
    let place = list.iter().position(|g| *g == f)?;
    let named = |g: &u64| trail.makers.iter().any(|m| m.contains(g));
    let silent = list[place + 1..].iter().take_while(|g| !named(g)).filter(|g| [MOVE, MOVE_BODY, ALIGN, REMOVE_BODY, TESSELLATE].contains(&design.group(**g)) && !failed(design, **g)).count();
    empty = empty.min(silent);
    last -= empty;
    let mut before = first;
    // the cells a BoundaryFill makes and takes back stand in front of its own step
    while design.group(f) == BOUNDARY_FILL && before > 1 && of(before - 1).is_empty() {
        before -= 1;
    }
    Some([before, last + 1])
}

/// The features that put `after` in the place of `before` in the body `target`, `label` the
/// feature's name. `unique` gives each its own name.
pub(crate) fn written(way: &Way, target: &str, label: &str, before: &Stored, after: &Stored, unique: &mut dyn FnMut(String) -> String) -> Vec<Feature> {
    let mut out = Vec::new();
    let brought = |out: &mut Vec<Feature>, name: String, of: &Stored| {
        out.push(Feature::Stored { name: name.clone(), named: name.clone(), step: of.text.clone(), surfaces: of.surfaces });
        name
    };
    if way == &Way::default() {
        out.push(Feature::Remove { name: unique(format!("{label} (before)")), body: target.to_string() });
        out.push(Feature::Stored { name: unique(label.to_string()), named: target.to_string(), step: after.text.clone(), surfaces: after.surfaces });
        return out;
    }
    let mut parts: Vec<(&'static str, Vec<String>)> = Vec::new();
    for (operation, what, pieces, one, less) in [("cut", "taken away", &way.cut, ("before", before), ("after", after)), ("join", "added", &way.join, ("after", after), ("before", before))] {
        if pieces.is_empty() {
            continue;
        }
        let (first, second) = (unique(format!("{label} ({})", one.0)), unique(format!("{label} ({})", less.0)));
        let (one, less) = (brought(&mut out, first, one.1), brought(&mut out, second, less.1));
        out.push(Feature::Combine { name: unique(format!("{label} ({what})")), operation: "cut", target: one.clone(), tools: vec![less], keep: false });
        parts.push((operation, pieces.iter().map(|p| format!("{one}{p}")).collect()));
    }
    for (operation, tools) in parts {
        out.push(Feature::Combine { name: unique(label.to_string()), operation, target: target.to_string(), tools, keep: false });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(stands: &[(u64, bool)], way: &mut dyn FnMut(&Stored, &Stored) -> Way) -> History {
        read_of("filvarm", stands, way)
    }

    fn read_of(name: &str, stands: &[(u64, bool)], way: &mut dyn FnMut(&Stored, &Stored) -> Way) -> History {
        let data = std::fs::read(format!("{}/../../tests/fixtures/fusion/features/{name}.f3d", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let features: Stands = stands.iter().map(|(f, whole)| (*f, (*whole, "a reason".to_string()))).collect();
        let stand = Standing { component: None, features: features.into(), data: data.clone().into(), way: way.into(), trails: Default::default() };
        of_design_with(&data, Some(&stand)).unwrap().pop().unwrap().1.unwrap()
    }

    fn kinds(h: &History) -> Vec<String> {
        h.written(1, 1).iter().map(|f| f["type"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn a_feature_stands_as_what_it_took_away() {
        let mut asked = 0;
        let h = read(&[(282, false)], &mut |was, is| {
            asked += 1;
            assert_ne!(was.text, is.text);
            Way { cut: vec!["".into(), " (2)".into()], join: vec![] }
        });
        assert_eq!((asked, kinds(&h)), (1, ["sketch", "extrude", "import", "import", "combine", "combine"].map(String::from).to_vec()));
        let written = h.written(1, 1);
        let body = &written[1]["body_names"][0];
        assert_eq!((&written[5]["target"], &written[5]["operation"]), (body, &json!("cut")));
        assert_eq!(written[5]["tools"].as_array().unwrap().len(), 2);
        // one folder with the feature's name
        assert_eq!(h.groups.last().map(|g| (g.object, g.features.len())), Some((282, 4)));
        assert_eq!(h.losses.iter().filter(|l| l.code == "stored-step").count(), 1);
        assert_eq!(h.stood.keys().collect::<Vec<_>>(), [&282]);
    }

    #[test]
    fn a_whole_body_takes_the_name_of_the_one_it_stands_for() {
        let h = read(&[(282, true)], &mut |_, _| panic!("not asked"));
        assert_eq!(kinds(&h), ["sketch", "extrude", "remove", "import"]);
        let written = h.written(1, 1);
        assert_eq!((&written[2]["bodies"], &written[3]["body_names"]), (&written[1]["body_names"], &written[1]["body_names"]));
    }

    /// The Extend of a surface, made to stand: the surface body as the file keeps it takes the
    /// place of the shorter one, and the history holds one surface body, not none.
    #[test]
    fn a_surface_body_stands_as_its_result() {
        let h = read_of("extend", &[(279, false)], &mut |_, _| panic!("not asked"));
        assert_eq!(kinds(&h), ["sketch", "surface_extrude", "remove", "import"]);
        assert_eq!(h.surfaces(), [1, 1]);
    }

    /// Which piece of a surface a Trim leaves only the stored step tells.
    #[test]
    fn a_trim_keeps_the_piece_the_step_behind_it_has() {
        let written = read_of("trim", &[], &mut |_, _| panic!("not asked")).written(1, 1);
        let trim = written.last().unwrap();
        assert_eq!(trim["type"], "surface_trim");
        assert!(trim["tool_body"].is_string() && trim["tool_body"] != trim["body"] && trim["keep"].is_array(), "{trim}");
    }

    #[test]
    fn each_step_is_told_by_the_feature_it_is_of() {
        let h = read(&[], &mut |_, _| panic!("not asked"));
        assert_eq!(kinds(&h), ["sketch", "extrude", "fillet"]);
        assert_eq!(h.course.iter().map(|c| (c.0, c.2)).collect::<Vec<_>>(), [(243, 2), (282, 3)]);
    }
}
