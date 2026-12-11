//! End-to-end behaviour of a vault file: what survives a save, what a wrong
//! password gets, and what never reaches the disk.

use sefy_core::{Error, Field, ItemKind, NewItem, Payload, Query, Vault};
use std::fs;
use std::path::PathBuf;

const PASSWORD: &[u8] = b"correct horse battery staple";

struct Fixture {
    _directory: tempfile::TempDir,
    path: PathBuf,
}

fn fixture() -> Fixture {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("notes.bak");
    Fixture {
        _directory: directory,
        path,
    }
}

fn note(text: &str) -> Payload {
    Payload::Note {
        text: text.to_owned(),
    }
}

#[test]
fn items_survive_a_save_and_reopen() {
    let fixture = fixture();

    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let note_id = vault
        .add(NewItem::new("shed", note("combination 4815")).with_tags(["home", "codes"]))
        .unwrap();
    let credential_id = vault
        .add(
            NewItem::new(
                "mail",
                Payload::fields(
                    ItemKind::Login,
                    [
                        Field::public("login", "someone"),
                        Field::secret("password", "hunter2"),
                        Field::public("url", "https://example.invalid"),
                        Field::secret("totp", "JBSWY3DPEHPK3PXP"),
                    ],
                ),
            )
            .with_tags(["mail"]),
        )
        .unwrap();
    vault.save().unwrap();

    let reopened = Vault::open(&fixture.path, PASSWORD).unwrap();

    let restored_note = reopened.get(note_id).unwrap();
    assert_eq!(restored_note.summary.title, "shed");
    assert_eq!(restored_note.summary.kind, ItemKind::Note);
    assert_eq!(restored_note.summary.tags, vec!["codes", "home"]);
    assert_eq!(restored_note.payload, note("combination 4815"));

    let restored_credential = reopened.get(credential_id).unwrap();
    match restored_credential.payload {
        Payload::Fields { fields, .. } => {
            assert_eq!(
                fields.iter().find(|f| f.name == "login").unwrap().value,
                "someone"
            );
            assert_eq!(
                fields.iter().find(|f| f.name == "password").unwrap().value,
                "hunter2"
            );
            assert_eq!(
                fields.iter().find(|f| f.name == "totp").unwrap().value,
                "JBSWY3DPEHPK3PXP"
            );
            assert!(fields.iter().find(|f| f.name == "notes").is_none());
        }
        other => panic!("expected a credential, got {other:?}"),
    }
}

#[test]
fn attachments_come_back_byte_for_byte() {
    let fixture = fixture();
    // Bytes that would break anything treating the payload as text.
    let bytes: Vec<u8> = (0..=255u8).cycle().take(3 * 1024 * 1024 + 7).collect();

    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let id = vault
        .add(NewItem::new(
            "keyfile",
            Payload::File {
                filename: "id_ed25519".to_owned(),
                bytes: bytes.clone(),
            },
        ))
        .unwrap();
    vault.save().unwrap();

    let reopened = Vault::open(&fixture.path, PASSWORD).unwrap();
    match reopened.get(id).unwrap().payload {
        Payload::File {
            filename,
            bytes: restored,
        } => {
            assert_eq!(filename, "id_ed25519");
            assert_eq!(restored, bytes);
        }
        other => panic!("expected a file, got {other:?}"),
    }
}

