//! Keeping a conversation within what it may cost. Each request sends the
//! whole conversation; a long task sends list after list of the window.
//!
//! While it fits, the conversation is only added to: the providers read
//! what they have seen before from their caches, and what a model thought
//! stays valid. When it no longer fits, it is cut down, in this order:
//! lists and pictures of the window that a later one replaced, then whole
//! earlier requests of the user with their answers, then long results of
//! the task under way. What the models thought is forgotten with the first
//! cut: it is valid only before a conversation that is unchanged.

use crate::message::{Message, Part};

/// What a picture counts for, in tokens.
const PICTURE: usize = 1600;
/// How long a result of the task under way may stay when it is cut, in characters.
const KEPT_OF_RESULT: usize = 240;
/// How many of the last messages are never cut.
const UNTOUCHED: usize = 6;

/// What stands where a list of the window was.
pub const LIST_GONE: &str = "[An earlier list of the window was here.]";
const PICTURE_GONE: &str = "[An earlier picture of the window was here.]";
const EARLIER_GONE: &str = "[Earlier parts of this conversation were removed to save space.]";

/// Text of the screen as it is marked: a list, found objects, recognized text.
pub fn is_listing(text: &str) -> bool {
    text.starts_with("<screen>")
}

/// The list of the window itself, whose numbers the model names objects
/// by: only a later list replaces it, not what was found or recognized since.
fn is_window_list(text: &str) -> bool {
    text.starts_with("<screen>\nWindow \"")
}

/// How many tokens a text is, roughly, and on the high side: lists of a
/// window and other languages than English take more than prose does.
fn tokens(text: &str) -> usize {
    text.chars().count() / 3 + 1
}

fn part_tokens(part: &Part) -> usize {
    match part {
        Part::Text(text) => tokens(text),
        Part::Image(_) => PICTURE,
    }
}

/// How many tokens the conversation is, roughly.
pub fn estimate(messages: &[Message]) -> usize {
    messages
        .iter()
        .map(|message| match message {
            Message::Assistant { text, calls, .. } => tokens(text) + calls.iter().map(|c| tokens(&c.input.to_string()) + 20).sum::<usize>(),
            other => other.parts().into_iter().map(part_tokens).sum::<usize>() + 8,
        })
        .sum()
}

fn parts_mut(message: &mut Message) -> Vec<&mut Part> {
    match message {
        Message::User(parts) => parts.iter_mut().collect(),
        Message::Assistant { .. } => Vec::new(),
        Message::Results(outputs) => outputs.iter_mut().flat_map(|o| o.parts.iter_mut()).collect(),
    }
}

fn shows_window(message: &Message) -> bool {
    message.parts().into_iter().any(|p| match p {
        Part::Text(text) => is_listing(text),
        Part::Image(_) => true,
    })
}

