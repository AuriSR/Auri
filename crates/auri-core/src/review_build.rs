//! Looking at a window for flat review: which objects are on screen, and
//! what each of them shows where.
//!
//! The rules for what counts follow Orca's flat review. Objects are walked
//! from the window down while they are showing and inside the rectangle of
//! the window; a control whose inside is only decoration stands for all of
//! it; a container that says nothing but what the objects in it say is left
//! out. The walk is bounded in objects and in time, and says when it had to
//! stop early.
//!
//! How well a piece is placed depends on what its object answers (the
//! fidelity tiers of docs/developer/cursors-and-text.md): text that says where its lines are is cut
//! into the lines that are visible; text that does not is taken line by line
//! in the rectangle of its object; an object without text gives its name.

use super::model::{cluster, Kind, Model, Piece};
use super::text::{lines_by_break, visible_lines, Lines};
use auri_ax::{AxError, AxResult, NodeId, Outline, Provider, Rect, Role, Snapshot, State};
use auri_rules::{present, Context, Fragment, Lexicon, Reason, Settings, StateWord};
use futures_util::future::join_all;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;
use tokio::time::Instant as Tick;

/// Objects looked at for one picture of a window.
pub(super) const MAX_NODES: usize = 1500;
/// How long looking at a window may take.
pub(super) const BUILD_BUDGET: Duration = Duration::from_millis(1500);
/// How much of that finding the objects may take; the rest is for what they show.
const WALK_BUDGET: Duration = Duration::from_millis(1000);
/// How deep below the window objects are looked at.
const MAX_DEPTH: usize = 64;
/// Objects asked at once. Every question is a round trip to the application,
/// and one after the other they are what the user waits for; more than a few
/// together are more than an application answers within one deadline.
const AT_ONCE: usize = 4;
/// A window whose rectangle is not known is cut at nothing smaller than this.
const EVERYWHERE: Rect = Rect::new(-1_000_000, -1_000_000, 2_000_000, 2_000_000);

/// The words pieces are made with: what a role and a state are called.
pub(in crate::core) struct Wording<'a> {
    pub lexicon: &'a Lexicon,
    pub settings: &'a Settings,
}

/// An object that is on screen, and the rectangle what it shows is cut at.
pub(super) struct Found {
    pub outline: Outline,
    pub clip: Rect,
}

/// An application that does not answer ends the look; anything else an
/// object fails at only costs that object.
pub(super) fn soft<T>(answer: AxResult<T>) -> Result<Option<T>, AxError> {
    match answer {
        Ok(value) => Ok(Some(value)),
        Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
        Err(_) => Ok(None),
    }
}

/// True for a control whose inside is decoration: it stands for all of it.
fn is_leaf(o: &Outline) -> bool {
    match o.role {
        Role::Button
        | Role::ToggleButton
        | Role::CheckBox
        | Role::RadioButton
        | Role::Switch
        | Role::Image
        | Role::Slider
        | Role::ProgressBar
        | Role::LevelBar
        | Role::ScrollBar
        | Role::Separator => true,
        // Closed, they show one thing; open, what is inside them is on screen.
        Role::ComboBox | Role::Menu => !o.states.contains(State::Expanded),
        Role::Link | Role::Label => !o.name.trim().is_empty(),
        _ => false,
    }
}

fn regular(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Finding the objects of a window that are on screen.
struct Walk<'a, P: Provider> {
    provider: &'a P,
    deadline: Tick,
    nodes: usize,
    partial: bool,
    parents: HashMap<NodeId, NodeId>,
    /// What is scrolled out of view is looked at too, and all of this object
    /// (the document read in browse mode) is taken for one.
    whole: Option<Option<&'a NodeId>>,
}

/// The objects found under one object, and that object's name when it is on screen.
type Collected = Result<(Vec<Found>, Option<String>), AxError>;