#[test]
fn a_kept_file_goes_out_whole_in_place_of_what_was_there() {
    let fixture = fixture();
    let bytes: Vec<u8> = (0..=255u8).cycle().take(64 * 1024 + 3).collect();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let file = vault
        .add(NewItem::new(
            "keyfile",
            Payload::File {
                filename: "id_ed25519".to_owned(),
                bytes: bytes.clone(),
            },
        ))
        .unwrap();
    let text = vault.add(NewItem::new("shed", note("4815"))).unwrap();

    let out = tempfile::tempdir().unwrap();
    let target = out.path().join("id_ed25519");
    fs::write(&target, b"what was there before").unwrap();

    assert_eq!(vault.extract(file, &target).unwrap(), bytes.len());
    assert_eq!(fs::read(&target).unwrap(), bytes);
    // Nothing else is left beside it, and nothing named after sefy ever was.
    let names: Vec<String> = fs::read_dir(out.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["id_ed25519"]);

    // A note is not a file: nothing is written.
    let elsewhere = out.path().join("note");
    assert!(matches!(
        vault.extract(text, &elsewhere),
        Err(Error::ItemKindMismatch { .. })
    ));
    assert!(!elsewhere.exists());

    // A folder that is not there is an error, and leaves nothing behind. It
    // names the file asked for, and no other.
    let nowhere = out.path().join("missing").join("id_ed25519");
    let error = vault.extract(file, &nowhere).unwrap_err();
    assert!(matches!(error, Error::Io { .. }), "{error:?}");
    let said = error.to_string();
    assert!(said.starts_with("cannot write "), "{said}");
    assert!(
        !said.contains("at path"),
        "the temporary file is named: {said}"
    );
    assert_eq!(fs::read_dir(out.path()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn a_kept_file_goes_out_readable_by_its_owner_alone() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let file = vault
        .add(NewItem::new(
            "keyfile",
            Payload::File {
                filename: "id_ed25519".to_owned(),
                bytes: b"key".to_vec(),
            },
        ))
        .unwrap();
    let out = tempfile::tempdir().unwrap();
    let target = out.path().join("id_ed25519");

    vault.extract(file, &target).unwrap();

    let mode = fs::metadata(&target).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0, "readable by others: {mode:o}");
}

#[test]
fn wrong_password_does_not_open_the_vault() {
    let fixture = fixture();
    Vault::create(&fixture.path, PASSWORD).unwrap();

    assert!(matches!(
        Vault::open(&fixture.path, b"not the password"),
        Err(Error::WrongPasswordOrNotAVault)
    ));
}

#[test]
fn a_corrupted_file_does_not_open_the_vault() {
    let fixture = fixture();
    Vault::create(&fixture.path, PASSWORD).unwrap();

    let mut bytes = fs::read(&fixture.path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    fs::write(&fixture.path, &bytes).unwrap();

    assert!(matches!(
        Vault::open(&fixture.path, PASSWORD),
        Err(Error::WrongPasswordOrNotAVault)
    ));
}

#[test]
fn an_unrelated_file_does_not_open_as_a_vault() {
    let fixture = fixture();
    // Long enough to clear the size check, so the tag verification is what
    // rejects it.
    fs::write(&fixture.path, vec![0x5au8; 4096]).unwrap();
    assert!(matches!(
        Vault::open(&fixture.path, PASSWORD),
        Err(Error::WrongPasswordOrNotAVault)
    ));

    fs::write(&fixture.path, b"tiny").unwrap();
    assert!(matches!(
        Vault::open(&fixture.path, PASSWORD),
        Err(Error::TooSmall)
    ));
}

#[test]
fn creating_over_an_existing_file_is_refused() {
    let fixture = fixture();
    Vault::create(&fixture.path, PASSWORD).unwrap();

    assert!(matches!(
        Vault::create(&fixture.path, PASSWORD),
        Err(Error::AlreadyExists(_))
    ));
}

#[test]
fn secrets_never_appear_in_the_file() {
    let fixture = fixture();
    let secret = "xyzzy-plugh-secret-string";

    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    vault
        .add(NewItem::new("thing", note(secret)).with_tags(["a-distinctive-tag"]))
        .unwrap();
    vault.save().unwrap();

    let bytes = fs::read(&fixture.path).unwrap();
    for needle in [secret, "a-distinctive-tag", "thing", "SQLite format 3"] {
        assert!(
            !bytes
                .windows(needle.len())
                .any(|window| window == needle.as_bytes()),
            "{needle:?} leaked into the vault file"
        );
    }
}

#[test]
fn saving_leaves_no_other_files_behind() {
    let fixture = fixture();
    let directory = fixture.path.parent().unwrap();

    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    vault.add(NewItem::new("one", note("first"))).unwrap();
    vault.save().unwrap();
    vault.add(NewItem::new("two", note("second"))).unwrap();
    vault.save().unwrap();

    let entries: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries, vec![fixture.path.file_name().unwrap().to_owned()]);
}

#[test]
fn a_failed_save_leaves_the_previous_vault_intact() {
    let fixture = fixture();

    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let id = vault.add(NewItem::new("kept", note("original"))).unwrap();
    vault.save().unwrap();
    let before = fs::read(&fixture.path).unwrap();

    // A directory in place of the temporary file makes the write fail after the
    // vault file already exists.
    let temporary = fixture.path.with_file_name("notes.bak.sefy-tmp");
    fs::create_dir(&temporary).unwrap();

    vault
        .add(NewItem::new("lost", note("never saved")))
        .unwrap();
    assert!(vault.save().is_err());

    assert_eq!(fs::read(&fixture.path).unwrap(), before);
    fs::remove_dir(&temporary).unwrap();

    let reopened = Vault::open(&fixture.path, PASSWORD).unwrap();
    assert_eq!(reopened.list().unwrap().len(), 1);
    assert_eq!(reopened.get(id).unwrap().payload, note("original"));
}

#[test]
fn updates_and_removals_persist() {
    let fixture = fixture();

    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let kept = vault
        .add(NewItem::new("old title", note("old text")).with_tags(["stale"]))
        .unwrap();
    let removed = vault.add(NewItem::new("gone", note("bye"))).unwrap();

    vault
        .update(
            kept,
            Some("new title".to_owned()),
            Some(note("new text")),
            Some(vec!["fresh".to_owned()]),
        )
        .unwrap();
    vault.remove(removed).unwrap();
    vault.save().unwrap();

    let reopened = Vault::open(&fixture.path, PASSWORD).unwrap();
    let item = reopened.get(kept).unwrap();
    assert_eq!(item.summary.title, "new title");
    assert_eq!(item.summary.tags, vec!["fresh"]);
    assert_eq!(item.payload, note("new text"));

    assert!(matches!(reopened.get(removed), Err(Error::ItemNotFound(_))));
    assert_eq!(reopened.tags().unwrap(), vec![("fresh".to_owned(), 1)]);
}

#[test]
fn an_items_kind_cannot_change() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let id = vault.add(NewItem::new("note", note("text"))).unwrap();

    let result = vault.update(
        id,
        None,
        Some(Payload::fields(
            ItemKind::Login,
            [Field::public("login", ""), Field::secret("password", "")],
        )),
        None,
    );
    assert!(matches!(result, Err(Error::ItemKindMismatch { .. })));

    // The rejected edit changed nothing.
    assert_eq!(vault.get(id).unwrap().payload, note("text"));
}

