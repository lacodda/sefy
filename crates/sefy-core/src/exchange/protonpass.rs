//! Proton Pass's own export: a ZIP holding `Proton Pass/data.json`, with the
//! attached files under `Proton Pass/files`, or that JSON on its own.
//!
//! Vaults by their ids, each with items of a named type: a login, a card, a
//! Wi-Fi network, an SSH key and a note have sefy kinds; an alias is an address
//! and becomes a login holding it; an identity and an item of a person's own
//! making become what [`shelve`] makes of them. A folder becomes a tag with its
//! path, `Work/Clients`.
//!
//! Proton Pass keeps no earlier values in the file, so there are none to bring.

use super::archive::Archive;
use super::parts::{self, Part, Shape, shelve, written_out};
use super::{Entry, Lineage, Outcome, Owner, Reading, Record, UNREADABLE_TOTP, json_reason, title_or};
use crate::error::{Error, Result};
use crate::expiry;
use crate::model::{ItemKind, NewItem, Payload};
use crate::{db, time};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    encrypted: bool,
    vaults: BTreeMap<String, Folder>,
}

/// What Proton Pass calls a vault.
#[derive(Deserialize)]
struct Folder {
    name: Option<String>,
    folders: Option<Vec<Subfolder>>,
    items: Option<Vec<Item>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Subfolder {
    folder_id: String,
    parent_folder_id: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    item_id: Option<String>,
    folder_id: Option<String>,
    data: Contents,
    state: Option<u32>,
    alias_email: Option<String>,
    create_time: Option<i64>,
    modify_time: Option<i64>,
    files: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contents {
    #[serde(default)]
    metadata: Metadata,
    extra_fields: Option<Vec<Value>>,
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    content: Map<String, Value>,
}

#[derive(Default, Deserialize)]
struct Metadata {
    name: Option<String>,
    note: Option<String>,
}

/// An item's state, as Proton Pass numbers it.
const TRASHED: u32 = 2;

/// The export Proton Pass offers first, locked with a passphrase.
pub(super) fn sealed() -> Error {
    Error::SealedImport {
        format: "Proton Pass export",
        advice: "export again from Proton Pass choosing ZIP or JSON, not the \
                 PGP-encrypted file",
    }
}

/// Reads `data.json` into entries, taking attachments from the archive it came
/// in, when there is one.
pub(super) fn read(body: &str, mut archive: Option<Archive<'_>>) -> Result<Reading> {
    let data: Data = serde_json::from_str(body)
        .map_err(|error| Error::UnreadableImport { format: "a Proton Pass export", reason: json_reason(&error) })?;
    if data.encrypted {
        return Err(sealed());
    }
    // A name every item would carry tells nothing about any of them.
    let several =
        data.vaults.values().filter(|vault| vault.items.as_ref().is_some_and(|items| !items.is_empty())).count() > 1;

    let mut reading = Reading::default();
    for (id, vault) in data.vaults {
        let folders = vault.folders.unwrap_or_default();
        for item in vault.items.unwrap_or_default() {
            let mut tags: Vec<String> = Vec::new();
            tags.extend(item.folder_id.as_deref().and_then(|folder| path_of(folder, &folders)));
            tags.extend(vault.name.clone().filter(|_| several));
            read_item(item, &id, tags, archive.as_mut(), &mut reading)?;
        }
    }
    Ok(reading)
}

fn read_item(
    item: Item,
    vault: &str,
    tags: Vec<String>,
    archive: Option<&mut Archive<'_>>,
    reading: &mut Reading,
) -> Result<()> {
    let Contents { metadata, extra_fields, kind, content } = item.data;
    let text = |key: &str| content.get(key).map(scalar).unwrap_or_default();
    let kind = kind.unwrap_or_default();
    let notes = metadata.note.unwrap_or_default();

    // One box for the account until 1.18, two since; whichever was filled is
    // what one signs in with.
    let email = text("itemEmail");
    let username = [text("itemUsername"), text("username"), email.clone()]
        .into_iter()
        .find(|name| !name.trim().is_empty())
        .unwrap_or_default();
    let urls = addresses(&content);
    let title =
        title_or(metadata.name.as_deref().unwrap_or(""), urls.first().map(String::as_str).unwrap_or(""), &username);
    if item.state == Some(TRASHED) {
        reading.notice(&title, Outcome::NotImported, "in the trash");
        return Ok(());
    }

    let mut extra: Vec<Part> = extra_fields.iter().flatten().filter_map(|field| part_of(field, "")).collect();
    for section in list(&content, "sections").chain(list(&content, "extraSections")) {
        let heading = section.get("sectionName").map(scalar).unwrap_or_default();
        extra.extend(list_of(section.get("sectionFields")).filter_map(|field| part_of(field, &heading)));
    }

    let mut record = None;
    let payload = match kind.as_str() {
        "login" => {
            let login = record.insert(Record::new(ItemKind::Login));
            login.put("login", &username, None);
            login.put("password", &text("password"), None);
            for url in &urls {
                login.put("url", url, None);
            }
            if !login.put_totp(&text("totpUri")) {
                reading.notice(&title, Outcome::Reshaped, UNREADABLE_TOTP);
            }
            if email != username {
                login.put("email", &email, Some(false));
            }
            if list(&content, "passkeys").next().is_some() {
                reading.notice(
                    &title,
                    Outcome::InPart,
                    "its passkey stays in Proton Pass: sefy does not hold passkeys",
                );
            }
            None
        }
        "alias" => {
            let alias = record.insert(Record::new(ItemKind::Login));
            alias.put("login", item.alias_email.as_deref().unwrap_or(""), None);
            reading.notice(
                &title,
                Outcome::Reshaped,
                "an alias, kept as a login holding its address; Proton goes on forwarding it",
            );
            None
        }
        "creditCard" => {
            let card = record.insert(Record::new(ItemKind::Card));
            card.put("number", &text("number"), None);
            card.put("holder", &text("cardholderName"), None);
            card.put(expiry::FIELD, &text("expirationDate"), None);
            card.put("cvv", &text("verificationNumber"), None);
            card.put("pin", &text("pin"), None);
            None
        }
        "wifi" => {
            let wifi = record.insert(Record::new(ItemKind::Wifi));
            wifi.put("ssid", &text("ssid"), None);
            wifi.put("password", &text("password"), None);
            wifi.put("security", security(content.get("security")), None);
            None
        }
        "sshKey" => {
            let key = record.insert(Record::new(ItemKind::SshKey));
            key.put("private-key", &text("privateKey"), None);
            key.put("public-key", &text("publicKey"), None);
            None
        }
        "note" => {
            if !extra.is_empty() {
                reading.notice(&title, Outcome::Reshaped, "a note with fields of its own; they are added to its text");
            }
            let text = written_out(&notes, &extra);
            (!text.trim().is_empty()).then_some(Payload::Note { text })
        }
        other => {
            let mut fields = if other == "identity" { identity(&content) } else { Vec::new() };
            fields.append(&mut extra);
            let what = match other {
                "identity" => "an identity".to_owned(),
                "custom" => "an item of your own making".to_owned(),
                "" => "a Proton Pass item with no type".to_owned(),
                other => format!("a Proton Pass item of type {other}"),
            };
            shelve(&what, &fields, &notes, &title, reading)
        }
    };
    let payload = match record {
        Some(mut record) => {
            for part in &extra {
                parts::put(&mut record, &part.name, part, &title, reading);
            }
            record.put("notes", &notes, None);
            record.into_payload()
        }
        None => payload,
    };

    let (mut attached, missing) = fetch(item.files.unwrap_or_default(), archive)?;
    let uuid = item.item_id.as_deref().map(|id| db::derived_uuid(&format!("sefy: Proton Pass item {id} in {vault}")));
    let (created_at, updated_at) = (item.create_time, item.modify_time);
    let entry = |payload: Payload| Entry {
        uuid: uuid.clone(),
        item: NewItem::new(title.clone(), payload).with_tags(tags.clone()),
        created_at,
        updated_at,
        lineage: Lineage::Earlier(Vec::new()),
        notices: Vec::new(),
    };

    for name in &missing {
        reading.notice(&title, Outcome::InPart, format!("its attachment {name:?} is not in the file"));
    }
    match payload {
        Some(payload) => reading.push(entry(payload)),
        // The item is its one file and nothing else.
        None if attached.len() == 1 => {
            let (_, filename, bytes) = attached.remove(0);
            reading.push(entry(Payload::File { filename, bytes }));
        }
        None if attached.is_empty() => {
            let reason = match missing.first() {
                Some(name) => format!("its attachment {name:?} is not in the file"),
                None => "nothing in it but a name".to_owned(),
            };
            reading.notice(&title, Outcome::NotImported, reason);
        }
        None => {}
    }
    let owner = Owner { title: &title, uuid: uuid.as_deref(), tags: &tags, created_at, updated_at };
    for (path, filename, bytes) in attached {
        reading.attach(&owner, &path, filename, bytes);
    }
    Ok(())
}

/// A folder's path from its vault, `Work/Clients`.
fn path_of(folder: &str, folders: &[Subfolder]) -> Option<String> {
    let mut names = Vec::new();
    let mut next = Some(folder);
    // Bounded by the number of folders: a file that puts a folder inside itself
    // is wrong, not endless.
    while let Some(id) = next.filter(|_| names.len() < folders.len()) {
        let Some(found) = folders.iter().find(|candidate| candidate.folder_id == id) else {
            break;
        };
        names.push(found.name.as_deref().unwrap_or("").trim());
        next = found.parent_folder_id.as_deref();
    }
    names.retain(|name| !name.is_empty());
    names.reverse();
    (!names.is_empty()).then(|| names.join("/"))
}

/// A login's addresses, each once. The newer list holds them all; the older one
/// beside it repeats those the browser fills on.
fn addresses(content: &Map<String, Value>) -> Vec<String> {
    let mut urls: Vec<String> = Vec::new();
    let newer = list(content, "autofillUrls").filter_map(|entry| entry.get("url")).map(scalar);
    for url in newer.chain(list(content, "urls").map(scalar)) {
        if !url.trim().is_empty() && !urls.contains(&url) {
            urls.push(url);
        }
    }
    urls
}

/// A field a person added to an item: a name, a type, and the value under a key
/// that depends on the type.
fn part_of(field: &Value, section: &str) -> Option<Part> {
    let data = field.get("data")?;
    let shape = match field.get("type").and_then(Value::as_str) {
        Some("text" | "timestamp") => Shape::Public,
        Some("totp") => Shape::Totp,
        // A type added since is hidden along with those that are: nobody here
        // knows what it is.
        _ => Shape::Secret,
    };
    let value = match data.get("timestamp") {
        Some(at) => date(at),
        None => data.get("content").or_else(|| data.get("totpUri")).map_or_else(|| scalar(data), scalar),
    };
    (!value.trim().is_empty()).then(|| Part {
        section: section.to_owned(),
        name: field.get("fieldName").map(scalar).unwrap_or_default(),
        value,
        shape,
    })
}

/// A date field's day, whether written as one or as seconds.
fn date(at: &Value) -> String {
    let seconds = at.get("seconds").unwrap_or(at);
    match seconds.as_i64().or_else(|| seconds.as_str().and_then(|text| text.parse().ok())) {
        Some(seconds) => {
            let (year, month, day) = time::civil_from_days(seconds.div_euclid(86_400));
            format!("{year:04}-{month:02}-{day:02}")
        }
        // Already a date: the day of it.
        None => scalar(at).split('T').next().unwrap_or("").to_owned(),
    }
}

/// An identity's filled-in fields, in the order the app shows them, with those
/// a person added after them.
fn identity(content: &Map<String, Value>) -> Vec<Part> {
    const ORDER: [&str; 27] = [
        "fullName",
        "firstName",
        "middleName",
        "lastName",
        "birthdate",
        "gender",
        "email",
        "phoneNumber",
        "secondPhoneNumber",
        "organization",
        "streetAddress",
        "floor",
        "zipOrPostalCode",
        "city",
        "county",
        "stateOrProvince",
        "countryOrRegion",
        "socialSecurityNumber",
        "passportNumber",
        "licenseNumber",
        "website",
        "xHandle",
        "company",
        "jobTitle",
        "workEmail",
        "workPhoneNumber",
        "personalWebsite",
    ];
    let place = |key: &str| ORDER.iter().position(|known| *known == key).unwrap_or(ORDER.len());
    let mut fields: Vec<(&String, String)> =
        content.iter().map(|(key, value)| (key, scalar(value))).filter(|(_, value)| !value.trim().is_empty()).collect();
    fields.sort_by_key(|(key, _)| place(key));

    let mut parts: Vec<Part> = fields
        .into_iter()
        .map(|(key, value)| Part { section: String::new(), name: super::words(key), value, shape: Shape::Public })
        .collect();
    for key in ["extraPersonalDetails", "extraAddressDetails", "extraContactDetails", "extraWorkDetails"] {
        parts.extend(list(content, key).filter_map(|field| part_of(field, "")));
    }
    parts
}

/// An item's attachments out of the archive: the path each had, its name and
/// its bytes; and the names of those that are not there.
#[allow(clippy::type_complexity)]
fn fetch(
    files: Vec<String>,
    archive: Option<&mut Archive<'_>>,
) -> Result<(Vec<(String, String, Vec<u8>)>, Vec<String>)> {
    let mut found = Vec::new();
    let mut missing = Vec::new();
    let mut archive = archive;
    for file in files {
        let path = archive
            .as_deref()
            .and_then(|archive| archive.find(|path| path.rsplit_once("files/").is_some_and(|(_, name)| name == file)));
        match (path, archive.as_deref_mut()) {
            (Some(path), Some(archive)) => {
                let bytes = archive.read(&path)?.to_vec();
                let name = plain_name(&file);
                found.push((file, name, bytes));
            }
            _ => missing.push(plain_name(&file)),
        }
    }
    Ok((found, missing))
}

/// An attachment's own name, out of the one it has in the archive: Proton Pass
/// puts a fingerprint before the extension, `scan.1f3a9c0b72e4.pdf`, so that two
/// files of one name do not collide.
fn plain_name(file: &str) -> String {
    let is_mark = |part: &str| part.len() > 8 && part.len() <= 16 && part.bytes().all(|byte| byte.is_ascii_hexdigit());
    let Some((rest, last)) = file.rsplit_once('.') else {
        return file.to_owned();
    };
    if is_mark(last) {
        return rest.to_owned();
    }
    match rest.rsplit_once('.') {
        Some((base, mark)) if is_mark(mark) => format!("{base}.{last}"),
        _ => file.to_owned(),
    }
}

/// A network's security, numbered in some versions and named in others.
fn security(value: Option<&Value>) -> &str {
    match value.and_then(Value::as_i64) {
        Some(1) => "WPA",
        Some(2) => "WPA2",
        Some(3) => "WPA3",
        Some(4) => "WEP",
        Some(_) => "",
        None => value.and_then(Value::as_str).unwrap_or(""),
    }
}

fn list<'a>(content: &'a Map<String, Value>, key: &str) -> impl Iterator<Item = &'a Value> {
    list_of(content.get(key))
}

