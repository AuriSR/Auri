//! All elements of one kind in a document, asked for in one query and then
//! filtered by what only a closer look at each object tells.

use super::*;
use crate::provider::page::Rule;
use auri_ax::PagePart;
use std::future::Future;

/// States, as the platform numbers them.
const STATE_FOCUSABLE: u32 = 11;
const STATE_INVALID_ENTRY: u32 = 36;
/// Objects asked at once when each of many is asked something: more at once
/// would ask a slow application for more than it answers within one deadline.
const ASKED_AT_ONCE: usize = 100;

/// What a query asks for: object states (all of them), attributes (unused),
/// roles (any of them), interfaces (unused), and whether to invert.
type MatchRule = (Vec<i32>, i32, HashMap<String, String>, i32, Vec<i32>, i32, Vec<String>, i32, bool);

/// The roles whose objects are plainly clickable or never are: they are
/// left out when it is asked what a click does.
const NOT_CLICKABLE: [u32; 15] = {
    use raw::*;
    [
        LINK,
        PUSH_BUTTON,
        CHECK_BOX,
        RADIO_BUTTON,
        TOGGLE_BUTTON,
        MENU_ITEM,
        CHECK_MENU_ITEM,
        RADIO_MENU_ITEM,
        PAGE_TAB,
        SLIDER,
        DOCUMENT_WEB,
        ENTRY,
        PASSWORD_TEXT,
        COMBO_BOX,
        INTERNAL_FRAME,
    ]
};