#[test]
fn removing_a_missing_item_is_an_error() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    assert!(matches!(vault.remove(404), Err(Error::ItemNotFound(404))));
}

#[test]
fn search_filters_by_text_kind_and_tags() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();

    let bank_note = vault
        .add(NewItem::new("bank pin", note("1234")).with_tags(["money", "home"]))
        .unwrap();
    let bank_login = vault
        .add(
            NewItem::new(
                "bank login",
                Payload::fields(
                    ItemKind::Login,
                    [
                        Field::public("login", "customer"),
                        Field::secret("password", "s3cret"),
                        Field::public("url", "https://bank.invalid"),
                    ],
                ),
            )
            .with_tags(["money"]),
        )
        .unwrap();
    vault
        .add(NewItem::new("grocery list", note("milk")).with_tags(["home"]))
        .unwrap();

    let ids = |summaries: Vec<sefy_core::ItemSummary>| {
        let mut ids: Vec<i64> = summaries.into_iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids
    };

    assert_eq!(
        ids(vault.search(&Query::all().text("bank")).unwrap()),
        vec![bank_note, bank_login]
    );
    assert_eq!(
        ids(vault
            .search(&Query::all().text("bank").kind(ItemKind::Note))
            .unwrap()),
        vec![bank_note]
    );
    assert_eq!(
        ids(vault.search(&Query::all().tags(["money", "home"])).unwrap()),
        vec![bank_note]
    );
    // Matches inside a credential's fields, not just its title.
    assert_eq!(
        ids(vault.search(&Query::all().text("customer")).unwrap()),
        vec![bank_login]
    );
    assert_eq!(vault.list().unwrap().len(), 3);
}

#[test]
fn search_is_case_insensitive_and_takes_wildcards_literally() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();

    let literal = vault.add(NewItem::new("100% cotton", note("tag"))).unwrap();
    vault.add(NewItem::new("plain", note("nothing"))).unwrap();

    assert_eq!(
        vault.search(&Query::all().text("COTTON")).unwrap()[0].id,
        literal
    );

    let percent = vault.search(&Query::all().text("100%")).unwrap();
    assert_eq!(percent.len(), 1);
    assert_eq!(percent[0].id, literal);

    // A bare wildcard matches a literal one, not every item.
    let wildcard = vault.search(&Query::all().text("%")).unwrap();
    assert_eq!(wildcard.len(), 1);
    assert_eq!(wildcard[0].id, literal);
    assert!(vault.search(&Query::all().text("_")).unwrap().is_empty());
}

#[test]
fn attachment_bytes_are_not_searched() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    vault
        .add(NewItem::new(
            "blob",
            Payload::File {
                filename: "notes.txt".to_owned(),
                bytes: b"a needle hidden in the bytes".to_vec(),
            },
        ))
        .unwrap();

    assert!(
        vault
            .search(&Query::all().text("needle"))
            .unwrap()
            .is_empty()
    );
    assert_eq!(vault.search(&Query::all().text("blob")).unwrap().len(), 1);
}

#[test]
fn changing_the_password_rewrites_the_file() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let id = vault.add(NewItem::new("thing", note("text"))).unwrap();
    vault.save().unwrap();

    vault.change_password(b"a different password").unwrap();

    assert!(matches!(
        Vault::open(&fixture.path, PASSWORD),
        Err(Error::WrongPasswordOrNotAVault)
    ));
    let reopened = Vault::open(&fixture.path, b"a different password").unwrap();
    assert_eq!(reopened.get(id).unwrap().payload, note("text"));
}

#[test]
fn changing_the_password_reseals_the_copies_beside_the_vault() {
    // A copy left under the retired password is one more file that password
    // still opens — and retiring it is usually why it was changed.
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    vault.add(NewItem::new("thing", note("before"))).unwrap();
    vault.save().unwrap();
    let kept = sefy_core::copies::keep(&fixture.path).unwrap().unwrap();
    let taken = fs::metadata(&kept).unwrap().modified().unwrap();
    // Not this vault's at all: it must come through untouched.
    let stranger = sefy_core::copies::path(&fixture.path, 2);
    fs::write(
        &stranger,
        b"somebody else's file, sealed under who knows what",
    )
    .unwrap();

    let change = vault.change_password(b"a different password").unwrap();

    assert_eq!(change.resealed, 1);
    assert_eq!(change.left, vec![stranger.clone()]);
    assert!(matches!(
        Vault::open(&kept, PASSWORD),
        Err(Error::WrongPasswordOrNotAVault)
    ));
    let copy = Vault::open(&kept, b"a different password").unwrap();
    assert_eq!(copy.list().unwrap()[0].title, "thing");
    assert_eq!(
        fs::metadata(&kept).unwrap().modified().unwrap(),
        taken,
        "re-sealing is not taking a copy; the copy keeps its time"
    );
    assert_eq!(
        fs::read(&stranger).unwrap(),
        b"somebody else's file, sealed under who knows what"
    );
}

#[test]
fn a_save_is_counted_and_a_read_is_not() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let created = vault.writes();
    vault.list().unwrap();
    assert_eq!(vault.writes(), created, "reading writes nothing");

    vault.add(NewItem::new("thing", note("text"))).unwrap();
    vault.save().unwrap();

    assert_eq!(vault.writes(), created + 1);
}

