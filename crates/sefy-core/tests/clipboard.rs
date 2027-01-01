//! The system clipboard, as the front ends use it.
//!
//! These write to the real clipboard of the machine they run on, which would
//! throw away whatever a person running `cargo test` had copied - so they are
//! ignored by default and CI runs them, on Windows, on macOS, and on Linux
//! under X11 and under Wayland:
//!
//!     cargo test -p sefy-core --features clipboard --test clipboard -- --ignored --test-threads=1
//!
//! One at a time: the clipboard is one object for the whole desktop.

#![cfg(feature = "clipboard")]

mod outsider;

use sefy_core::clipboard::{Clipboard, Held};
use std::time::{Duration, Instant};

const SECRET: &str = "not-a-real-secret: correct horse battery staple";

#[test]
#[ignore = "writes to the system clipboard"]
fn a_secret_can_be_pasted_and_says_that_it_is_one() {
    let mut clipboard = Clipboard::open().unwrap();
    clipboard.put(SECRET).unwrap();
    assert!(clipboard.holds(SECRET));
    assert_eq!(outsider::paste().as_deref(), Some(SECRET));

    // Without the marks the secret outlives "clipboard cleared" in whatever
    // history the desktop keeps, and on Windows leaves the machine with the
    // cloud clipboard.
    for mark in outsider::MARKS {
        assert!(outsider::carries(mark), "a copied secret does not carry {mark}");
    }

    assert!(clipboard.take_back(SECRET));
    assert!(!clipboard.holds(SECRET));
    assert_eq!(outsider::paste(), None);
}

#[test]
#[ignore = "writes to the system clipboard"]
fn taking_back_leaves_what_the_person_copied_since() {
    let mut clipboard = Clipboard::open().unwrap();
    clipboard.put(SECRET).unwrap();

    // Somebody copies something else before the wait is over.
    outsider::copy("a shopping list");
    assert!(outsider::comes_to_hold(Some("a shopping list")));

    assert!(!clipboard.take_back(SECRET));
    assert_eq!(outsider::paste().as_deref(), Some("a shopping list"));
}

#[test]
#[ignore = "writes to the system clipboard"]
fn a_hold_lasts_as_long_as_it_was_told_to() {
    let started = Instant::now();
    let hold = std::thread::spawn(|| Clipboard::open().unwrap().hold(SECRET, 3).unwrap());
    assert!(outsider::comes_to_hold(Some(SECRET)), "a held secret cannot be pasted");

    assert_eq!(hold.join().unwrap(), Held { cleared: true });
    // On Wayland the crate's own deadline is over before it began.
    assert!(started.elapsed() >= Duration::from_secs(3), "let go after {:?}", started.elapsed());
    assert!(outsider::comes_to_hold(None), "the hold is over and the secret is still there");
}

#[test]
#[ignore = "writes to the system clipboard"]
fn a_hold_does_not_take_back_what_it_did_not_put_there() {
    let hold = std::thread::spawn(|| Clipboard::open().unwrap().hold(SECRET, 4).unwrap());
    assert!(outsider::comes_to_hold(Some(SECRET)));

    outsider::copy("a shopping list");
    assert_eq!(hold.join().unwrap(), Held { cleared: false });
    assert_eq!(outsider::paste().as_deref(), Some("a shopping list"));
}

/// Where the clipboard keeps the value itself. On Linux somebody has to serve
/// it, so there a hold of zero seconds is a long one.
#[cfg(not(target_os = "linux"))]
#[test]
#[ignore = "writes to the system clipboard"]
fn a_hold_of_zero_seconds_leaves_the_secret_where_it_is() {
    let held = Clipboard::open().unwrap().hold(SECRET, 0).unwrap();
    assert!(!held.cleared);
    let mut clipboard = Clipboard::open().unwrap();
    assert!(clipboard.take_back(SECRET));
}