fn list_of(value: Option<&Value>) -> impl Iterator<Item = &Value> {
    value.and_then(Value::as_array).into_iter().flatten()
}

/// A plain value as text; empty for `null` and for anything with parts.
fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(id: &str, parent: Option<&str>, name: &str) -> Subfolder {
        Subfolder { folder_id: id.to_owned(), parent_folder_id: parent.map(str::to_owned), name: Some(name.to_owned()) }
    }

    #[test]
    fn a_folder_is_named_by_its_path() {
        let folders = [folder("b", Some("a"), "Clients"), folder("a", None, "Work")];
        assert_eq!(path_of("b", &folders).as_deref(), Some("Work/Clients"));
        assert_eq!(path_of("a", &folders).as_deref(), Some("Work"));
        assert_eq!(path_of("gone", &folders), None);

        // Inside itself: an end is reached all the same.
        let circle = [folder("a", Some("b"), "A"), folder("b", Some("a"), "B")];
        assert_eq!(path_of("a", &circle).as_deref(), Some("B/A"));
    }

    #[test]
    fn an_attachment_gets_its_own_name_back() {
        assert_eq!(plain_name("scan.1f3a9c0b72e4.pdf"), "scan.pdf");
        assert_eq!(plain_name("LICENSE.1f3a9c0b72e4"), "LICENSE");
        assert_eq!(plain_name("archive.tar.1f3a9c0b72e4.gz"), "archive.tar.gz");
        // Hexadecimal by accident, and short: part of the name.
        assert_eq!(plain_name("photo.bad"), "photo.bad");
        assert_eq!(plain_name("report.2024.pdf"), "report.2024.pdf");
        assert_eq!(plain_name("README"), "README");
    }

    #[test]
    fn a_date_reads_the_same_however_it_is_written() {
        for written in
            [r#""2027-01-31""#, r#""2027-01-31T10:00:00Z""#, "1801353600", r#"{"seconds": "1801353600", "nanos": 0}"#]
        {
            assert_eq!(date(&serde_json::from_str(written).unwrap()), "2027-01-31", "{written}");
        }
    }
}
