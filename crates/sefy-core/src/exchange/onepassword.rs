//! 1Password's own export, 1PUX: a ZIP whose `export.data` is JSON - accounts,
//! their vaults, the vaults' items - with the attached files beside it.
//! `https://support.1password.com/1pux-format/` describes it.
//!
//! An item has a category and, whatever that is, the same shape: the username
//! and password a browser would fill, notes, and sections of fields, each value
//! wrapped in the name of its type. Categories sefy has a kind for map onto it
//! by the fields' ids, which stay English whatever language the app was in; any
//! other becomes a login when it holds a username or a password, and otherwise
//! what [`shelve`] makes of it.
//!
//! The last values of an item's password come along as `passwordHistory` and
//! become its earlier versions.

use super::archive::Archive;
use super::parts::{self, Part, Shape, shelve, written_out};
use super::{Entry, Lineage, Outcome, Owner, Reading, Record, Replaced, json_reason, rewound, title_or, unplaced};
use crate::error::{Error, Result};
use crate::expiry;
use crate::model::{ItemKind, NewItem, Payload};
use crate::{db, time};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Data {
    accounts: Vec<Account>,
}

#[derive(Deserialize)]
struct Account {
    vaults: Option<Vec<Folder>>,
}

/// What 1Password calls a vault.
#[derive(Deserialize)]
struct Folder {
    attrs: Option<FolderAttributes>,
    items: Option<Vec<Item>>,
}

