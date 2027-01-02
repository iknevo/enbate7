//! What a release's notes are made of: plain lines, and a page only for a plain
//! version. The notes come with the release (`enbate7.rs`).

const MAX_ITEMS: usize = 40;
const MAX_TITLE: usize = 200;

/// A plain `major.minor.patch`, with no suffix.
pub fn is_stable_version(version: &str) -> bool {
    fn digits(part: Option<&str>) -> bool {
        part.is_some_and(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
    }
    let mut parts = version.split('.');
    digits(parts.next()) && digits(parts.next()) && digits(parts.next()) && parts.next().is_none()
}

/// `titles` as they are shown: plain text on one line, without empty or
/// repeated ones, and no more or longer than the limits.
pub fn plain_items<'a>(titles: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    for title in titles {
        let title: String = title
            .chars()
            .filter(|character| !character.is_control())
            .take(MAX_TITLE)
            .collect();
        let title = title.trim();
        if items.len() == MAX_ITEMS {
            break;
        }
        if !title.is_empty() && !items.iter().any(|item| item == title) {
            items.push(title.to_owned());
        }
    }
    items
}
