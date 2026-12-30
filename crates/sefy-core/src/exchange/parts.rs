//! Fields of another tool's entry before it is settled what they become: a
//! record's fields, lines of a note, or a record of a kind sefy does not have.

use super::{Outcome, Reading, Record, UNREADABLE_TOTP};
use crate::model::{ItemKind, Payload};

/// What a field's value is, as far as its source says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    Public,
    Secret,
    /// The key of a one-time password.
    Totp,
}

/// One field of an entry, with the heading it stood under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Part {
    pub section: String,
    pub name: String,
    pub value: String,
    pub shape: Shape,
}

/// Puts a part into a record under `name`, and returns the name it got.
///
/// Two fields of one name under different headings are told apart by the
/// heading - `Admin console password` - and only then by a number.
pub(super) fn put(record: &mut Record, name: &str, part: &Part, title: &str, reading: &mut Reading) -> Option<String> {
    if part.shape == Shape::Totp {
        if !record.put_totp(&part.value) {
            reading.notice(title, Outcome::Reshaped, UNREADABLE_TOTP);
        }
        return None;
    }
    let secret = Some(part.shape == Shape::Secret);
    let name = name.trim();
    let section = part.section.trim();
    if record.has(name) && !section.is_empty() {
        return record.put(&format!("{section} {name}"), &part.value, secret);
    }
    record.put(name, &part.value, secret)
}

/// A note's text with an entry's fields written after it, each under the
/// heading it had.
pub(super) fn written_out(text: &str, parts: &[Part]) -> String {
    let mut written = text.trim_end().to_owned();
    let mut under = "";
    for part in parts {
        let section = part.section.trim();
        if section != under {
            if !written.is_empty() {
                written.push_str("\n\n");
            }
            written.push_str(section);
            under = section;
        }
        if !written.is_empty() {
            written.push('\n');
        }
        match part.name.trim() {
            "" => written.push_str(&part.value),
            name => written.push_str(&format!("{name}: {}", part.value)),
        }
    }
    written
}

/// What an entry of a kind sefy does not have becomes: a note listing its
/// fields, or, when the source hid one of them, a login that keeps hiding it -
/// a note shows all it holds at once.
pub(super) fn shelve(what: &str, parts: &[Part], notes: &str, title: &str, reading: &mut Reading) -> Option<Payload> {
    if parts.is_empty() && notes.trim().is_empty() {
        return None;
    }
    if parts.iter().all(|part| part.shape == Shape::Public) {
        reading.notice(
            title,
            Outcome::Reshaped,
            format!("{what}, which sefy has no kind for; kept as a note listing its fields"),
        );
        return Some(Payload::Note { text: listed(parts, notes) });
    }
    reading.notice(
        title,
        Outcome::Reshaped,
        format!("{what}, which sefy has no kind for; kept as a login, so that what it hid stays hidden"),
    );
    let mut record = Record::new(ItemKind::Login);
    for part in parts {
        put(&mut record, &part.name, part, title, reading);
    }
    record.put("notes", notes, None);
    record.into_payload()
}

/// The fields first and the entry's own notes after them, as in a listing.
fn listed(parts: &[Part], notes: &str) -> String {
    let mut text = written_out("", parts);
    if !notes.trim().is_empty() {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(notes.trim_end());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(section: &str, name: &str, value: &str, shape: Shape) -> Part {
        Part { section: section.to_owned(), name: name.to_owned(), value: value.to_owned(), shape }
    }

    #[test]
    fn fields_are_written_under_their_headings() {
        let parts = [
            part("", "colour", "red", Shape::Public),
            part("Where", "shelf", "3", Shape::Public),
            part("Where", "", "behind the door", Shape::Public),
        ];
        assert_eq!(written_out("the text\n", &parts), "the text\ncolour: red\n\nWhere\nshelf: 3\nbehind the door");
        assert_eq!(written_out("", &parts[1..2]), "Where\nshelf: 3");
        assert_eq!(listed(&parts[..1], "a remark"), "colour: red\n\na remark");
    }

    #[test]
    fn what_was_hidden_stays_hidden_and_the_rest_is_a_note() {
        let mut reading = Reading::default();
        let open = [part("", "number", "17", Shape::Public)];
        assert!(matches!(shelve("a passport", &open, "", "p", &mut reading), Some(Payload::Note { .. })));

        let hidden = [part("", "number", "17", Shape::Public), part("", "pin", "0000", Shape::Secret)];
        let payload = shelve("a membership", &hidden, "", "m", &mut reading).unwrap();
        assert!(payload.field("pin").unwrap().secret);
        assert!(!payload.field("number").unwrap().secret);

        assert!(shelve("a passport", &[], " ", "p", &mut reading).is_none());
    }

    #[test]
    fn a_name_taken_already_is_told_apart_by_its_heading() {
        let mut reading = Reading::default();
        let mut record = Record::new(ItemKind::Login);
        let admin = part("Admin console", "password", "b", Shape::Secret);
        assert_eq!(put(&mut record, "password", &admin, "t", &mut reading).as_deref(), Some("password"));
        assert_eq!(put(&mut record, "password", &admin, "t", &mut reading).as_deref(), Some("Admin console password"));
        let bare = part("", "password", "c", Shape::Secret);
        assert_eq!(put(&mut record, "password", &bare, "t", &mut reading).as_deref(), Some("password-2"));
    }
}