impl<P: Provider> Walk<'_, P> {
    /// True when no more objects may be looked for: the picture is then not whole.
    fn spent(&mut self) -> bool {
        let spent = self.nodes >= MAX_NODES || Tick::now() >= self.deadline;
        self.partial |= spent;
        spent
    }

    /// What the objects inside an object say of themselves, asked together.
    /// The bounds of the look are tested before they are asked: only as many
    /// as may still be looked at are, from the first on, and when that is
    /// not all of them the picture is not whole.
    async fn ask(&mut self, nodes: &[NodeId], depth: usize) -> Vec<AxResult<Outline>> {
        let allowed = if depth > MAX_DEPTH || self.spent() { 0 } else { MAX_NODES - self.nodes };
        let asked = &nodes[..nodes.len().min(allowed)];
        self.partial |= asked.len() < nodes.len();
        self.nodes += asked.len();
        let provider = self.provider;
        join_all(asked.iter().map(|node| provider.outline(node))).await
    }

    /// What is found at an object and inside it, from what the object said of itself.
    fn collect<'b>(&'b mut self, o: Outline, clip: Rect, depth: usize, root: bool) -> Pin<Box<dyn Future<Output = Collected> + Send + 'b>> {
        Box::pin(async move {
            if !root && !(o.states.contains(State::Showing) && o.states.contains(State::Visible)) {
                return Ok((Vec::new(), None));
            }
            // An object that does not say where it is may still hold objects that do.
            let visible = match o.rect {
                _ if self.whole.is_some() => clip,
                Some(rect) => match rect.intersection(&clip) {
                    Some(visible) => visible,
                    None => return Ok((Vec::new(), None)),
                },
                None => clip,
            };
            self.partial |= o.more_children;
            let name = regular(&o.name);
            if !root && (is_leaf(&o) || self.whole.flatten() == Some(&o.node)) {
                return Ok((vec![Found { outline: o, clip }], Some(name)));
            }
            let inside = if o.clips { visible } else { clip };
            let (mut found, mut names) = (Vec::new(), Vec::new());
            for together in o.children.chunks(AT_ONCE) {
                let mut answers = self.ask(together, depth + 1).await.into_iter();
                // Each with all that is inside it before the next: the order of the window.
                for child in together {
                    self.parents.insert(child.clone(), o.node.clone());
                    let Some(answer) = answers.next() else { continue };
                    let Some(outline) = soft(answer)? else { continue };
                    let (below, child_name) = self.collect(outline, inside, depth + 1, false).await?;
                    if !below.is_empty() {
                        names.extend(child_name.filter(|n| !n.is_empty()));
                    }
                    found.extend(below);
                }
            }
            // A container that says what the objects in it say is not said too.
            let repeats = !found.is_empty() && !name.is_empty() && (names.contains(&name) || (!o.has_text && names.join(" ") == name));
            let says = !name.is_empty() || o.has_text;
            let alone = found.is_empty() && o.states.contains(State::Focusable);
            if (says && !repeats) || alone {
                found.insert(0, Found { outline: o, clip });
            }
            Ok((found, Some(name)))
        })
    }
}

/// Reading what one object shows. Each object has its own, so that a few of
/// them can be read at once: it knows when the time of the whole look is
/// over, and says by itself when it could not read all there is.
pub(super) struct Reading<'a, P: Provider> {
    pub provider: &'a P,
    deadline: Tick,
    pub partial: bool,
}

