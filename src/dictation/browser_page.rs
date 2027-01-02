//! A browser's open page, read from its Accessibility tree when its
//! scripting dictionary can't be asked (Automation off). The walk itself is
//! here, over any tree, so it is tested on every OS; `accessibility` feeds it
//! the live one on macOS.
//!
//! Chromium browsers behind another app often have no focused element and
//! no focused window, and Arc's native window chrome (sidebar, toolbar)
//! sits between the window and the page. So every window is searched,
//! breadth first and bounded, for its web areas (#827, #831).

use std::collections::VecDeque;

/// One element of an Accessibility tree, as the walk reads it.
pub(crate) trait AxNode: Sized {
    fn role(&self) -> Option<String>;
    /// The page address of a web area (`AXURL`).
    fn url(&self) -> Option<String>;
    fn children(&self) -> Vec<Self>;
}

/// How many elements one window's search reads at most. Arc's chrome is a
/// few hundred; a page's own content is never entered.
const MAX_NODES_PER_WINDOW: usize = 400;
const MAX_DEPTH: usize = 40;

/// The addresses of the pages `windows` show (focused or main first), the
/// most likely first. A web area's contents are not searched.
pub(crate) fn urls<N: AxNode>(windows: impl IntoIterator<Item = N>) -> Vec<String> {
    let mut urls = Vec::new();
    for window in windows {
        let mut queue = VecDeque::from([(window, 0)]);
        let mut read = 0;
        while let Some((node, depth)) = queue.pop_front() {
            read += 1;
            if read > MAX_NODES_PER_WINDOW {
                break;
            }
            if node.role().as_deref() == Some("AXWebArea") {
                if let Some(url) = node.url().filter(|url| !url.is_empty())
                    && !urls.contains(&url)
                {
                    urls.push(url);
                }
                continue;
            }
            if depth < MAX_DEPTH {
                queue.extend(node.children().into_iter().map(|child| (child, depth + 1)));
            }
        }
    }
    urls
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A captured element: role, URL, children.
    #[derive(Clone)]
    struct Fixture(&'static str, Option<&'static str>, Vec<Fixture>);

    impl AxNode for Fixture {
        fn role(&self) -> Option<String> {
            Some(self.0.into())
        }
        fn url(&self) -> Option<String> {
            self.1.map(Into::into)
        }
        fn children(&self) -> Vec<Self> {
            self.2.clone()
        }
    }

    fn element(role: &'static str, children: Vec<Fixture>) -> Fixture {
        Fixture(role, None, children)
    }

    /// Arc's shape: the page sits under the window's split view beside the
    /// sidebar.
    fn arc_window() -> Fixture {
        let page = Fixture(
            "AXWebArea",
            Some("https://mail.example.com/inbox"),
            vec![Fixture(
                "AXWebArea",
                Some("https://frame.example.com/"),
                vec![],
            )],
        );
        let sidebar = vec![element("AXTextField", vec![]), element("AXButton", vec![])];
        element(
            "AXWindow",
            vec![element(
                "AXGroup",
                vec![element(
                    "AXSplitGroup",
                    vec![
                        element("AXGroup", sidebar),
                        element("AXGroup", vec![element("AXGroup", vec![page])]),
                    ],
                )],
            )],
        )
    }

    #[test]
    fn arcs_page_is_found_beside_its_sidebar() {
        let little_arc = element(
            "AXWindow",
            vec![Fixture(
                "AXWebArea",
                Some("https://docs.example.com/"),
                vec![],
            )],
        );
        assert_eq!(
            urls([little_arc, arc_window(), arc_window()]),
            [
                "https://docs.example.com/",
                "https://mail.example.com/inbox"
            ],
            "each page once, and none of a page's own contents"
        );
    }

    #[test]
    fn a_window_without_its_web_tree_has_no_page() {
        // Chromium behind another app, its web accessibility still off.
        assert!(urls([element("AXWindow", vec![])]).is_empty());
        assert!(urls(Vec::<Fixture>::new()).is_empty());
    }
}