#[derive(Deserialize)]
struct FolderAttributes {
    uuid: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    uuid: Option<String>,
    created_at: Option<i64>,
    updated_at: Option<i64>,
    state: Option<String>,
    category_uuid: Option<String>,
    #[serde(default)]
    details: Details,
    #[serde(default)]
    overview: Overview,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Details {
    login_fields: Option<Vec<LoginField>>,
    notes_plain: Option<String>,
    sections: Option<Vec<Section>>,
    password_history: Option<Vec<PastPassword>>,
    /// The one value of an item of the Password category.
    password: Option<String>,
    document_attributes: Option<Document>,
}

#[derive(Default, Deserialize)]
struct Overview {
    title: Option<String>,
    url: Option<String>,
    urls: Option<Vec<Address>>,
    tags: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Address {
    url: Option<String>,
}

/// A form field the browser extension saw when it saved the login.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoginField {
    value: Option<String>,
    name: Option<String>,
    /// The export writes the first of these; its description says the second.
    field_type: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    designation: Option<String>,
}

#[derive(Deserialize)]
struct Section {
    title: Option<String>,
    fields: Option<Vec<SectionField>>,
}

#[derive(Deserialize)]
struct SectionField {
    title: Option<String>,
    id: Option<String>,
    value: Option<Value>,
}

#[derive(Deserialize)]
struct PastPassword {
    value: Option<String>,
    time: Option<i64>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    file_name: Option<String>,
    document_id: Option<String>,
}

/// Categories, as 1Password numbers them.
const LOGIN: &str = "001";
const CARD: &str = "002";
const SECURE_NOTE: &str = "003";
const PASSWORD: &str = "005";
const DOCUMENT: &str = "006";
const BANK: &str = "101";
const WIFI: &str = "109";
const API_CREDENTIAL: &str = "112";
const SSH_KEY: &str = "114";

/// What a category sefy has no kind for is, in a phrase for the report.
fn category(number: &str) -> String {
    let known = match number {
        "004" => "an identity",
        "100" => "a software license",
        "102" => "a database",
        "103" => "a driver's license",
        "104" => "an outdoor license",
        "105" => "a membership",
        "106" => "a passport",
        "107" => "a rewards program",
        "108" => "a social security number",
        "110" => "a server",
        "111" => "an email account",
        "113" => "a medical record",
        "115" => "a crypto wallet",
        "" => return "an item with no category".to_owned(),
        other => return format!("a 1Password item of category {other}"),
    };
    known.to_owned()
}

/// Reads `export.data` into entries, taking attachments from the archive it
/// came in, when there is one.
pub(super) fn read(body: &str, mut archive: Option<Archive<'_>>) -> Result<Reading> {
    let data: Data = serde_json::from_str(body)
        .map_err(|error| Error::UnreadableImport { format: "a 1Password export", reason: json_reason(&error) })?;

    let folders: Vec<Folder> =
        data.accounts.into_iter().flat_map(|account| account.vaults.unwrap_or_default()).collect();
    // A name every item would carry tells nothing about any of them.
    let several =
        folders.iter().filter(|folder| folder.items.as_ref().is_some_and(|items| !items.is_empty())).count() > 1;

    let mut reading = Reading::default();
    for folder in folders {
        let attributes = folder.attrs.unwrap_or(FolderAttributes { uuid: None, name: None });
        let place = Place { id: attributes.uuid.unwrap_or_default(), tag: attributes.name.filter(|_| several) };
        for item in folder.items.unwrap_or_default() {
            read_item(item, &place, archive.as_mut(), &mut reading)?;
        }
    }
    Ok(reading)
}

/// The vault an item was in: part of its identity, and a tag when there are
/// several.
struct Place {
    id: String,
    tag: Option<String>,
}

/// A field of a section, with the id its template gave it.
struct Given {
    id: String,
    part: Part,
}

/// Everything an item holds, out of its sections.
#[derive(Default)]
struct Held {
    fields: Vec<Given>,
    files: Vec<Document>,
}

fn read_item(item: Item, place: &Place, archive: Option<&mut Archive<'_>>, reading: &mut Reading) -> Result<()> {
    let Item { details, overview, .. } = item;
    let designated = |designation: &str| {
        details
            .login_fields
            .iter()
            .flatten()
            .find(|field| field.designation.as_deref() == Some(designation))
            .and_then(|field| field.value.clone())
            .unwrap_or_default()
    };
    let username = designated("username");
    let password = match designated("password") {
        empty if empty.is_empty() => details.password.clone().unwrap_or_default(),
        password => password,
    };
    let urls = addresses(&overview);
    let title =
        title_or(overview.title.as_deref().unwrap_or(""), urls.first().map(String::as_str).unwrap_or(""), &username);

    let mut tags = overview.tags.clone().unwrap_or_default();
    tags.extend(place.tag.clone());
    match item.state.as_deref() {
        None | Some("" | "active") => {}
        // Put away rather than thrown away: it comes along, and says so.
        Some("archived") => tags.push("archived".to_owned()),
        Some(_) => {
            reading.notice(&title, Outcome::NotImported, "in the trash");
            return Ok(());
        }
    }

    let mut held = Held::default();
    for section in details.sections.into_iter().flatten() {
        let heading = section.title.unwrap_or_default();
        for field in section.fields.into_iter().flatten() {
            take(field, &heading, &title, &mut held, reading);
        }
    }
    let number = item.category_uuid.as_deref().unwrap_or("");
    let notes = details.notes_plain.as_deref().unwrap_or("");

    // The name the item's own password went under, for its earlier values.
    let mut own_password = None;
    let payload = match number {
        SECURE_NOTE | DOCUMENT => {
            let parts: Vec<Part> = held.fields.into_iter().map(|given| given.part).collect();
            if number == SECURE_NOTE && !parts.is_empty() {
                reading.notice(&title, Outcome::Reshaped, "a note with fields of its own; they are added to its text");
            }
            let text = written_out(notes, &parts);
            (!text.trim().is_empty()).then_some(Payload::Note { text })
        }
        _ => {
            let kind = kind_of(number, &held.fields, !username.is_empty() || !password.is_empty());
            match kind {
                None => {
                    let parts: Vec<Part> = held.fields.into_iter().map(|given| given.part).collect();
                    shelve(&category(number), &parts, notes, &title, reading)
                }
                Some(kind) => {
                    let mut record = Record::new(kind.clone());
                    record.put("login", &username, Some(false));
                    own_password = record.put("password", &password, Some(true));
                    for url in &urls {
                        record.put("url", url, Some(false));
                    }
                    for field in details.login_fields.iter().flatten() {
                        form_field(field, &mut record);
                    }
                    for Given { id, part } in settled(&kind, held.fields) {
                        let name = known_as(&kind, &id).unwrap_or(&part.name);
                        let given = parts::put(&mut record, name, &part, &title, reading);
                        if own_password.is_none() && matches!(id.as_str(), "password" | "pop_password") {
                            own_password = given;
                        }
                    }
                    record.put("notes", notes, None);
                    record.into_payload()
                }
            }
        }
    };

    let mut files = held.files;
    if let Some(document) = details.document_attributes {
        files.insert(0, document);
    }
    let (mut attached, missing) = fetch(files, archive)?;

    let uuid = item.uuid.as_deref().map(|id| db::derived_uuid(&format!("sefy: 1Password item {id} in {}", place.id)));
    let (created_at, updated_at) = (item.created_at, item.updated_at);
    let entry = |payload: Payload, lineage: Lineage| Entry {
        uuid: uuid.clone(),
        item: NewItem::new(title.clone(), payload).with_tags(tags.clone()),
        created_at,
        updated_at,
        lineage,
        notices: Vec::new(),
    };

    for name in &missing {
        reading.notice(&title, Outcome::InPart, format!("its attachment {name:?} is not in the file"));
    }
    match payload {
        Some(payload) => {
            let history = details.password_history.unwrap_or_default();
            let earlier = earlier(&payload, history, own_password, created_at, &title, reading);
            reading.push(entry(payload, Lineage::Earlier(earlier)));
        }
        // The item is its one file and nothing else.
        None if attached.len() == 1 => {
            let (_, filename, bytes) = attached.remove(0);
            reading.push(entry(Payload::File { filename, bytes }, Lineage::Earlier(Vec::new())));
        }
        None if attached.is_empty() => {
            let reason = match missing.first() {
                Some(name) => format!("its file {name:?} is not in the export"),
                None => "nothing in it but a name".to_owned(),
            };
            reading.notice(&title, Outcome::NotImported, reason);
        }
        None => {}
    }

    let owner = Owner { title: &title, uuid: uuid.as_deref(), tags: &tags, created_at, updated_at };
    for (id, filename, bytes) in attached {
        reading.attach(&owner, &id, filename, bytes);
    }
    Ok(())
}

/// The kind an item becomes, or `None` for a category sefy has none for and
/// that holds nothing one signs in with.
fn kind_of(number: &str, fields: &[Given], signs_in: bool) -> Option<ItemKind> {
    match number {
        LOGIN | PASSWORD => Some(ItemKind::Login),
        CARD => Some(ItemKind::Card),
        BANK => Some(ItemKind::Bank),
        WIFI => Some(ItemKind::Wifi),
        API_CREDENTIAL => Some(ItemKind::ApiToken),
        SSH_KEY => Some(ItemKind::SshKey),
        _ => (signs_in || fields.iter().any(|given| known_as(&ItemKind::Login, &given.id) == Some("password")))
            .then_some(ItemKind::Login),
    }
}

/// The name sefy has for a field 1Password's own templates define.
fn known_as(kind: &ItemKind, id: &str) -> Option<&'static str> {
    Some(match (kind, id) {
        (ItemKind::Login, "username" | "pop_username") => "login",
        (ItemKind::Login, "password" | "pop_password") => "password",
        (ItemKind::Login, "url") => "url",
        (ItemKind::Card, "ccnum") => "number",
        (ItemKind::Card, "cardholder") => "holder",
        (ItemKind::Card, "cvv") => "cvv",
        (ItemKind::Card, "expiry") => expiry::FIELD,
        (ItemKind::Card, "type") => "brand",
        (ItemKind::Card | ItemKind::Bank, "pin" | "telephonePin") => "pin",
        (ItemKind::Bank, "accountNo") => "account",
        (ItemKind::Bank, "owner") => "holder",
        (ItemKind::Bank, "bankName") => "bank",
        (ItemKind::Bank, "routingNo") => "routing",
        (ItemKind::Bank, "swift") => "swift",
        (ItemKind::Bank, "iban") => "iban",
        (ItemKind::Wifi, "network_name") => "ssid",
        (ItemKind::Wifi, "wireless_password") => "password",
        (ItemKind::Wifi, "wireless_security") => "security",
        (ItemKind::ApiToken, "credential") => "token",
        (ItemKind::ApiToken, "expires") => expiry::FIELD,
        _ => return None,
    })
}

