//! The last line or paragraph of a text, asked for where it ends.

use super::*;

impl AtspiProvider {
    /// The line (or the paragraph, by `granularity`) that ends at `offset`, asked for when an application said that there is an empty one: Chromium says so
    /// at the end of a text, where the caret stands in a field that Tab went to. `None`: the line there is empty, as
    /// after a line break.
    pub(super) async fn unit_ending_at(&self, node: &NodeId, offset: i32, granularity: u32) -> Option<TextSpan> {
        let line: AxResult<(String, i32, i32)> =
            self.caller.call(&node.app, &node.path, IFACE_TEXT, "GetStringAtOffset", &(offset - 1, granularity)).await;
        let (text, start, end) = line.ok()?;
        (start >= 0 && start < offset && end == offset && !text.is_empty() && !text.ends_with('\n')).then_some(TextSpan {
            start,
            end,
            text,
            whole: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::document::read_bounds_tests::PrivateBus;

    /// "One two\n\nthree" in lines, as Chromium answers for it: nothing at the end of the text.
    struct Lines;

    #[zbus::interface(name = "org.a11y.atspi.Text")]
    impl Lines {
        fn get_string_at_offset(&self, offset: i32, _granularity: u32) -> (String, i32, i32) {
            match offset {
                0..8 => ("One two\n".into(), 0, 8),
                8 => (String::new(), 8, 8),
                9..14 => ("three".into(), 9, 14),
                _ => (String::new(), 14, 14),
            }
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn at_the_end_of_a_text_its_last_line_is_the_line() {
        let Some(bus) = PrivateBus::start() else {
            eprintln!("no dbus-daemon: not tested");
            return;
        };
        let app = bus.connect().await;
        app.object_server().at("/o", Lines).await.unwrap();
        let p = bus.provider().await;
        let n = NodeId::new(app.unique_name().unwrap().as_str(), "/o", 0);
        let line = |offset| {
            let (p, n) = (&p, &n);
            async move { p.text_unit(n, offset, TextUnit::Line).await.unwrap().text }
        };
        assert_eq!(line(14).await, "three");
        assert_eq!(line(8).await, "", "an empty line stays one");
        assert_eq!(line(3).await, "One two\n");
    }
}