#[test]
fn a_vault_opens_on_a_machine_that_never_saw_it() {
    // Nothing in the file may depend on where it was written: a vault created
    // in one directory must open verbatim from another.
    let origin = fixture();
    let mut vault = Vault::create(&origin.path, PASSWORD).unwrap();
    let id = vault
        .add(NewItem::new("portable", note("travels")))
        .unwrap();
    vault.save().unwrap();
    let bytes = fs::read(&origin.path).unwrap();

    let elsewhere = tempfile::tempdir().unwrap();
    let copy = elsewhere.path().join("unrelated-name");
    fs::write(&copy, &bytes).unwrap();

    let opened = Vault::open(&copy, PASSWORD).unwrap();
    assert_eq!(opened.get(id).unwrap().payload, note("travels"));
}

#[test]
fn a_reference_resolves_by_id_and_by_title() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let bank = vault.add(NewItem::new("bank", note("4815"))).unwrap();
    vault
        .add(NewItem::new("grocery list", note("milk")))
        .unwrap();

    assert_eq!(vault.resolve(&bank.to_string()).unwrap().id, bank);
    assert_eq!(vault.resolve("bank").unwrap().id, bank);
    assert_eq!(vault.resolve("BANK").unwrap().id, bank);
    // Substring of a title, and a match on the note's text.
    assert_eq!(
        vault.resolve("groc").unwrap().id,
        vault.resolve("milk").unwrap().id
    );
}

#[test]
fn an_exact_title_wins_over_substring_matches() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let exact = vault.add(NewItem::new("mail", note("a"))).unwrap();
    vault.add(NewItem::new("mail — work", note("b"))).unwrap();
    vault.add(NewItem::new("mailing list", note("c"))).unwrap();

    assert_eq!(vault.resolve("mail").unwrap().id, exact);
}

#[test]
fn an_ambiguous_reference_reports_its_candidates() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    vault
        .add(NewItem::new("mail — personal", note("a")))
        .unwrap();
    vault.add(NewItem::new("mail — work", note("b"))).unwrap();

    match vault.resolve("mail") {
        Err(Error::Ambiguous {
            reference,
            candidates,
        }) => {
            assert_eq!(reference, "mail");
            assert_eq!(candidates.len(), 2);
        }
        other => panic!("expected an ambiguity, got {other:?}"),
    }
}

#[test]
fn a_reference_matching_nothing_is_an_error() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    vault.add(NewItem::new("bank", note("4815"))).unwrap();

    assert!(matches!(vault.resolve("nowhere"), Err(Error::NotFound(_))));
    assert!(matches!(vault.resolve("   "), Err(Error::NotFound(_))));
    // A number with no such id falls through to the text search, not silence.
    assert!(matches!(vault.resolve("9999"), Err(Error::NotFound(_))));
}

#[test]
fn a_numeric_title_stays_reachable_when_no_such_id_exists() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let numeric = vault.add(NewItem::new("2024", note("archive"))).unwrap();

    assert_eq!(vault.resolve("2024").unwrap().id, numeric);
}

#[test]
fn an_empty_password_is_accepted() {
    // Weak, but the caller's business; the library must not silently refuse it.
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, b"").unwrap();
    let id = vault.add(NewItem::new("thing", note("text"))).unwrap();
    vault.save().unwrap();

    assert_eq!(
        Vault::open(&fixture.path, b"")
            .unwrap()
            .get(id)
            .unwrap()
            .payload,
        note("text")
    );
}

#[test]
fn every_item_carries_a_distinct_uuid() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let first = vault.add(NewItem::new("one", note("a"))).unwrap();
    let second = vault.add(NewItem::new("two", note("b"))).unwrap();

    let one = vault.summary(first).unwrap().uuid;
    let two = vault.summary(second).unwrap().uuid;

    assert_ne!(one, two);
    // Hyphenated version 4, the shape every other tool expects to see.
    assert_eq!(one.len(), 36);
    assert_eq!(one.as_bytes()[14], b'4');
}

#[test]
fn a_uuid_survives_saving_and_reopening() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let id = vault.add(NewItem::new("thing", note("text"))).unwrap();
    let before = vault.summary(id).unwrap().uuid;
    vault.save().unwrap();

    let reopened = Vault::open(&fixture.path, PASSWORD).unwrap();
    assert_eq!(reopened.summary(id).unwrap().uuid, before);
}

#[test]
fn editing_an_item_leaves_its_identity_alone() {
    // The identity is the item, not its contents: renaming must not make it a
    // different item to a merge on the other machine.
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    let id = vault.add(NewItem::new("before", note("text"))).unwrap();
    let before = vault.summary(id).unwrap().uuid;

    vault
        .update(id, Some("after".to_owned()), Some(note("other")), None)
        .unwrap();

    assert_eq!(vault.summary(id).unwrap().uuid, before);
}