impl<P: Provider> Reading<'_, P> {
    /// True when the time for the whole look is over: the picture is then not whole.
    pub(super) fn late(&mut self) -> bool {
        let late = Tick::now() >= self.deadline;
        self.partial |= late;
        late
    }

    /// What one object shows, and whether that is less than all of it.
    async fn read(mut self, found: &Found, wording: &Wording<'_>) -> Result<(Vec<Piece>, bool), AxError> {
        // The objects are known: what cannot be asked in time is left out, and said to be.
        let pieces = if self.late() { Vec::new() } else { self.pieces_of(found, wording).await? };
        Ok((pieces, self.partial))
    }

    /// What one object shows: its text where it has text that may be read,
    /// its value or its name otherwise, and its state before either.
    async fn pieces_of(&mut self, found: &Found, wording: &Wording<'_>) -> Result<Vec<Piece>, AxError> {
        let o = &found.outline;
        let lines = match o.role {
            // What a password field holds is never asked for.
            Role::PasswordEntry => Lines::None,
            _ if !o.has_text => Lines::None,
            _ => match visible_lines(self, found).await? {
                Lines::Unplaced(state) => lines_by_break(self, found, state).await?,
                lines => lines,
            },
        };
        let mut pieces = match lines {
            Lines::Placed(pieces) if !pieces.is_empty() => pieces,
            _ => Vec::new(),
        };
        let Some(rect) = o.rect.and_then(|r| r.intersection(&found.clip)) else { return Ok(pieces) };
        let subject = Snapshot {
            node: Some(o.node.clone()),
            role: Some(o.role),
            name: o.name.clone(),
            states: o.states,
            value: o.value.clone(),
            ..Default::default()
        };
        let presented = present(&subject, Reason::Query, &Context::default(), wording.settings).fragments;
        let piece =
            |kind: Kind, text: String| Piece { node: o.node.clone(), role: o.role, kind, chars: text.chars().collect(), rect, row: 0, exact: false };
        if pieces.is_empty() {
            let role_word = wording.lexicon.role(o.role);
            let value = presented.iter().find_map(|f| match f {
                Fragment::Value(v) => Some(v.clone()),
                _ => None,
            });
            let name = regular(&o.name);
            let said = match (o.role, value) {
                (Role::Slider | Role::ProgressBar | Role::LevelBar | Role::ScrollBar, Some(value)) => Some((Kind::Value, format!("{role_word} {value}"))),
                (Role::Entry | Role::Text | Role::PasswordEntry, _) => Some((Kind::Name, format!("{name} {role_word}").trim().to_string())),
                _ if name.is_empty() => Some((Kind::Name, role_word.to_string())),
                _ => Some((Kind::Name, name)),
            };
            pieces.extend(said.filter(|(_, text)| !text.is_empty()).map(|(kind, text)| piece(kind, text)));
        }
        // Whether it is ticked, pressed or chosen comes first, as it is drawn.
        let toggles =
            matches!(o.role, Role::CheckBox | Role::CheckMenuItem | Role::RadioButton | Role::RadioMenuItem | Role::ToggleButton | Role::Switch);
        let states: Vec<&str> = presented
            .iter()
            .filter_map(|f| match f {
                Fragment::State(
                    word @ (StateWord::Checked
                    | StateWord::NotChecked
                    | StateWord::PartiallyChecked
                    | StateWord::Pressed
                    | StateWord::NotPressed
                    | StateWord::On
                    | StateWord::Off
                    | StateWord::Selected
                    | StateWord::NotSelected),
                ) if toggles => Some(wording.lexicon.state(*word)),
                _ => None,
            })
            .collect();
        if !states.is_empty() {
            pieces.insert(0, piece(Kind::State, states.join(" ")));
        }
        Ok(pieces)
    }
}

/// What the pieces of one object say, in one run of words.
fn said(pieces: &[Piece]) -> String {
    regular(&pieces.iter().map(Piece::text).collect::<Vec<_>>().join(" "))
}

/// True for a label that names other objects.
fn labels_others(o: &Outline) -> bool {
    o.role == Role::Label && !o.label_for.is_empty()
}

/// True for an object with text of its own that what is inside it may show as well.
fn holds_text(o: &Outline, pieces: &[Piece]) -> bool {
    !labels_others(o) && !o.children.is_empty() && pieces.iter().any(|p| matches!(p.kind, Kind::Text { .. }))
}