/// Cut the conversation down to `budget` tokens, as far as that can be
/// done; true when anything was cut.
pub fn compact(messages: &mut Vec<Message>, budget: usize) -> bool {
    if estimate(messages) <= budget {
        return false;
    }
    // What the models thought is valid only before an unchanged conversation.
    for message in messages.iter_mut() {
        if let Message::Assistant { native, .. } = message {
            *native = None;
        }
    }
    // Lists and pictures that a later one replaced: a list of the window by a later list of it, what
    // was found or recognized and pictures by anything later that shows the window.
    let before = |at: usize, last: Option<usize>| last.is_some_and(|last| at < last);
    let last_list = messages.iter().rposition(|m| m.parts().into_iter().any(|p| matches!(p, Part::Text(text) if is_window_list(text))));
    let last_shown = messages.iter().rposition(shows_window);
    for (at, message) in messages.iter_mut().enumerate() {
        for part in parts_mut(message) {
            match part {
                Part::Text(text) if is_window_list(text) => {
                    if before(at, last_list) {
                        *part = Part::text(LIST_GONE);
                    }
                }
                Part::Text(text) if is_listing(text) && before(at, last_shown) => *part = Part::text(LIST_GONE),
                Part::Image(_) if before(at, last_shown) => *part = Part::text(PICTURE_GONE),
                _ => {}
            }
        }
    }
    // Earlier requests of the user, each with all that answered it.
    let mut removed = false;
    while estimate(messages) > budget {
        let next_request = messages.iter().skip(1).position(|m| matches!(m, Message::User(_))).map(|at| at + 1);
        match next_request {
            Some(at) => {
                messages.drain(..at);
                removed = true;
            }
            None => break,
        }
    }
    if removed {
        if let Some(Message::User(parts)) = messages.first_mut() {
            parts.insert(0, Part::text(EARLIER_GONE));
        }
    }
    // Long results of the task under way, but for its last ones.
    if estimate(messages) > budget {
        let until = messages.len().saturating_sub(UNTOUCHED);
        for message in &mut messages[..until] {
            let Message::Results(outputs) = message else { continue };
            for output in outputs {
                for part in &mut output.parts {
                    // What shows the window now stays whole, however long ago it was read: the model
                    // names objects by their numbers in it. The lists before it are gone already.
                    let Part::Text(text) = part else { continue };
                    if !is_listing(text) {
                        if let Some((end, _)) = text.char_indices().nth(KEPT_OF_RESULT) {
                            text.truncate(end);
                            text.push_str("… [cut]");
                        }
                    }
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::{Call, Image, Native, ToolOutput};
    use crate::provider::Provider;
    use serde_json::json;

    fn listing(n: usize) -> Part {
        Part::Text(format!("<screen>\n{}\n</screen>", "1 button \"OK\"\n".repeat(n)))
    }

    fn assistant(calls: usize) -> Message {
        Message::Assistant {
            text: String::new(),
            calls: (0..calls).map(|n| Call { id: format!("c{n}"), name: "activate".into(), input: json!({ "object": 1 }) }).collect(),
            native: Some(Native { provider: Provider::Anthropic, value: json!([{ "type": "thinking" }]) }),
        }
    }

    fn result(parts: Vec<Part>) -> Message {
        Message::Results(vec![ToolOutput { id: "c0".into(), name: "activate".into(), parts, error: false }])
    }

    fn natives(messages: &[Message]) -> usize {
        messages.iter().filter(|m| matches!(m, Message::Assistant { native: Some(_), .. })).count()
    }

    #[test]
    fn a_conversation_that_fits_is_left_as_it_is() {
        let mut messages =
            vec![Message::User(vec![Part::text("press OK"), listing(10)]), assistant(1), result(vec![Part::text("Activated."), listing(10)])];
        let before = messages.clone();
        assert!(!compact(&mut messages, 10_000));
        assert_eq!(messages, before, "what the model thought stays valid: nothing changed");
    }

    #[test]
    fn lists_and_pictures_that_a_later_one_replaced_go_first() {
        let mut messages = vec![
            Message::User(vec![Part::text("press OK"), listing(300)]),
            assistant(1),
            result(vec![Part::text("Activated."), Part::Image(Image { data: "x".into() }), listing(300)]),
            assistant(1),
            result(vec![Part::text("Activated."), listing(300)]),
        ];
        let before = estimate(&messages);
        assert!(compact(&mut messages, before - 1));
        assert_eq!(messages[0], Message::User(vec![Part::text("press OK"), Part::text(LIST_GONE)]));
        assert_eq!(messages[2], result(vec![Part::text("Activated."), Part::text(PICTURE_GONE), Part::text(LIST_GONE)]));
        assert_eq!(messages[4], result(vec![Part::text("Activated."), listing(300)]), "the list the model works from stays");
        assert_eq!(natives(&messages), 0, "what the model thought is forgotten with the first cut");
        assert!(estimate(&messages) < before / 2);
    }

    #[test]
    fn the_list_of_the_window_stays_when_only_found_objects_came_after_it() {
        let window = |n: usize| Part::Text(format!("<screen>\nWindow \"Notes\" of application \"notes\".\n{}</screen>", "1 button \"OK\"\n".repeat(n)));
        let mut messages = vec![
            Message::User(vec![Part::text("press OK"), window(300)]),
            assistant(1),
            result(vec![Part::text("Activated."), window(300)]),
            assistant(1),
            // What `find_objects` or `recognize_text` gave: no list of the window.
            result(vec![listing(5)]),
        ];
        let before = estimate(&messages);
        assert!(compact(&mut messages, before - 1));
        assert_eq!(messages[0], Message::User(vec![Part::text("press OK"), Part::text(LIST_GONE)]), "replaced by the later list");
        assert_eq!(messages[2], result(vec![Part::text("Activated."), window(300)]), "the numbers the model names objects by stay");
        assert_eq!(messages[4], result(vec![listing(5)]));
    }

    #[test]
    fn earlier_requests_go_whole_and_the_task_under_way_stays() {
        let exchange = |said: &str| {
            vec![
                Message::user(said),
                assistant(1),
                result(vec![Part::text("x".repeat(3000))]),
                Message::Assistant { text: "Done.".into(), calls: Vec::new(), native: None },
            ]
        };
        let mut messages: Vec<Message> = ["first", "second", "third"].iter().flat_map(|s| exchange(s)).collect();
        let one = estimate(&exchange("third"));
        assert!(compact(&mut messages, one + 50));
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[0], Message::User(vec![Part::text(EARLIER_GONE), Part::text("third")]));
        // Each call still has its answer: the turns were removed whole.
        assert!(matches!((&messages[1], &messages[2]), (Message::Assistant { .. }, Message::Results(_))));
    }

    #[test]
    fn long_results_of_one_long_task_are_cut_but_for_the_last() {
        let mut messages = vec![Message::user("read everything")];
        for _ in 0..10 {
            messages.push(assistant(1));
            messages.push(result(vec![Part::text("é".repeat(5000))]));
        }
        assert!(compact(&mut messages, 3000));
        let lengths: Vec<usize> = messages
            .iter()
            .filter_map(|m| if let Message::Results(o) = m { Some(o[0].parts[0].clone()) } else { None })
            .map(|p| if let Part::Text(t) = p { t.chars().count() } else { 0 })
            .collect();
        assert_eq!(lengths[..7], [KEPT_OF_RESULT + 7; 7]);
        assert_eq!(lengths[7..], [5000; 3], "the last results stay whole");
        assert_eq!(messages.len(), 21, "no call lost its answer");
    }

    /// The numbers the model names objects by are those of the list read
    /// last, however many turns ago that was.
    #[test]
    fn the_list_that_shows_the_window_now_stays_whole_in_a_long_task() {
        let list = format!("<screen>\nWindow \"Editor\"\n{}</screen>", "1 button \"OK\"\n".repeat(400));
        let mut messages = vec![Message::user("read everything"), assistant(1), result(vec![Part::text(list.clone())])];
        for _ in 0..10 {
            messages.push(assistant(1));
            messages.push(result(vec![Part::text("é".repeat(5000))]));
        }
        assert!(compact(&mut messages, 3000));
        assert_eq!(messages[2], result(vec![Part::text(list)]));
        assert!(matches!(&messages[4], Message::Results(o) if matches!(&o[0].parts[0], Part::Text(t) if t.ends_with("[cut]"))));
    }
}