/// Builds a vault file the way 0.1.x wrote one: schema 1, no `uuid` column.
///
/// Generated rather than committed as a binary fixture, so the test states the
/// old shape in the open instead of hiding it in bytes nobody can read.
fn write_legacy_vault(path: &std::path::Path, password: &[u8]) {
    let mut connection = rusqlite::Connection::open_in_memory().unwrap();
    connection
        .execute_batch(
            "PRAGMA journal_mode = MEMORY;
             CREATE TABLE items (
                 id         INTEGER PRIMARY KEY,
                 title      TEXT    NOT NULL,
                 kind       TEXT    NOT NULL,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE notes (
                 item_id INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
                 text    TEXT NOT NULL
             );
             CREATE TABLE credentials (
                 item_id  INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
                 login    TEXT NOT NULL,
                 password TEXT NOT NULL,
                 url      TEXT,
                 totp     TEXT,
                 notes    TEXT
             );
             CREATE TABLE files (
                 item_id  INTEGER PRIMARY KEY REFERENCES items(id) ON DELETE CASCADE,
                 filename TEXT NOT NULL,
                 bytes    BLOB NOT NULL
             );
             CREATE TABLE tags (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
             CREATE TABLE item_tags (
                 item_id INTEGER NOT NULL REFERENCES items(id) ON DELETE CASCADE,
                 tag_id  INTEGER NOT NULL REFERENCES tags(id)  ON DELETE CASCADE,
                 PRIMARY KEY (item_id, tag_id)
             );
             INSERT INTO items (id, title, kind, created_at, updated_at)
                 VALUES (1, 'old note', 'note', 100, 100);
             INSERT INTO notes (item_id, text) VALUES (1, 'written before uuids');
             PRAGMA user_version = 1;",
        )
        .unwrap();

    let database = connection.serialize(rusqlite::MAIN_DB).unwrap().to_vec();
    let sealed = sefy_core::format::encode(password, &database).unwrap();
    fs::write(path, sealed).unwrap();
}

#[test]
fn a_vault_written_before_uuids_still_opens() {
    let fixture = fixture();
    write_legacy_vault(&fixture.path, PASSWORD);

    let vault = Vault::open(&fixture.path, PASSWORD).unwrap();
    let item = vault.get(1).unwrap();

    assert_eq!(item.summary.title, "old note");
    assert_eq!(item.payload, note("written before uuids"));
}

#[test]
fn opening_an_old_vault_gives_its_items_an_identity() {
    let fixture = fixture();
    write_legacy_vault(&fixture.path, PASSWORD);

    let vault = Vault::open(&fixture.path, PASSWORD).unwrap();
    let uuid = vault.summary(1).unwrap().uuid;

    assert_eq!(uuid.len(), 36, "an item without a uuid must be given one");
}

#[test]
fn an_identity_assigned_on_migration_is_then_permanent() {
    // Migrating twice must not hand the same item a second identity: the whole
    // point is that another machine can still recognise it.
    let fixture = fixture();
    write_legacy_vault(&fixture.path, PASSWORD);

    let mut vault = Vault::open(&fixture.path, PASSWORD).unwrap();
    let assigned = vault.summary(1).unwrap().uuid;
    vault.save().unwrap();

    let reopened = Vault::open(&fixture.path, PASSWORD).unwrap();
    assert_eq!(reopened.summary(1).unwrap().uuid, assigned);
}

/// Two vaults holding the same item, as two machines would after a copy.
fn two_copies() -> (Fixture, Fixture, String) {
    let here = fixture();
    let there = fixture();

    let mut origin = Vault::create(&here.path, PASSWORD).unwrap();
    let id = origin.add(NewItem::new("bank", note("original"))).unwrap();
    let uuid = origin.summary(id).unwrap().uuid;
    origin.save().unwrap();

    fs::copy(&here.path, &there.path).unwrap();
    (here, there, uuid)
}

#[test]
fn merging_brings_across_what_is_missing() {
    let (here, there, _) = two_copies();

    let mut other = Vault::open(&there.path, PASSWORD).unwrap();
    other.add(NewItem::new("added there", note("new"))).unwrap();
    other.save().unwrap();

    let mut vault = Vault::open(&here.path, PASSWORD).unwrap();
    let report = sefy_core::merge(&mut vault, &other).unwrap();

    assert_eq!(report.added.len(), 1);
    assert_eq!(report.unchanged, 1);
    assert!(report.conflicts.is_empty());
    assert_eq!(
        vault
            .get(vault.resolve("added there").unwrap().id)
            .unwrap()
            .payload,
        note("new")
    );
}

#[test]
fn merging_identical_vaults_changes_nothing() {
    let (here, there, _) = two_copies();

    let mut vault = Vault::open(&here.path, PASSWORD).unwrap();
    let other = Vault::open(&there.path, PASSWORD).unwrap();
    let report = sefy_core::merge(&mut vault, &other).unwrap();

    assert!(report.is_empty());
    assert_eq!(report.unchanged, 1);
    assert_eq!(vault.list().unwrap().len(), 1);
}

#[test]
fn a_newer_version_from_the_other_side_wins() {
    let (here, there, uuid) = two_copies();

    let mut other = Vault::open(&there.path, PASSWORD).unwrap();
    let their_id = other.find_by_uuid(&uuid).unwrap().unwrap();
    other
        .update(their_id, None, Some(note("changed there")), None)
        .unwrap();
    other.save().unwrap();

    let mut vault = Vault::open(&here.path, PASSWORD).unwrap();
    let report = sefy_core::merge(&mut vault, &other).unwrap();

    // This side never moved from the version the other side started from, so
    // there is nothing to conflict with: the other side is simply ahead.
    assert_eq!(report.updated.len(), 1);
    assert!(report.conflicts.is_empty());
    let id = vault.find_by_uuid(&uuid).unwrap().unwrap();
    assert_eq!(vault.get(id).unwrap().payload, note("changed there"));
    assert_eq!(
        vault.earlier_versions(id).unwrap(),
        1,
        "the original is kept"
    );
}

#[test]
fn an_older_copy_from_the_other_side_changes_nothing_here() {
    // The mirror image: this side moved on, the other did not. Its contents
    // are a version this side has already been past.
    let (here, there, uuid) = two_copies();
    let other = Vault::open(&there.path, PASSWORD).unwrap();

    let mut vault = Vault::open(&here.path, PASSWORD).unwrap();
    let id = vault.find_by_uuid(&uuid).unwrap().unwrap();
    vault
        .update(id, None, Some(note("changed here")), None)
        .unwrap();

    let report = sefy_core::merge(&mut vault, &other).unwrap();

    assert_eq!(report.unchanged, 1);
    assert!(report.conflicts.is_empty());
    assert_eq!(vault.get(id).unwrap().payload, note("changed here"));
}

#[test]
fn history_that_arrives_twice_is_kept_once() {
    // A sync runs again and again between the same two copies, and each time
    // the other side's history comes along whole. Keeping it by the versions'
    // own identity is what stops it from doubling every time.
    let (here, there, uuid) = two_copies();

    let mut other = Vault::open(&there.path, PASSWORD).unwrap();
    let their_id = other.find_by_uuid(&uuid).unwrap().unwrap();
    for text in ["second", "third", "fourth"] {
        other
            .update(their_id, None, Some(note(text)), None)
            .unwrap();
    }
    other.save().unwrap();

    let mut vault = Vault::open(&here.path, PASSWORD).unwrap();
    let id = vault.find_by_uuid(&uuid).unwrap().unwrap();

    let first = sefy_core::merge(&mut vault, &other).unwrap();
    let after_first = vault.history(id).unwrap();
    let second = sefy_core::merge(&mut vault, &other).unwrap();
    let after_second = vault.history(id).unwrap();

    assert_eq!(first.versions, 2, "second and third came across");
    assert_eq!(after_first.len(), 4, "original, second, third, fourth");
    assert!(second.is_empty(), "{second:?}");
    assert_eq!(after_second, after_first);

    // And merged back the other way, nothing is new over there either.
    let mut other = other;
    let back = sefy_core::merge(&mut other, &vault).unwrap();
    assert!(back.is_empty(), "{back:?}");
    assert_eq!(other.history(their_id).unwrap().len(), 4);
}

#[test]
fn a_conflict_travels_back_as_history_rather_than_as_a_new_conflict() {
    // After a conflict is settled on one machine, syncing the result back to
    // the other must not raise it again there: the other machine's version is
    // in the history it receives, so it is simply behind.
    let (here, there, uuid) = two_copies();

    let mut other = Vault::open(&there.path, PASSWORD).unwrap();
    let their_id = other.find_by_uuid(&uuid).unwrap().unwrap();
    other
        .update(their_id, None, Some(note("changed there")), None)
        .unwrap();

    let mut vault = Vault::open(&here.path, PASSWORD).unwrap();
    let id = vault.find_by_uuid(&uuid).unwrap().unwrap();
    vault
        .update(id, None, Some(note("changed here")), None)
        .unwrap();

    let there_to_here = sefy_core::merge(&mut vault, &other).unwrap();
    assert_eq!(there_to_here.conflicts.len(), 1);

    let here_to_there = sefy_core::merge(&mut other, &vault).unwrap();
    assert!(
        here_to_there.conflicts.is_empty(),
        "settled once, not twice: {here_to_there:?}"
    );
    assert_eq!(
        other.get(their_id).unwrap().payload,
        vault.get(id).unwrap().payload,
        "both machines now agree"
    );
    assert_eq!(
        other.history(their_id).unwrap().len(),
        vault.history(id).unwrap().len(),
        "and hold the same history"
    );
}

#[test]
fn merging_never_deletes() {
    // An item missing on the other side is not evidence of a deletion: from
    // here, "removed there" and "added here" look exactly the same.
    let (here, there, _) = two_copies();

    let mut vault = Vault::open(&here.path, PASSWORD).unwrap();
    vault
        .add(NewItem::new("only here", note("keep me")))
        .unwrap();

    let other = Vault::open(&there.path, PASSWORD).unwrap();
    sefy_core::merge(&mut vault, &other).unwrap();

    assert!(vault.resolve("only here").is_ok());
}

#[test]
fn a_merge_survives_reopening() {
    let (here, there, _) = two_copies();

    let mut other = Vault::open(&there.path, PASSWORD).unwrap();
    other.add(NewItem::new("from there", note("new"))).unwrap();
    other.save().unwrap();

    let mut vault = Vault::open(&here.path, PASSWORD).unwrap();
    sefy_core::merge(&mut vault, &other).unwrap();

    let reopened = Vault::open(&here.path, PASSWORD).unwrap();
    assert_eq!(reopened.list().unwrap().len(), 2);
    assert!(reopened.resolve("from there").is_ok());
}

#[test]
fn two_vaults_that_never_met_merge_without_collisions() {
    // Separately created vaults share no identities, so everything is new.
    let here = fixture();
    let there = fixture();

    let mut vault = Vault::create(&here.path, PASSWORD).unwrap();
    vault.add(NewItem::new("mine", note("a"))).unwrap();

    let mut other = Vault::create(&there.path, b"a different password").unwrap();
    other.add(NewItem::new("theirs", note("b"))).unwrap();
    other.save().unwrap();

    let report = sefy_core::merge(&mut vault, &other).unwrap();

    assert_eq!(report.added.len(), 1);
    assert_eq!(report.unchanged, 0);
    assert!(report.conflicts.is_empty());
    assert_eq!(vault.list().unwrap().len(), 2);
}

#[test]
fn an_item_inserted_by_an_older_build_is_given_an_identity() {
    // A migrated vault stays readable — and writable — by 0.1.x, which knows
    // nothing about uuids and leaves the column NULL. Finding `user_version`
    // already current is therefore no proof that every row has an identity.
    let fixture = fixture();
    write_legacy_vault(&fixture.path, PASSWORD);

    // Migrate it, as opening with this build does.
    let mut vault = Vault::open(&fixture.path, PASSWORD).unwrap();
    vault.save().unwrap();

    // Now do what the older build does: insert without a uuid, leaving
    // user_version at 2.
    let sealed = fs::read(&fixture.path).unwrap();
    let database = sefy_core::format::decode(PASSWORD, &sealed).unwrap();
    let mut connection = rusqlite::Connection::open_in_memory().unwrap();
    connection
        .deserialize_read_exact(
            rusqlite::MAIN_DB,
            std::io::Cursor::new(&database[..]),
            database.len(),
            false,
        )
        .unwrap();
    connection
        .execute_batch(
            "INSERT INTO items (title, kind, created_at, updated_at)
                 VALUES ('added by 0.1.x', 'note', 200, 200);
             INSERT INTO notes (item_id, text)
                 VALUES (last_insert_rowid(), 'no uuid on this one');",
        )
        .unwrap();
    let bytes = connection.serialize(rusqlite::MAIN_DB).unwrap().to_vec();
    fs::write(
        &fixture.path,
        sefy_core::format::encode(PASSWORD, &bytes).unwrap(),
    )
    .unwrap();

    // Reading it must work, and the newcomer must come out with an identity.
    let reopened = Vault::open(&fixture.path, PASSWORD).unwrap();
    let items = reopened.list().unwrap();
    assert_eq!(items.len(), 2);
    for item in items {
        assert_eq!(item.uuid.len(), 36, "{:?} has no identity", item.title);
    }
}

#[test]
fn a_status_describes_the_file_and_names_nothing_inside_it() {
    let fixture = fixture();

    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    vault
        .add(NewItem::new("tax office pin", note("8152")).with_tags(["paperwork"]))
        .unwrap();
    vault.save().unwrap();
    // A copy beside the vault, the way a merge leaves one.
    sefy_core::copies::keep(&fixture.path).unwrap();

    let status = vault.status().unwrap();

    assert_eq!(status.path, fixture.path);
    assert_eq!(
        status.size,
        Some(fs::metadata(&fixture.path).unwrap().len()),
        "the size is the file's, not the database's"
    );
    assert_eq!(status.stats, vault.stats().unwrap());
    assert_eq!(status.copies.len(), 1);
    assert_eq!(status.copies[0].number, 1);
    assert_eq!(status.sealing, sefy_core::SEALING);

    // The whole value, the way a front end would serialise it: no title, no
    // tag, no contents anywhere in it.
    let everything = format!("{status:?}");
    for secret in ["tax office pin", "paperwork", "8152"] {
        assert!(
            !everything.contains(secret),
            "the status carries {secret:?}: {everything}"
        );
    }
}

#[test]
fn a_status_of_a_file_that_went_missing_still_answers() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    vault.save().unwrap();
    fs::remove_file(&fixture.path).unwrap();

    // The vault is open in memory; what is gone is only what the disk says.
    let status = vault.status().unwrap();
    assert_eq!(status.size, None);
    assert!(status.copies.is_empty());
}

#[test]
fn a_save_leaves_alone_a_file_it_did_not_read() {
    let fixture = fixture();
    Vault::create(&fixture.path, PASSWORD).unwrap();

    let mut behind = Vault::open(&fixture.path, PASSWORD).unwrap();
    let mut ahead = Vault::open(&fixture.path, PASSWORD).unwrap();
    assert!(behind.is_current());

    ahead.add(NewItem::new("theirs", note("kept"))).unwrap();
    ahead.save().unwrap();
    assert!(!behind.is_current());
    assert!(ahead.is_current());

    behind.add(NewItem::new("mine", note("stale"))).unwrap();
    let before = fs::read(&fixture.path).unwrap();
    assert!(matches!(behind.save(), Err(Error::ChangedOnDisk(_))));
    assert_eq!(
        fs::read(&fixture.path).unwrap(),
        before,
        "the file was touched"
    );
    assert_eq!(behind.writes(), 0);

    let titles: Vec<String> = Vault::open(&fixture.path, PASSWORD)
        .unwrap()
        .list()
        .unwrap()
        .into_iter()
        .map(|item| item.title)
        .collect();
    assert_eq!(titles, ["theirs"]);
}

#[test]
fn saving_again_is_not_a_change_from_elsewhere() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    for title in ["first", "second", "third"] {
        vault.add(NewItem::new(title, note("x"))).unwrap();
        vault.save().unwrap();
    }
    assert!(vault.is_current());
    assert_eq!(vault.writes(), 4);
}