/// Bank details with the account and the code that routes to it in the one
/// place sefy has for each: whichever of the two ways 1Password writes them was
/// filled in, and the other under its own name when both were.
fn settled(kind: &ItemKind, mut fields: Vec<Given>) -> Vec<Given> {
    if *kind != ItemKind::Bank {
        return fields;
    }
    for (only, main) in [("iban", "accountNo"), ("swift", "routingNo")] {
        if !fields.iter().any(|given| given.id == main)
            && let Some(given) = fields.iter_mut().find(|given| given.id == only)
        {
            given.id = main.to_owned();
        }
    }
    for given in &mut fields {
        if given.id == "iban" {
            given.part.shape = Shape::Secret;
        }
    }
    fields
}

/// Sorts one field of a section into what the item holds.
fn take(field: SectionField, heading: &str, title: &str, held: &mut Held, reading: &mut Reading) {
    let name = field.title.unwrap_or_default();
    let id = field.id.unwrap_or_default();
    let Some((kind, value)) = field.value.as_ref().and_then(Value::as_object).and_then(|value| value.iter().next())
    else {
        return;
    };
    let mut add = |id: &str, name: &str, value: String, shape: Shape| {
        if !value.trim().is_empty() {
            let part = Part { section: heading.to_owned(), name: name.to_owned(), value, shape };
            held.fields.push(Given { id: id.to_owned(), part });
        }
    };
    match kind.as_str() {
        "concealed" | "creditCardNumber" => add(&id, &name, scalar(value), Shape::Secret),
        "totp" => add(&id, &name, scalar(value), Shape::Totp),
        "date" => add(&id, &name, value.as_i64().map(day).unwrap_or_default(), Shape::Public),
        "monthYear" => add(&id, &name, value.as_i64().and_then(month).unwrap_or_default(), Shape::Public),
        "email" => {
            let address = value.get("email_address").map_or_else(|| scalar(value), scalar);
            add(&id, &name, address, Shape::Public);
        }
        "ssoLogin" => add(&id, &name, value.get("provider").map(scalar).unwrap_or_default(), Shape::Public),
        "menu" if id == "wireless_security" => add(&id, &name, security(&scalar(value)), Shape::Public),
        "address" => {
            let lines: Vec<String> = ["street", "city", "state", "zip", "country"]
                .iter()
                .filter_map(|key| value.get(key).map(scalar).filter(|line| !line.trim().is_empty()))
                .collect();
            // A country is filled in on every address, given or not.
            if lines.len() > 1 {
                add(&id, &name, lines.join(", "), Shape::Public);
            }
        }
        "sshKey" => {
            let about = |key: &str| value.pointer(&format!("/metadata/{key}")).map(scalar).unwrap_or_default();
            add("", "private-key", value.get("privateKey").map(scalar).unwrap_or_default(), Shape::Secret);
            add("", "public-key", about("publicKey"), Shape::Public);
            add("", "fingerprint", about("fingerprint"), Shape::Public);
        }
        "file" => held.files.extend(Document::deserialize(value).ok()),
        "reference" if !value.is_null() => {
            reading.notice(
                title,
                Outcome::InPart,
                format!("its link {name:?} is left out: it only points at another item"),
            );
        }
        "string" | "url" | "phone" | "menu" | "gender" | "creditCardType" => {
            add(&id, &name, scalar(value), Shape::Public);
        }
        // A type 1Password added since: hidden, because nobody here knows what
        // it is.
        _ => {
            let value = if value.is_object() || value.is_array() { value.to_string() } else { scalar(value) };
            add(&id, &name, value, Shape::Secret);
        }
    }
}