/// What the objects inside each object with text of its own say, one after
/// the other in the order they were found. One walk up from each object
/// found: the cost grows with the objects, not with their square.
fn said_inside<'f>(found: &'f [Found], pieces: &[Vec<Piece>], parents: &HashMap<NodeId, NodeId>) -> HashMap<&'f NodeId, String> {
    // For each such object: what is said inside it, and the last object found that said it there.
    let mut inside: HashMap<&NodeId, (String, Option<usize>)> = found
        .iter()
        .zip(pieces)
        .filter(|(f, theirs)| holds_text(&f.outline, theirs))
        .map(|(f, _)| (&f.outline.node, (String::new(), None)))
        .collect();
    if inside.is_empty() {
        return HashMap::new();
    }
    for (j, (f, theirs)) in found.iter().zip(pieces).enumerate() {
        let mut text = None;
        let mut above = parents.get(&f.outline.node);
        for _ in 0..MAX_DEPTH {
            let Some(parent) = above else { break };
            if let Some((runs, last)) = inside.get_mut(parent).filter(|(_, last)| *last != Some(j)) {
                if last.is_some() {
                    runs.push(' ');
                }
                runs.push_str(text.get_or_insert_with(|| said(theirs)));
                *last = Some(j);
            }
            above = parents.get(parent);
        }
    }
    inside.into_iter().map(|(node, (runs, _))| (node, runs)).collect()
}

/// Take out what is said twice. A label whose words are the name of what it
/// labels is said there. Text of an object that the objects inside it show
/// as well is said by them: only the deepest objects contribute.
fn without_repeats(found: &[Found], mut pieces: Vec<Vec<Piece>>, parents: &HashMap<NodeId, NodeId>) -> Vec<Piece> {
    let inside = said_inside(found, &pieces, parents);
    let mut by_node: HashMap<&NodeId, Vec<usize>> = HashMap::new();
    for (i, f) in found.iter().enumerate() {
        by_node.entry(&f.outline.node).or_default().push(i);
    }
    let mut dropped = vec![false; found.len()];
    for (i, f) in found.iter().enumerate() {
        let o = &f.outline;
        if labels_others(o) {
            let words = said(&pieces[i]);
            let named_there = |target: &NodeId| {
                by_node
                    .get(target)
                    .into_iter()
                    .flatten()
                    .any(|j| pieces[*j].iter().any(|p| p.kind == Kind::Name && regular(&p.text()).contains(&words)))
            };
            dropped[i] = !words.is_empty() && o.label_for.iter().any(named_there);
        } else if holds_text(o, &pieces[i]) {
            let inside = inside.get(&o.node).map_or("", String::as_str);
            let own: Vec<String> = pieces[i].iter().map(|p| regular(&p.text())).filter(|run| !run.is_empty()).collect();
            dropped[i] = !own.is_empty() && own.iter().all(|run| inside.contains(run.as_str()));
        }
    }
    for (i, drop) in dropped.into_iter().enumerate() {
        if drop {
            pieces[i].clear();
        }
    }
    pieces.into_iter().flatten().collect()
}

/// Look at what `root` shows and put it into lines. Bounded in objects and
/// in time: a picture that could not be finished says so in `partial`. An
/// application that does not answer ends it with an error.
pub(in crate::core) async fn build<P: Provider>(provider: &P, root: &NodeId, wording: &Wording<'_>) -> Result<Model, AxError> {
    let now = Tick::now();
    let deadline = now + BUILD_BUDGET;
    // The window itself is the first object looked at.
    let mut walk = Walk { provider, deadline: now + WALK_BUDGET, nodes: 1, partial: false, parents: HashMap::new(), whole: None };
    let outline = provider.outline(root).await?;
    let root_rect = outline.rect;
    let (found, _) = walk.collect(outline, root_rect.unwrap_or(EVERYWHERE), 0, true).await?;
    let mut pieces = Vec::with_capacity(found.len());
    for together in found.chunks(AT_ONCE) {
        let read = join_all(together.iter().map(|object| Reading { provider, deadline, partial: false }.read(object, wording))).await;
        for answer in read {
            let (theirs, partial) = answer?;
            walk.partial |= partial;
            pieces.push(theirs);
        }
    }
    let lines = cluster(without_repeats(&found, pieces, &walk.parents));
    tracing::debug!(objects = walk.nodes, shown = found.len(), lines = lines.len(), partial = walk.partial, "looked at a window for review");
    Ok(Model { root: root.clone(), root_rect, lines, partial: walk.partial, parents: walk.parents })
}