#[test]
fn a_file_removed_under_an_open_vault_does_not_come_back() {
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    fs::remove_file(&fixture.path).unwrap();

    assert!(!vault.is_current());
    assert!(matches!(vault.save(), Err(Error::ChangedOnDisk(_))));
    assert!(!fixture.path.exists(), "a wiped vault was written back");
}

#[test]
fn reload_takes_up_what_was_written_elsewhere() {
    let fixture = fixture();
    Vault::create(&fixture.path, PASSWORD).unwrap();

    let mut mine = Vault::open(&fixture.path, PASSWORD).unwrap();
    assert!(!mine.reload().unwrap(), "nothing had changed");

    let mut theirs = Vault::open(&fixture.path, PASSWORD).unwrap();
    theirs.add(NewItem::new("theirs", note("kept"))).unwrap();
    theirs.save().unwrap();

    assert!(mine.reload().unwrap());
    assert!(mine.is_current());
    mine.add(NewItem::new("mine", note("too"))).unwrap();
    mine.save().unwrap();

    let reopened = Vault::open(&fixture.path, PASSWORD).unwrap();
    assert_eq!(reopened.list().unwrap().len(), 2);
}

#[test]
fn a_file_that_will_not_open_leaves_what_is_in_memory() {
    let fixture = fixture();
    Vault::create(&fixture.path, PASSWORD).unwrap();
    let mut mine = Vault::open(&fixture.path, PASSWORD).unwrap();
    mine.add(NewItem::new("still here", note("x"))).unwrap();
    mine.save().unwrap();

    // A sync client halfway through replacing it, or a file under another
    // password: either way, what was read stays readable, and nothing is written.
    let other = fixture.path.with_extension("other");
    Vault::create(&other, b"another password").unwrap();
    fs::copy(&other, &fixture.path).unwrap();

    assert!(matches!(
        mine.reload(),
        Err(Error::WrongPasswordOrNotAVault)
    ));
    assert_eq!(mine.list().unwrap().len(), 1);
    assert!(matches!(mine.save(), Err(Error::ChangedOnDisk(_))));
}