/// Asks `ask` of each of `nodes`, `ASKED_AT_ONCE` at a time, all of it
/// within `within`: the answers, in the same order. An application that does
/// not answer for one of them, or not in time for all of them, is not
/// answering: that is the answer, and not what the others said.
async fn ask_each<'a, T, F, A>(nodes: &'a [NodeId], within: Duration, ask: F) -> AxResult<Vec<AxResult<T>>>
where
    F: Fn(&'a NodeId) -> A,
    A: Future<Output = AxResult<T>>,
{
    let all = async {
        let mut out = Vec::with_capacity(nodes.len());
        for batch in nodes.chunks(ASKED_AT_ONCE) {
            let answers = join_all(batch.iter().map(&ask)).await;
            if answers.iter().any(|a| matches!(a, Err(AxError::Unresponsive))) {
                return Err(AxError::Unresponsive);
            }
            out.extend(answers);
        }
        Ok(out)
    };
    tokio::time::timeout(within, all).await.map_err(|_| AxError::Unresponsive)?
}

/// The objects of `nodes` whose answer (in `answers`, in the same order)
/// `keep` holds of. One that could not be answered for (it is gone) is not.
fn kept<T>(nodes: Vec<NodeId>, answers: Vec<AxResult<T>>, keep: impl Fn(&T) -> bool) -> Vec<NodeId> {
    nodes.into_iter().zip(answers).filter(|(_, a)| a.as_ref().is_ok_and(&keep)).map(|(n, _)| n).collect()
}

/// What an object found as a landmark or as a form is to someone reading
/// the page, as the reading tells the parts of a page (`page_part`).
#[derive(Debug, PartialEq)]
enum Landmark {
    Yes,
    /// A region: one when it has a name.
    IfNamed,
    No,
}

/// A landmark is one, unless it is read as a part of another kind (a block
/// quote, an article, a figure, a caption); a form is one when the page
/// marks it as a landmark of its own kind (landmarks are found by the
/// landmark words of their roles); a region when it has a name.
fn as_landmark(raw_role: u32, attributes: &HashMap<String, String>) -> Landmark {
    match page_part(raw_role, attributes) {
        Some(PagePart::Region) => Landmark::IfNamed,
        Some(PagePart::BlockQuote | PagePart::Article | PagePart::Figure | PagePart::Caption) => Landmark::No,
        Some(PagePart::Form) if raw_role == raw::FORM => Landmark::Yes,
        _ if raw_role == raw::LANDMARK => Landmark::Yes,
        _ => Landmark::No,
    }
}

/// Words of role bits a query is sent with at most: roles up to 255.
const MAX_ROLE_WORDS: usize = 8;

/// The bits of a set of roles, as the platform asks for them: four words,
/// as its own library sends them, and a word more for each block of 32
/// roles past those only where such a role is asked for (the switch, 130),
/// which the accessibility bridge of the toolkits reads as far as it is
/// given.
fn role_bits(roles: &[u32]) -> Vec<i32> {
    let words = roles.iter().map(|r| (r / 32) as usize + 1).max().unwrap_or(0).clamp(4, MAX_ROLE_WORDS);
    let mut bits = vec![0i32; words];
    for r in roles.iter().filter(|r| ((**r / 32) as usize) < words) {
        bits[(r / 32) as usize] |= 1i32 << (r % 32);
    }
    bits
}

/// Objects that offer actions and are of none of `roles`.
fn acting_rule(roles: &[u32]) -> MatchRule {
    // Match types: 1 is "all of", 3 is "none of".
    (vec![0i32; 2], 1, HashMap::new(), 1, role_bits(roles), 3, vec!["Action".to_string()], 1, false)
}

/// With attributes: objects that carry one of them. No roles means objects
/// of any role.
fn rule(roles: &[u32], states: &[u32], attributes: &[(&str, &str)]) -> MatchRule {
    let role_bits = role_bits(roles);
    let mut state_bits = vec![0i32; 2];
    for s in states.iter().filter(|s| **s < 64) {
        state_bits[(s / 32) as usize] |= 1i32 << (s % 32);
    }
    let attributes: HashMap<String, String> = attributes.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    // Match types: 1 is "all of", 2 is "any of".
    (state_bits, 1, attributes, 2, role_bits, 2, Vec::new(), 1, false)
}

impl AtspiProvider {
    /// The first `count` objects inside `root`, in the order of the tree,
    /// that have all of `states` and, when `roles` names any, one of those
    /// roles: one question, which the application answers by looking
    /// through its own objects.
    pub(in crate::provider) async fn matching(&self, root: &NodeId, roles: &[u32], states: &[u32], count: i32) -> AxResult<Vec<NodeId>> {
        self.matched(root, roles, states, &[], count).await
    }

    /// The same with attributes, of which an object carries one: from the
    /// copy of the page when it holds everything inside `root`. `count` 0
    /// sets no limit.
    async fn matched(&self, root: &NodeId, roles: &[u32], states: &[u32], attributes: &[(&str, &str)], count: i32) -> AxResult<Vec<NodeId>> {
        let live = self.matching_now(root, roles, states, attributes, count);
        // A count below zero is no count the copy can answer.
        let Ok(most) = usize::try_from(count) else { return live.await };
        self.matches(root, Rule { roles, states, attributes }, live, most).await
    }

    /// The same, asked of the application itself, never of a copy of the page.
    pub(in crate::provider) async fn matching_now(
        &self,
        root: &NodeId,
        roles: &[u32],
        states: &[u32],
        attributes: &[(&str, &str)],
        count: i32,
    ) -> AxResult<Vec<NodeId>> {
        // Sorted as the tree is ordered (1), at most `count`, and into everything (true).
        let question = (rule(roles, states, attributes), 1u32, count, true);
        let found: Vec<ObjRef> = self.caller.call(&root.app, &root.path, IFACE_COLLECTION, "GetMatches", &question).await?;
        Ok(found.iter().filter_map(|r| self.node_of(r)).collect())
    }

    /// Objects of `document` whose first action is a click, as the browser
    /// names it (its name, not the translated one): what a click does
    /// something with. Asked of the browser itself, not of a copy of the page,
    /// which keeps no actions. Every object the query finds is asked, a batch
    /// at a time, all of it within one bound: a list cut short would say
    /// "no next clickable element" where there is one.
    async fn clickables(&self, document: &NodeId) -> AxResult<Vec<NodeId>> {
        let started = tokio::time::Instant::now();
        let within = self.caller.timeout * WALK_DEADLINES;
        // Chromium gives the text inside elements objects of their own (the
        // static role), each with an action of its own that is not a click
        // (that of the element around it): as many objects as the rest
        // together, and left out. Firefox gives the text no objects, and an
        // element of text with a click handler (a span) that static role.
        let mut roles = NOT_CLICKABLE.to_vec();
        if self.ensure_application(&document.app).await.toolkit == Toolkit::Chromium {
            roles.push(raw::STATIC);
        }
        let most = i32::try_from(MAX_FOUND).unwrap_or(i32::MAX);
        let question = (acting_rule(&roles), 1u32, most, true);
        let query = self.caller.call(&document.app, &document.path, IFACE_COLLECTION, "GetMatches", &question);
        let found: Vec<ObjRef> = tokio::time::timeout(within, query).await.map_err(|_| AxError::Unresponsive)??;
        let nodes: Vec<NodeId> = found.iter().filter_map(|r| self.node_of(r)).collect();
        let names = ask_each(&nodes, within.saturating_sub(started.elapsed()), |n| {
            self.caller.call::<_, String>(&n.app, &n.path, IFACE_ACTION, "GetName", &(0i32,))
        })
        .await?;
        Ok(kept(nodes, names, |name| name == "click"))
    }

    /// Whether an object found as a landmark or a form is one to the reader
    /// (see [`as_landmark`]).
    async fn reads_as_landmark(&self, n: &NodeId) -> AxResult<bool> {
        let (role, attributes) = tokio::join!(self.raw_role(n), self.attributes(n));
        Ok(match as_landmark(role?, &attributes?) {
            Landmark::Yes => true,
            Landmark::IfNamed => !self.name(n).await?.trim().is_empty(),
            Landmark::No => false,
        })
    }

    /// Whether an object found as a check box or a toggle button is a check
    /// box to the reader: a toggle button is one when it says it is a switch.
    async fn reads_as_check_box(&self, n: &NodeId) -> AxResult<bool> {
        match self.raw_role(n).await? {
            raw::TOGGLE_BUTTON => Ok(self.attributes(n).await?.get("xml-roles").is_some_and(|r| r.split_whitespace().any(|w| w == "switch"))),
            _ => Ok(true),
        }
    }

    /// The states of an object found as a link, when it is one to follow: it
    /// can take the focus, which an element of HTML that is only a place in
    /// the page cannot; or it is no element of HTML, as the links of a PDF
    /// in Chromium's viewer, which never say they can.
    async fn states_of_link(&self, n: &NodeId) -> AxResult<Option<StateSet>> {
        let states = self.states(n).await?;
        let follows = states.contains(State::Focusable) || !self.attributes(n).await?.contains_key("tag");
        Ok(follows.then_some(states))
    }

    /// Everything a page gives the role of a link, not asked whether it is
    /// one to follow: nearly all are, and a page has them by the thousand.
    /// Of the other kinds that need a closer look, many are left out by it.
    pub(in crate::provider) async fn likely_elements(&self, document: &NodeId, target: Target) -> AxResult<Option<Vec<NodeId>>> {
        if target != Target::Link {
            return Ok(None);
        }
        let most = i32::try_from(MAX_FOUND).unwrap_or(i32::MAX);
        self.matched(document, &[raw::LINK], &[], &[], most).await.map(Some)
    }

    /// Whether one of [`Self::likely_elements`] is of the kind.
    pub(in crate::provider) async fn is_likely_element(&self, node: &NodeId, target: Target) -> AxResult<bool> {
        match target {
            Target::Link => Ok(self.states_of_link(node).await?.is_some()),
            _ => Ok(true),
        }
    }

    /// Whether an object found as a field to type into is one: a combo box
    /// is one when text can be typed into it.
    async fn reads_as_edit(&self, n: &NodeId) -> AxResult<bool> {
        let (role, states) = tokio::join!(self.raw_role(n), self.states(n));
        match role? {
            raw::COMBO_BOX => Ok(states?.contains(State::Editable)),
            _ => Ok(true),
        }
    }

    /// Whether the first action of `node` is a click, by the name the
    /// browser gives it, as the clickable elements above are told: one
    /// question. An object that offers no actions answers with an error,
    /// which is no click.
    pub(in crate::provider) async fn first_action_clicks(&self, node: &NodeId) -> AxResult<bool> {
        match self.caller.call::<_, String>(&node.app, &node.path, IFACE_ACTION, "GetName", &(0i32,)).await {
            Ok(name) => Ok(name == "click"),
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            Err(_) => Ok(false),
        }
    }

    pub(in crate::provider) async fn elements(&self, document: &NodeId, target: Target) -> AxResult<Vec<NodeId>> {
        use raw::*;
        match target {
            Target::Clickable => return self.clickables(document).await,
            // No browser says what a reference to a note is.
            Target::Reference => return Err(AxError::NotSupported),
            _ => {}
        }
        let (roles, states): (&[u32], &[u32]) = match target {
            Target::Heading(_) => (&[HEADING], &[]),
            // One the page gives an address, told below.
            Target::Link | Target::VisitedLink | Target::UnvisitedLink => (&[LINK], &[]),
            Target::Button => (&[PUSH_BUTTON, TOGGLE_BUTTON], &[]),
            Target::FormField => (
                &[PUSH_BUTTON, TOGGLE_BUTTON, CHECK_BOX, SWITCH, RADIO_BUTTON, COMBO_BOX, ENTRY, PASSWORD_TEXT, SPIN_BUTTON, SLIDER, LIST_BOX],
                &[STATE_FOCUSABLE],
            ),
            // Fields to type into, by role. A combo box is one when text can be
            // typed into it (a search field with suggestions): told below, by its state.
            Target::Edit => (&[ENTRY, PASSWORD_TEXT, SPIN_BUTTON, COMBO_BOX], &[]),
            // A switch is a check box to the reader. It is found by
            // its own role, or as a toggle button that says "switch" of
            // itself, as browsers give it (told below).
            Target::CheckBox => (&[CHECK_BOX, TOGGLE_BUTTON, SWITCH], &[]),
            Target::RadioButton => (&[RADIO_BUTTON], &[]),
            Target::ComboBox => (&[COMBO_BOX], &[]),
            Target::List => (&[LIST], &[]),
            Target::ListItem => (&[LIST_ITEM], &[]),
            Target::Table | Target::AnyTable => (&[TABLE], &[]),
            // A form may be one too, as the reading says it: told below.
            Target::Landmark => (&[LANDMARK, FORM], &[]),
            Target::Graphic => (&[IMAGE], &[]),
            Target::BlockQuote => (&[BLOCK_QUOTE], &[]),
            Target::Separator => (&[SEPARATOR], &[]),
            Target::Frame => (&[INTERNAL_FRAME], &[]),
            Target::EmbeddedObject => (&[EMBEDDED, AUDIO, VIDEO, APPLICATION, DIALOG], &[]),
            Target::Annotation => (&[CONTENT_DELETION, CONTENT_INSERTION], &[]),
            // Of any role: what matters is that the page marks it as wrong.
            Target::Error => (&[], &[STATE_INVALID_ENTRY]),
            Target::Slider => (&[SLIDER], &[]),
            Target::Article => (&[ARTICLE], &[]),
            Target::Grouping => (&[GROUPING], &[]),
            Target::Tab => (&[PAGE_TAB], &[]),
            // Browsers give a figure no role of its own: it says what it is.
            Target::Figure => (&[], &[]),
            Target::MenuItem => (&[MENU_ITEM, CHECK_MENU_ITEM, RADIO_MENU_ITEM], &[]),
            Target::ToggleButton => (&[TOGGLE_BUTTON], &[]),
            Target::ProgressBar => (&[PROGRESS_BAR, LEVEL_BAR], &[]),
            Target::Math => (&[MATH], &[]),
            Target::Focusable => (&[], &[STATE_FOCUSABLE]),
            Target::Clickable | Target::Reference => (&[], &[]),
        };
        let attributes: &[(&str, &str)] = if target == Target::Figure { &[("xml-roles", "figure"), ("tag", "figure")] } else { &[] };
        let most = i32::try_from(MAX_FOUND).unwrap_or(i32::MAX);
        let started = tokio::time::Instant::now();
        let nodes: Vec<NodeId> = self.matched(document, roles, states, attributes, most).await?;
        // What only a closer look at each object tells: every object found is
        // looked at, within one bound (see `ask_each`).
        let within = (self.caller.timeout * WALK_DEADLINES).saturating_sub(started.elapsed());
        match target {
            Target::Heading(Some(level)) => {
                let wanted = level.to_string();
                let levels = ask_each(&nodes, within, |n| self.attributes(n)).await?;
                Ok(kept(nodes, levels, |a| a.get("level") == Some(&wanted)))
            }
            Target::Link | Target::VisitedLink | Target::UnvisitedLink => {
                let visited = match target {
                    Target::Link => None,
                    kind => Some(kind == Target::VisitedLink),
                };
                let states = ask_each(&nodes, within, |n| self.states_of_link(n)).await?;
                Ok(kept(nodes, states, |s| s.is_some_and(|s| visited.is_none_or(|v| s.contains(State::Visited) == v))))
            }
            Target::CheckBox => {
                let facts = ask_each(&nodes, within, |n| self.reads_as_check_box(n)).await?;
                Ok(kept(nodes, facts, |keep| *keep))
            }
            // A table that is only there to lay the page out is no table to the reader.
            Target::Table => {
                let layout = ask_each(&nodes, within, |n| self.layout_table(n)).await?;
                Ok(kept(nodes, layout, |layout| !layout))
            }
            // A group of controls is one to move to when it has a name.
            Target::Grouping => {
                let names = ask_each(&nodes, within, |n| self.name(n)).await?;
                Ok(kept(nodes, names, |name| !name.trim().is_empty()))
            }
            Target::Edit => {
                let facts = ask_each(&nodes, within, |n| self.reads_as_edit(n)).await?;
                Ok(kept(nodes, facts, |keep| *keep))
            }
            Target::Landmark => {
                let facts = ask_each(&nodes, within, |n| self.reads_as_landmark(n)).await?;
                Ok(kept(nodes, facts, |keep| *keep))
            }
            _ => Ok(nodes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn object(n: usize) -> NodeId {
        NodeId::new(":1.1", format!("/o/{n}"), 0)
    }

    fn number(n: &NodeId) -> usize {
        n.path.rsplit('/').next().and_then(|t| t.parse().ok()).unwrap_or(0)
    }

    #[tokio::test(start_paused = true)]
    async fn each_object_is_asked_a_batch_at_a_time_and_every_one_is_asked() {
        // More objects than were once asked at all.
        let nodes: Vec<NodeId> = (0..2500).map(object).collect();
        let (waiting, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let ask = |n: &NodeId| {
            let (waiting, most) = (&waiting, &most);
            let n = number(n);
            async move {
                most.fetch_max(waiting.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(1)).await;
                waiting.fetch_sub(1, Ordering::SeqCst);
                Ok(n % 1000 == 999)
            }
        };
        let answers = ask_each(&nodes, Duration::from_secs(1), ask).await.expect("answered");
        assert_eq!(most.load(Ordering::SeqCst), ASKED_AT_ONCE);
        let found: Vec<usize> = kept(nodes, answers, |yes| *yes).iter().map(number).collect();
        // The last one is past where the list was once cut.
        assert_eq!(found, [999, 1999]);
    }

    #[tokio::test(start_paused = true)]
    async fn an_object_not_answered_for_is_no_object_of_another_kind() {
        let nodes: Vec<NodeId> = (0..10).map(object).collect();
        let silent = |n: &NodeId| {
            let n = number(n);
            async move {
                if n == 7 {
                    Err(AxError::Unresponsive)
                } else {
                    Ok("press".to_string())
                }
            }
        };
        assert_eq!(ask_each(&nodes, Duration::from_secs(1), silent).await, Err(AxError::Unresponsive));
        // One that is gone is not kept, and the rest are.
        let gone = |n: &NodeId| {
            let n = number(n);
            async move {
                if n == 7 {
                    Err(AxError::Gone)
                } else {
                    Ok("click".to_string())
                }
            }
        };
        let answers = ask_each(&nodes, Duration::from_secs(1), gone).await.expect("answered");
        assert_eq!(kept(nodes, answers, |name| name == "click").len(), 9);
    }

    #[tokio::test(start_paused = true)]
    async fn what_is_not_answered_in_time_as_a_whole_is_not_answered() {
        // Each answer within its own deadline, the whole not within its bound.
        let nodes: Vec<NodeId> = (0..1000).map(object).collect();
        let slow = |_: &NodeId| async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            Ok(true)
        };
        assert_eq!(ask_each(&nodes, Duration::from_secs(2), slow).await, Err(AxError::Unresponsive));
    }

    #[test]
    fn landmarks_are_those_the_reading_says_are_landmarks() {
        let attributes = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<HashMap<_, _>>();
        let is = |role: u32, pairs: &[(&str, &str)]| as_landmark(role, &attributes(pairs));
        assert_eq!(is(raw::LANDMARK, &[("xml-roles", "main")]), Landmark::Yes);
        // A landmark of a kind the reading has no word for is a landmark.
        assert_eq!(is(raw::LANDMARK, &[("xml-roles", "doc-chapter")]), Landmark::Yes);
        // A form with a name (Chromium and Firefox make it a landmark), and one
        // without that the page still marks as a form (Chromium).
        assert_eq!(is(raw::LANDMARK, &[("xml-roles", "form"), ("tag", "form")]), Landmark::Yes);
        assert_eq!(is(raw::FORM, &[("xml-roles", "form"), ("tag", "form")]), Landmark::Yes);
        // A form the page does not mark (Firefox, for one without a name).
        assert_eq!(is(raw::FORM, &[("tag", "form")]), Landmark::No);
        assert_eq!(is(raw::LANDMARK, &[("xml-roles", "region"), ("tag", "section")]), Landmark::IfNamed);
        assert_eq!(is(raw::LANDMARK, &[("xml-roles", "navigation"), ("tag", "blockquote")]), Landmark::No);
    }

    #[test]
    fn roles_past_the_fourth_word_are_asked_with_a_word_more_and_only_then() {
        // Four words, as the platform's library sends them.
        assert_eq!(role_bits(&[raw::CHECK_BOX, raw::TOGGLE_BUTTON]), vec![1 << raw::CHECK_BOX, 1 << (raw::TOGGLE_BUTTON - 32), 0, 0]);
        assert_eq!(role_bits(&[]), vec![0; 4]);
        // The switch is bit 2 of the fifth word.
        let bits = role_bits(&[raw::CHECK_BOX, raw::SWITCH]);
        assert_eq!(bits.len(), 5);
        assert_eq!((bits[0], bits[4]), (1 << raw::CHECK_BOX, 1 << 2));
        // A role past what is ever sent is left out, not sent unbounded.
        assert_eq!(role_bits(&[raw::CHECK_BOX, 4000]).len(), MAX_ROLE_WORDS);
    }
}