/// An object of a window as what works in the window by its objects is
/// told of it (Auri Agent): how deep it is among the objects found, and the
/// start of the text it holds.
pub(in crate::core) struct Seen {
    pub outline: Outline,
    pub depth: usize,
    pub text: Option<String>,
}

/// The objects of a window that are on screen, in the order of the window.
pub(in crate::core) struct Sight {
    pub objects: Vec<Seen>,
    pub rect: Option<Rect>,
    pub partial: bool,
}

/// How much of the text an object holds is read with it.
const SEEN_TEXT: i32 = 400;

/// The objects of the window `root` that say something, those scrolled out
/// of view too, in the order of the window; `document` is taken for one.
/// And whether there are more.
pub(in crate::core) async fn all_objects<P: Provider>(provider: &P, root: &NodeId, document: Option<&NodeId>) -> Result<(Vec<Outline>, bool), AxError> {
    let mut walk = Walk { provider, deadline: Tick::now() + WALK_BUDGET, nodes: 1, partial: false, parents: HashMap::new(), whole: Some(document) };
    let outline = provider.outline(root).await?;
    let (found, _) = walk.collect(outline, EVERYWHERE, 0, true).await?;
    Ok((found.into_iter().map(|f| f.outline).filter(|o| o.node != *root).collect(), walk.partial))
}

/// The objects `root` shows, found as flat review finds them, each with
/// the start of its text. Never the text of a password field. Bounded in
/// objects and in time as [`build`] is.
pub(in crate::core) async fn objects<P: Provider>(provider: &P, root: &NodeId) -> Result<Sight, AxError> {
    let now = Tick::now();
    let deadline = now + BUILD_BUDGET;
    let mut walk = Walk { provider, deadline: now + WALK_BUDGET, nodes: 1, partial: false, parents: HashMap::new(), whole: None };
    let outline = provider.outline(root).await?;
    let rect = outline.rect;
    let (found, _) = walk.collect(outline, rect.unwrap_or(EVERYWHERE), 0, true).await?;
    let mut partial = walk.partial;
    let listed: HashMap<&NodeId, ()> = found.iter().map(|f| (&f.outline.node, ())).collect();
    let depths: Vec<usize> = found
        .iter()
        .map(|f| {
            let (mut depth, mut above) = (0, walk.parents.get(&f.outline.node));
            for _ in 0..MAX_DEPTH {
                let Some(parent) = above else { break };
                depth += usize::from(listed.contains_key(parent));
                above = walk.parents.get(parent);
            }
            depth
        })
        .collect();
    let mut texts = Vec::with_capacity(found.len());
    for together in found.chunks(AT_ONCE) {
        let late = Tick::now() >= deadline;
        partial |= late;
        let read = join_all(together.iter().map(|f| async move {
            let o = &f.outline;
            if late || !o.has_text || o.role == Role::PasswordEntry {
                return Ok(None);
            }
            let Some(state) = soft(provider.text_state(&o.node).await)? else { return Ok(None) };
            if state.length <= 0 {
                return Ok(None);
            }
            soft(provider.text_range(&o.node, 0, state.length.min(SEEN_TEXT)).await)
        }))
        .await;
        for text in read {
            texts.push(text?);
        }
    }
    let objects = found.into_iter().zip(depths).zip(texts).map(|((f, depth), text)| Seen { outline: f.outline, depth, text }).collect();
    Ok(Sight { objects, rect, partial })
}

#[cfg(test)]
#[path = "review_build_tests.rs"]
mod tests;