/// Adds a form field that is neither the username nor the password: what a
/// person typed into a third box of a sign-in form.
fn form_field(field: &LoginField, record: &mut Record) {
    if matches!(field.designation.as_deref(), Some("username" | "password")) {
        return;
    }
    let value = field.value.as_deref().unwrap_or("");
    let name = field.name.as_deref().unwrap_or("");
    let secret = match field.field_type.as_deref().or(field.kind.as_deref()) {
        Some("P") => true,
        Some("T" | "E" | "U" | "N" | "A" | "TEL") => false,
        // Checkboxes, buttons and hidden inputs: the form's state, not the
        // account's.
        _ => return,
    };
    if !name.trim().is_empty() {
        record.put(name, value, Some(secret));
    }
}

/// The item's addresses, each once, the main one first.
fn addresses(overview: &Overview) -> Vec<String> {
    let mut urls: Vec<String> = Vec::new();
    let listed = overview.urls.iter().flatten().filter_map(|address| address.url.clone());
    for url in overview.url.clone().into_iter().chain(listed) {
        if !url.trim().is_empty() && !urls.contains(&url) {
            urls.push(url);
        }
    }
    urls
}

/// The bytes of an item's files, and the names of those the archive does not
/// have.
#[allow(clippy::type_complexity)]
fn fetch(
    files: Vec<Document>,
    archive: Option<&mut Archive<'_>>,
) -> Result<(Vec<(String, String, Vec<u8>)>, Vec<String>)> {
    let mut found = Vec::new();
    let mut missing = Vec::new();
    let mut archive = archive;
    for file in files {
        let id = file.document_id.unwrap_or_default();
        let name = file.file_name.unwrap_or_else(|| "file".to_owned());
        // Named by its id, with the file's own name after it.
        let path = archive.as_deref().filter(|_| !id.is_empty()).and_then(|archive| {
            archive.find(|path| path.strip_prefix("files/").is_some_and(|file| file.starts_with(&id)))
        });
        match (path, archive.as_deref_mut()) {
            (Some(path), Some(archive)) => found.push((id, name, archive.read(&path)?.to_vec())),
            _ => missing.push(name),
        }
    }
    Ok((found, missing))
}