#[test]
fn a_refused_password_change_leaves_the_old_password_in_charge() {
    let fixture = fixture();
    Vault::create(&fixture.path, PASSWORD).unwrap();
    let mut behind = Vault::open(&fixture.path, PASSWORD).unwrap();
    let mut ahead = Vault::open(&fixture.path, PASSWORD).unwrap();
    ahead.add(NewItem::new("theirs", note("x"))).unwrap();
    ahead.save().unwrap();

    assert!(matches!(
        behind.change_password(b"new password"),
        Err(Error::ChangedOnDisk(_))
    ));

    // The file still opens under the old one, and this value still seals with
    // it: caught up, what it writes opens with the old password.
    assert!(behind.reload().unwrap());
    behind.add(NewItem::new("mine", note("x"))).unwrap();
    behind.save().unwrap();
    assert_eq!(
        Vault::open(&fixture.path, PASSWORD)
            .unwrap()
            .list()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn a_vault_says_how_long_things_stay_out_and_keeps_saying_it() {
    use sefy_core::Policy;
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    assert_eq!(vault.policy().unwrap(), Policy::default());

    let set = Policy {
        lock_after_seconds: 300,
        clipboard_seconds: 90,
    };
    vault.set_policy(set).unwrap();
    vault.save().unwrap();

    let reopened = Vault::open(&fixture.path, PASSWORD).unwrap();
    assert_eq!(reopened.policy().unwrap(), set);
}

#[test]
fn a_vault_cannot_be_set_to_what_is_not_on_offer() {
    use sefy_core::Policy;
    let fixture = fixture();
    let mut vault = Vault::create(&fixture.path, PASSWORD).unwrap();
    for policy in [
        Policy {
            lock_after_seconds: 1,
            clipboard_seconds: 45,
        },
        Policy {
            lock_after_seconds: 900,
            clipboard_seconds: 0,
        },
    ] {
        assert!(matches!(
            vault.set_policy(policy),
            Err(Error::PolicyNotOffered)
        ));
    }
    assert_eq!(vault.policy().unwrap(), Policy::default());
}

#[test]
fn a_merge_leaves_each_copy_its_own_policy() {
    use sefy_core::Policy;
    let directory = tempfile::tempdir().unwrap();
    let mut here = Vault::create(directory.path().join("here"), PASSWORD).unwrap();
    let mut there = Vault::create(directory.path().join("there"), PASSWORD).unwrap();
    there
        .set_policy(Policy {
            lock_after_seconds: 60,
            clipboard_seconds: 15,
        })
        .unwrap();
    there.add(NewItem::new("theirs", note("x"))).unwrap();
    there.save().unwrap();

    sefy_core::merge(&mut here, &there).unwrap();
    assert_eq!(here.list().unwrap().len(), 1);
    assert_eq!(here.policy().unwrap(), Policy::default());
}
