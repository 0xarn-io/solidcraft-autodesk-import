//! The fillets of another size than one radius: by the chord, or of a radius that changes
//! along their edge (docs/fusion/FORMAT.md "Fillet", "The set as a whole").

use super::*;

/// What the size of a fillet is.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Round {
    /// Its radius.
    #[default]
    Plain,
    /// The width of the round, from edge to edge.
    Chord,
    /// The radius at the end `start` of its edge; the radius at the other, and those between:
    /// the part of the way there and the radius.
    Changing { start: [f64; 3], end: String, between: Vec<(f64, String)> },
}

impl Round {
    /// The expressions of its sizes beside the first.
    pub(super) fn sizes(&mut self) -> Vec<&mut String> {
        match self {
            Round::Changing { end, between, .. } => std::iter::once(end).chain(between.iter_mut().map(|b| &mut b.1)).collect(),
            Round::Plain | Round::Chord => Vec::new(),
        }
    }

    /// As SolidCraft saves it; the fillet of one radius says nothing.
    pub(super) fn style(&self) -> Option<Value> {
        match self {
            Round::Plain => None,
            Round::Chord => Some(json!({ "type": "chord" })),
            Round::Changing { start, end, between } => {
                let mut style = json!({ "type": "variable", "radius2": end, "start": start });
                // Fusion's radius runs smoothly through those between
                if !between.is_empty() {
                    style["mid"] = json!(between);
                    style["smooth"] = json!(true);
                }
                Some(style)
            }
        }
    }
}

/// An edge set of the class version 10 whose size is not one radius.
#[derive(Debug, PartialEq)]
pub(super) struct Shaped {
    pub edges: Option<u64>,
    pub faces: Option<u64>,
    /// Whether the byte of the tangent chain is 0.
    pub no_chain: bool,
    /// The item of the chord's length.
    pub chord: Option<u64>,
    /// The items of the places between the ends, and of the radii: the start's, the end's, and
    /// those between.
    pub places: Vec<u64>,
    pub radii: Vec<u64>,
}

/// The edge set `id` read whole; `None`: another layout, or one of one radius.
pub(super) fn shaped(design: &Design, id: u64) -> Option<Shaped> {
    if design.class_version(id) != 10 {
        return None;
    }
    let d = design.bytes(id);
    let mut c = Cursor { d, p: structure::header(d, id)?.1 };
    let lead = c.take(9)?;
    // which kind it is: a chord, else a radius all along, else one that changes
    let (by_chord, even) = (lead[3] == 1, lead[4] == 1);
    if lead[..3] != [0; 3] || lead[3] > 1 || lead[4] > 1 || lead[5..7] != [0; 2] || lead[7] > 1 || lead[8] != 0 {
        return None;
    }
    let one = |c: &mut Cursor, group: &str| match design.reference(c)? {
        Ref::Null => Some(None),
        r => r.id().filter(|i| design.group(*i) == group).map(Some),
    };
    let (chord, edges) = (one(&mut c, ITEM)?, one(&mut c, PROFILE)?);
    if c.take(7)? != [0; 7] {
        return None;
    }
    let list = |c: &mut Cursor| -> Option<Vec<u64>> {
        let n = c.count(1)?;
        (0..n).map(|_| design.reference(c)?.id().filter(|i| design.group(*i) == ITEM)).collect()
    };
    let (places, none, radii) = (list(&mut c)?, list(&mut c)?, list(&mut c)?);
    let faces = one(&mut c, PROFILE)?;
    if c.take(3)? != [0; 3] || !none.is_empty() || one(&mut c, ITEM)?.is_some() {
        return None;
    }
    let known = match (by_chord, even) {
        (true, false) => chord.is_some() && radii.is_empty() && places.is_empty(),
        (false, false) => chord.is_none() && radii.len() == places.len() + 2,
        _ => false,
    };
    known.then_some(Shaped { edges, faces, no_chain: lead[7] == 0, chord, places, radii })
}

/// Where the one edge the holder `holder` names starts, mm; `None`: several, or not read.
pub(super) fn start_of(design: &Design, holder: u64) -> Option<[f64; 3]> {
    let [selection] = held(design, holder)?[..] else { return None };
    let [copy] = selection_copies(design, selection, false)?[..] else { return None };
    edge_at(design, selection, copy, 0.0).ok().map(|(at, _)| at.map(num))
}