/// The item's earlier contents, rebuilt from the passwords 1Password kept.
fn earlier(
    current: &Payload,
    history: Vec<PastPassword>,
    own_password: Option<String>,
    created: Option<i64>,
    title: &str,
    reading: &mut Reading,
) -> Vec<(i64, Payload)> {
    let old: Vec<PastPassword> =
        history.into_iter().filter(|past| past.value.as_deref().is_some_and(|value| !value.is_empty())).collect();
    let Some(field) = own_password else {
        unplaced(reading, title, old.len());
        return Vec::new();
    };
    let replaced = old
        .into_iter()
        .map(|past| Replaced {
            until: past.time.unwrap_or(0),
            field: field.clone(),
            value: past.value.unwrap_or_default(),
        })
        .collect();
    rewound(current, replaced, created)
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

/// The day a Unix time falls on: `2027-01-31`.
fn day(at: i64) -> String {
    let (year, month, day) = time::civil_from_days(at.div_euclid(86_400));
    format!("{year:04}-{month:02}-{day:02}")
}

/// A month written as one number, `202701`, the way sefy keeps one: `2027-01`.
fn month(number: i64) -> Option<String> {
    let (year, month) = (number / 100, number % 100);
    ((1000..10_000).contains(&year) && (1..=12).contains(&month)).then(|| format!("{year:04}-{month:02}"))
}

/// A wireless security menu's choice, in words.
fn security(choice: &str) -> String {
    match choice {
        "none" => "open",
        "wep" => "WEP",
        "wpa" => "WPA",
        "wpa2p" => "WPA2 Personal",
        "wpa2e" => "WPA2 Enterprise",
        "wpa3p" => "WPA3 Personal",
        "wpa3e" => "WPA3 Enterprise",
        other => other,
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_come_out_the_way_sefy_keeps_them() {
        assert_eq!(day(1_798_761_599), "2026-12-31");
        assert_eq!(day(-1), "1969-12-31");
        assert_eq!(month(202_701).as_deref(), Some("2027-01"));
        assert_eq!(month(202_713), None);
        assert_eq!(month(0), None);
    }

    #[test]
    fn an_address_is_listed_once_with_the_main_one_first() {
        let overview: Overview = serde_json::from_str(
            r#"{"url": "https://b.example", "urls": [{"url": "https://a.example"}, {"url": "https://b.example"}, {"url": ""}]}"#,
        )
        .unwrap();
        assert_eq!(addresses(&overview), ["https://b.example", "https://a.example"]);
    }
}
