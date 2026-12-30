//! The exports that come as an archive: 1Password's `.1pux` and Proton Pass's
//! ZIP. Built here the way the programs build them; every value is synthetic.

use sefy_core::{Error, Format, ImportReport, ItemKind, Outcome, Payload, Vault, exchange};
use std::io::{Cursor, Write};
use std::path::PathBuf;
use zip::write::SimpleFileOptions;

const PASSWORD: &[u8] = b"correct horse battery staple";

struct Fixture {
    _directory: tempfile::TempDir,
    path: PathBuf,
}

fn fixture() -> Fixture {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("notes.bak");
    Fixture { _directory: directory, path }
}

fn empty_vault(fixture: &Fixture) -> Vault {
    Vault::create(&fixture.path, PASSWORD).unwrap()
}

/// An archive of these files, half of them compressed: 1Password compresses,
/// Proton Pass does not, and neither says so anywhere but in the archive.
fn packed(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (index, (name, bytes)) in files.iter().enumerate() {
        let method = if index % 2 == 0 { zip::CompressionMethod::Deflated } else { zip::CompressionMethod::Stored };
        writer.start_file(*name, SimpleFileOptions::default().compression_method(method)).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn payload_of(vault: &Vault, title: &str) -> Payload {
    vault.get(vault.resolve(title).unwrap().id).unwrap().payload
}

fn field(payload: &Payload, name: &str) -> Option<(String, bool)> {
    payload.field(name).map(|field| (field.value.clone(), field.secret))
}

fn public(value: &str) -> Option<(String, bool)> {
    Some((value.to_owned(), false))
}

fn secret(value: &str) -> Option<(String, bool)> {
    Some((value.to_owned(), true))
}

fn text_of(vault: &Vault, title: &str) -> String {
    match payload_of(vault, title) {
        Payload::Note { text } => text,
        other => panic!("{title:?} is a {}", other.kind()),
    }
}

fn said_about<'a>(report: &'a ImportReport, title: &str) -> Vec<(Outcome, &'a str)> {
    let about = report.notices.iter().filter(|notice| notice.title == title);
    about.map(|notice| (notice.outcome, notice.reason.as_str())).collect()
}

fn added(report: &ImportReport) -> Vec<(ItemKind, usize)> {
    report.added.clone()
}

// ---------------------------------------------------------------------------
// 1Password

const ONEPASSWORD: &str = r##"{
  "accounts": [{
    "attrs": { "accountName": "Ada", "email": "ada@example.invalid", "uuid": "ACCOUNT", "domain": "https://my.1password.com/" },
    "vaults": [
      { "attrs": { "uuid": "vaultone", "desc": "", "name": "Private", "type": "P" }, "items": [
        { "uuid": "itemmail", "favIndex": 1, "createdAt": 1704067200, "updatedAt": 1709337600, "state": "active", "categoryUuid": "001",
          "details": {
            "loginFields": [
              { "value": "ada", "id": "", "name": "user", "fieldType": "T", "designation": "username" },
              { "value": "current", "id": "", "name": "pass", "fieldType": "P", "designation": "password" },
              { "value": "lovelace-ltd", "id": "", "name": "tenant", "fieldType": "T", "designation": "" },
              { "value": "✓", "id": "", "name": "remember", "fieldType": "C", "designation": "" }
            ],
            "notesPlain": "the main one",
            "sections": [
              { "title": "", "name": "add more", "fields": [
                { "title": "one-time password", "id": "TOTP_x", "value": { "totp": "otpauth://totp/mail?secret=JBSWY3DPEHPK3PXP" } }
              ] },
              { "title": "Recovery", "name": "Section_1", "fields": [
                { "title": "password", "id": "F1", "value": { "concealed": "abc-def" } },
                { "title": "asked on", "id": "F2", "value": { "date": 1801353600 } },
                { "title": "backup address", "id": "F3", "value": { "email": { "email_address": "spare@example.invalid", "provider": null } } },
                { "title": "sign in with", "id": "F4", "value": { "ssoLogin": { "provider": "github" } } },
                { "title": "related", "id": "F5", "value": { "reference": "itemcard" } },
                { "title": "from the future", "id": "F6", "value": { "hologram": { "depth": 3 } } },
                { "title": "scan", "id": "F7", "value": { "file": { "fileName": "codes.txt", "documentId": "docone", "decryptedSize": 5 } } },
                { "title": "empty", "id": "F8", "value": { "string": "" } },
                { "title": "never set", "id": "F9", "value": { "monthYear": null } }
              ] }
            ],
            "passwordHistory": [ { "value": "previous", "time": 1706745600 }, { "value": "first", "time": 1705276800 } ]
          },
          "overview": { "subtitle": "ada", "title": "mail", "url": "https://mail.example.invalid", "tags": ["home"],
            "urls": [ { "label": "website", "url": "https://mail.example.invalid" }, { "label": "website", "url": "https://webmail.example.invalid" } ] } },
        { "uuid": "itemcard", "createdAt": 1704067200, "updatedAt": 1704067200, "state": "active", "categoryUuid": "002",
          "details": { "sections": [
            { "title": "", "fields": [
              { "title": "cardholder name", "id": "cardholder", "value": { "string": "A LOVELACE" } },
              { "title": "type", "id": "type", "value": { "menu": "visa" } },
              { "title": "number", "id": "ccnum", "value": { "creditCardNumber": "4111111111111111" } },
              { "title": "verification number", "id": "cvv", "value": { "concealed": "123" } },
              { "title": "expiry date", "id": "expiry", "value": { "monthYear": 202903 } }
            ] },
            { "title": "Additional Details", "name": "details", "fields": [
              { "title": "PIN", "id": "pin", "value": { "concealed": "0000" } }
            ] }
          ] }, "overview": { "title": "visa" } },
        { "uuid": "itemnote", "createdAt": 1, "updatedAt": 1, "state": "active", "categoryUuid": "003",
          "details": { "notesPlain": "combination 4815", "sections": [
            { "title": "Where", "fields": [ { "title": "floor", "id": "f", "value": { "string": "2" } } ] } ] },
          "overview": { "title": "shed" } },
        { "uuid": "itemonly", "createdAt": 1, "updatedAt": 1, "state": "active", "categoryUuid": "005",
          "details": { "password": "alone" }, "overview": { "title": "just a password" } },
        { "uuid": "itemdoc", "createdAt": 1, "updatedAt": 1, "state": "active", "categoryUuid": "006",
          "details": { "documentAttributes": { "fileName": "deed.pdf", "documentId": "doctwo", "decryptedSize": 4 } },
          "overview": { "title": "the deed" } },
        { "uuid": "itemlost", "createdAt": 1, "updatedAt": 1, "state": "active", "categoryUuid": "006",
          "details": { "documentAttributes": { "fileName": "lost.pdf", "documentId": "docthree", "decryptedSize": 4 } },
          "overview": { "title": "a lost one" } },
        { "uuid": "itembin", "createdAt": 1, "updatedAt": 1, "state": "deleted", "categoryUuid": "001", "details": {},
          "overview": { "title": "thrown away" } },
        { "uuid": "itemblank", "createdAt": 1, "updatedAt": 1, "state": "active", "categoryUuid": "001",
          "details": { "loginFields": [], "sections": null, "passwordHistory": [] }, "overview": { "title": "blank" } }
      ] },
      { "attrs": { "uuid": "vaulttwo", "desc": "", "name": "Work", "type": "U" }, "items": [
        { "uuid": "itembank", "createdAt": 1, "updatedAt": 1, "state": "active", "categoryUuid": "101",
          "details": { "sections": [ { "title": "", "fields": [
            { "title": "bank name", "id": "bankName", "value": { "string": "Example Bank" } },
            { "title": "name on account", "id": "owner", "value": { "string": "A Lovelace" } },
            { "title": "routing number", "id": "routingNo", "value": { "string": "" } },
            { "title": "account number", "id": "accountNo", "value": { "string": "12345678" } },
            { "title": "SWIFT", "id": "swift", "value": { "string": "EXMPGB2L" } },
            { "title": "IBAN", "id": "iban", "value": { "string": "GB00EXMP00000012345678" } },
            { "title": "PIN", "id": "telephonePin", "value": { "concealed": "7777" } }
          ] } ] }, "overview": { "title": "savings" } },
        { "uuid": "itemwifi", "createdAt": 1, "updatedAt": 5, "state": "active", "categoryUuid": "109",
          "details": { "sections": [ { "title": "", "fields": [
            { "title": "base station password", "id": "password", "value": { "concealed": "admin-now" } },
            { "title": "network name", "id": "network_name", "value": { "string": "loft" } },
            { "title": "wireless security", "id": "wireless_security", "value": { "menu": "wpa3p" } },
            { "title": "wireless network password", "id": "wireless_password", "value": { "concealed": "on-the-air" } }
          ] } ], "passwordHistory": [ { "value": "admin-before", "time": 5 } ] }, "overview": { "title": "loft wifi" } },
        { "uuid": "itemapi", "createdAt": 1, "updatedAt": 1, "state": "active", "categoryUuid": "112",
          "details": { "sections": [ { "title": "", "fields": [
            { "title": "username", "id": "username", "value": { "string": "ci" } },
            { "title": "credential", "id": "credential", "value": { "concealed": "tok_synthetic" } },
            { "title": "expires", "id": "expires", "value": { "date": 1801353600 } },
            { "title": "hostname", "id": "hostname", "value": { "string": "api.example.invalid" } }
          ] } ] }, "overview": { "title": "ci token" } },
        { "uuid": "itemkey", "createdAt": 1, "updatedAt": 1, "state": "active", "categoryUuid": "114",
          "details": { "sections": [ { "title": "", "fields": [
            { "title": "private key", "id": "private_key", "value": { "sshKey": { "privateKey": "-----BEGIN SYNTHETIC KEY-----",
              "metadata": { "privateKey": "-----BEGIN SYNTHETIC KEY-----", "publicKey": "ssh-ed25519 AAAA", "fingerprint": "SHA256:synthetic", "keyType": "ed25519" } } } }
          ] } ] }, "overview": { "title": "server key" } },
        { "uuid": "itemserver", "createdAt": 1, "updatedAt": 1, "state": "active", "categoryUuid": "110",
          "details": { "sections": [
            { "title": "", "fields": [
              { "title": "URL", "id": "url", "value": { "string": "ssh.example.invalid" } },
              { "title": "username", "id": "username", "value": { "string": "root" } },
              { "title": "password", "id": "password", "value": { "concealed": "server-now" } } ] },
            { "title": "Admin Console", "name": "admin_console", "fields": [
              { "title": "password", "id": "admin_console_password", "value": { "concealed": "console" } } ] }
          ], "passwordHistory": [ { "value": "server-before", "time": 1 } ] }, "overview": { "title": "build box" } },
        { "uuid": "itemme", "createdAt": 1, "updatedAt": 1, "state": "active", "categoryUuid": "004",
          "details": { "notesPlain": "keep current", "sections": [ { "title": "Identification", "name": "name", "fields": [
            { "title": "first name", "id": "firstname", "value": { "string": "Ada" } },
            { "title": "birth date", "id": "birthdate", "value": { "date": null } },
            { "title": "address", "id": "address", "value": { "address": { "street": "1 Example St", "city": "Exampleton", "country": "gb", "zip": "", "state": "" } } }
          ] } ] }, "overview": { "title": "me" } },
        { "uuid": "itemclub", "createdAt": 1, "updatedAt": 1, "state": "archived", "categoryUuid": "105",
          "details": { "sections": [ { "title": "", "fields": [
            { "title": "member ID", "id": "membership_no", "value": { "string": "17" } },
            { "title": "PIN", "id": "pin", "value": { "concealed": "4242" } }
          ] } ] }, "overview": { "title": "the club" } }
      ] },
      { "attrs": { "uuid": "vaultthree", "name": "Empty", "type": "U" }, "items": [] }
    ]
  }]
}"##;

fn onepassword_archive() -> Vec<u8> {
    packed(&[
        ("export.attributes", br#"{"version":3,"description":"1Password Unencrypted Export","createdAt":1801353600}"#),
        ("files/docone__codes.txt", b"12345"),
        ("export.data", ONEPASSWORD.as_bytes()),
        ("files/doctwo__deed.pdf", b"%PDF"),
    ])
}

#[test]
fn a_1password_export_maps_every_category_it_has_a_kind_for() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    let report = exchange::import(&mut vault, onepassword_archive()).unwrap();
    assert_eq!(report.format, Format::OnePassword);
    assert_eq!(
        added(&report),
        [
            (ItemKind::Note, 2),
            (ItemKind::Login, 4),
            (ItemKind::Card, 1),
            (ItemKind::SshKey, 1),
            (ItemKind::Wifi, 1),
            (ItemKind::ApiToken, 1),
            (ItemKind::Bank, 1),
            (ItemKind::File, 2),
        ]
    );

    let mail = payload_of(&vault, "mail");
    assert_eq!(field(&mail, "login"), public("ada"));
    assert_eq!(field(&mail, "password"), secret("current"));
    assert_eq!(field(&mail, "url"), public("https://mail.example.invalid"));
    assert_eq!(field(&mail, "url-2"), public("https://webmail.example.invalid"));
    assert_eq!(field(&mail, "url-3"), None, "the main address is listed twice in the file");
    assert_eq!(field(&mail, "totp"), secret("otpauth://totp/mail?secret=JBSWY3DPEHPK3PXP"));
    assert_eq!(field(&mail, "notes"), public("the main one"));
    assert_eq!(field(&mail, "tenant"), public("lovelace-ltd"));
    assert_eq!(field(&mail, "remember"), None, "a checkbox is the form's, not the account's");
    assert_eq!(field(&mail, "Recovery password"), secret("abc-def"));
    assert_eq!(field(&mail, "asked on"), public("2027-01-31"));
    assert_eq!(field(&mail, "backup address"), public("spare@example.invalid"));
    assert_eq!(field(&mail, "sign in with"), public("github"));
    assert_eq!(field(&mail, "from the future"), secret(r#"{"depth":3}"#));
    assert_eq!(field(&mail, "empty"), None);
    let summary = vault.resolve("mail").unwrap();
    assert_eq!((summary.created_at, summary.updated_at), (1_704_067_200, 1_709_337_600));
    assert_eq!(summary.tags, ["Private", "home"]);

    let visa = payload_of(&vault, "visa");
    assert_eq!(field(&visa, "number"), secret("4111111111111111"));
    assert_eq!(field(&visa, "holder"), public("A LOVELACE"));
    assert_eq!(field(&visa, "expires"), public("2029-03"));
    assert_eq!(field(&visa, "cvv"), secret("123"));
    assert_eq!(field(&visa, "pin"), secret("0000"));
    assert_eq!(field(&visa, "brand"), public("visa"));

    assert_eq!(field(&payload_of(&vault, "just a password"), "password"), secret("alone"));

    let savings = payload_of(&vault, "savings");
    assert_eq!(field(&savings, "account"), secret("12345678"));
    assert_eq!(field(&savings, "iban"), secret("GB00EXMP00000012345678"));
    assert_eq!(field(&savings, "routing"), public("EXMPGB2L"));
    assert_eq!(field(&savings, "holder"), public("A Lovelace"));
    assert_eq!(field(&savings, "pin"), secret("7777"));

    let wifi = payload_of(&vault, "loft wifi");
    assert_eq!(field(&wifi, "ssid"), public("loft"));
    assert_eq!(field(&wifi, "password"), secret("on-the-air"));
    assert_eq!(field(&wifi, "security"), public("WPA3 Personal"));
    assert_eq!(field(&wifi, "base station password"), secret("admin-now"));

    let token = payload_of(&vault, "ci token");
    assert_eq!(field(&token, "token"), secret("tok_synthetic"));
    assert_eq!(field(&token, "expires"), public("2027-01-31"));
    assert_eq!(field(&token, "hostname"), public("api.example.invalid"));

    let key = payload_of(&vault, "server key");
    assert_eq!(field(&key, "private-key"), secret("-----BEGIN SYNTHETIC KEY-----"));
    assert_eq!(field(&key, "public-key"), public("ssh-ed25519 AAAA"));
    assert_eq!(field(&key, "fingerprint"), public("SHA256:synthetic"));

    // No kind of its own, but something one signs in to.
    let server = payload_of(&vault, "build box");
    assert_eq!(server.kind(), ItemKind::Login);
    assert_eq!(field(&server, "login"), public("root"));
    assert_eq!(field(&server, "password"), secret("server-now"));
    assert_eq!(field(&server, "Admin Console password"), secret("console"));
    assert!(said_about(&report, "build box").is_empty(), "{:?}", report.notices);
}

#[test]
fn what_1password_holds_and_sefy_has_no_kind_for_is_kept_and_said() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    let report = exchange::import(&mut vault, onepassword_archive()).unwrap();

    assert_eq!(text_of(&vault, "shed"), "combination 4815\n\nWhere\nfloor: 2");
    assert_eq!(
        text_of(&vault, "me"),
        "Identification\nfirst name: Ada\naddress: 1 Example St, Exampleton, gb\n\nkeep current"
    );
    // It hid its PIN there, so it is not laid out in a note here.
    let club = payload_of(&vault, "the club");
    assert_eq!(field(&club, "PIN"), secret("4242"));
    assert_eq!(field(&club, "member ID"), public("17"));
    assert_eq!(vault.resolve("the club").unwrap().tags, ["Work", "archived"]);

    let one = |title: &str| {
        let said = said_about(&report, title);
        assert_eq!(said.len(), 1, "{title}: {said:?}");
        (said[0].0, said[0].1.to_owned())
    };
    assert_eq!(one("thrown away"), (Outcome::NotImported, "in the trash".to_owned()));
    assert_eq!(one("blank"), (Outcome::NotImported, "nothing in it but a name".to_owned()));
    assert_eq!(one("a lost one"), (Outcome::NotImported, "its file \"lost.pdf\" is not in the export".to_owned()));
    assert_eq!(one("shed").0, Outcome::Reshaped);
    assert!(one("me").1.starts_with("an identity, which sefy has no kind for"));
    assert!(one("the club").1.contains("a membership"));
    let mail = said_about(&report, "mail");
    assert!(
        mail.iter().any(|(outcome, reason)| *outcome == Outcome::InPart && reason.contains("\"related\"")),
        "{mail:?}"
    );
}

#[test]
fn attachments_come_out_of_the_archive_as_files() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    exchange::import(&mut vault, onepassword_archive()).unwrap();

    // A document is its file, under its own title; a login's file stands beside
    // the login.
    let file = |title: &str| match payload_of(&vault, title) {
        Payload::File { filename, bytes } => (filename, bytes),
        other => panic!("{title:?} is a {}", other.kind()),
    };
    assert_eq!(file("the deed"), ("deed.pdf".to_owned(), b"%PDF".to_vec()));
    assert_eq!(file("mail - codes.txt"), ("codes.txt".to_owned(), b"12345".to_vec()));
    assert_eq!(vault.resolve("mail - codes.txt").unwrap().tags, ["Private", "home"]);
}

#[test]
fn passwords_1password_kept_become_versions() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    let report = exchange::import(&mut vault, onepassword_archive()).unwrap();
    assert_eq!(report.versions, 4);

    let states = |title: &str, name: &str| -> Vec<(String, i64)> {
        let history = vault.history(vault.resolve(title).unwrap().id).unwrap();
        history.iter().map(|version| (version.payload.field(name).unwrap().value.clone(), version.made_at)).collect()
    };
    assert_eq!(
        states("mail", "password"),
        [
            ("first".to_owned(), 1_704_067_200),
            ("previous".to_owned(), 1_705_276_800),
            ("current".to_owned(), 1_709_337_600)
        ]
    );
    // The value it kept for a router is the base station's, not the network's.
    assert_eq!(states("loft wifi", "base station password")[0].0, "admin-before");
    assert_eq!(states("loft wifi", "password")[0].0, "on-the-air");
    assert_eq!(states("build box", "password")[0].0, "server-before");
}

#[test]
fn the_same_1password_export_twice_adds_nothing_the_second_time() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    let first = exchange::import(&mut vault, onepassword_archive()).unwrap();
    let again = exchange::import(&mut vault, onepassword_archive()).unwrap();
    assert_eq!(again.added_total(), 0);
    assert_eq!(again.skipped, first.added_total());
}

#[test]
fn the_json_out_of_a_1pux_reads_too_and_names_the_files_it_lacks() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    let report = exchange::import(&mut vault, ONEPASSWORD).unwrap();
    assert_eq!(report.format, Format::OnePassword);
    assert_eq!(field(&payload_of(&vault, "mail"), "password"), secret("current"));
    assert!(
        said_about(&report, "mail").contains(&(Outcome::InPart, "its attachment \"codes.txt\" is not in the file")),
        "{:?}",
        report.notices
    );
    assert_eq!(said_about(&report, "the deed").len(), 1);
}

// ---------------------------------------------------------------------------
// Proton Pass

const PROTONPASS: &str = r##"{
  "version": "1.31.0", "encrypted": false, "userId": "USER==",
  "vaults": {
    "SHAREONE==": { "name": "Personal", "description": "", "display": { "color": 0, "icon": 0 },
      "folders": [
        { "folderId": "F2", "parentFolderId": "F1", "name": "Clients" },
        { "folderId": "F1", "parentFolderId": null, "name": "Office" } ],
      "items": [
        { "itemId": "I1", "shareId": "SHAREONE==", "folderId": "F2", "state": 1, "aliasEmail": null, "contentFormatVersion": 8,
          "createTime": 1704067200, "modifyTime": 1709337600, "pinned": false, "files": ["codes.1f3a9c0b72e4.txt", "gone.1f3a9c0b72e5.txt"],
          "data": { "type": "login", "metadata": { "name": "mail", "note": "the main one", "itemUuid": "aa" },
            "content": { "itemEmail": "ada@example.invalid", "itemUsername": "ada", "password": "current",
              "urls": ["https://mail.example.invalid/"],
              "autofillUrls": [ { "url": "https://mail.example.invalid/", "mode": 0 }, { "url": "https://sso.example.invalid/", "mode": 2 } ],
              "totpUri": "otpauth://totp/mail?secret=JBSWY3DPEHPK3PXP&algorithm=SHA1&digits=6&period=30",
              "passkeys": [ { "keyId": "k", "content": "x", "rpId": "example.invalid" } ] },
            "extraFields": [
              { "fieldName": "Recovery", "type": "hidden", "data": { "content": "abc-def" } },
              { "fieldName": "Plan", "type": "text", "data": { "content": "family" } },
              { "fieldName": "Second factor", "type": "totp", "data": { "totpUri": "GEZDGNBVGY3TQOJQ" } },
              { "fieldName": "Renews", "type": "timestamp", "data": { "timestamp": { "seconds": "1801353600", "nanos": 0 } } },
              { "fieldName": "Unfilled", "type": "text", "data": { "content": "" } } ] } },
        { "itemId": "I2", "state": 1, "createTime": 1, "modifyTime": 1,
          "data": { "type": "note", "metadata": { "name": "shed", "note": "combination 4815" }, "extraFields": [], "content": {} } },
        { "itemId": "I3", "state": 1, "aliasEmail": "shop.random@alias.invalid", "createTime": 1, "modifyTime": 1,
          "data": { "type": "alias", "metadata": { "name": "shop", "note": "" }, "extraFields": [], "content": {} } },
        { "itemId": "I4", "state": 2, "createTime": 1, "modifyTime": 1,
          "data": { "type": "note", "metadata": { "name": "thrown away", "note": "x" }, "extraFields": [], "content": {} } }
      ] },
    "SHARETWO==": { "name": "Work", "items": [
        { "itemId": "I5", "state": 1, "createTime": 1, "modifyTime": 1,
          "data": { "type": "creditCard", "metadata": { "name": "visa", "note": "" }, "extraFields": [],
            "content": { "cardholderName": "A LOVELACE", "cardType": 0, "number": "4111111111111111", "verificationNumber": "123", "expirationDate": "2029-03", "pin": "0000" } } },
        { "itemId": "I6", "state": 1, "createTime": 1, "modifyTime": 1,
          "data": { "type": "wifi", "metadata": { "name": "loft wifi", "note": "" }, "extraFields": [],
            "content": { "ssid": "loft", "password": "on-the-air", "security": 3, "sections": [] } } },
        { "itemId": "I7", "state": 1, "createTime": 1, "modifyTime": 1,
          "data": { "type": "sshKey", "metadata": { "name": "server key", "note": "" }, "extraFields": [],
            "content": { "privateKey": "-----BEGIN SYNTHETIC KEY-----", "publicKey": "ssh-ed25519 AAAA",
              "sections": [ { "sectionName": "Where", "sectionFields": [ { "fieldName": "host", "type": "text", "data": { "content": "build box" } } ] } ] } } },
        { "itemId": "I8", "state": 1, "createTime": 1, "modifyTime": 1,
          "data": { "type": "identity", "metadata": { "name": "me", "note": "keep current" }, "extraFields": [],
            "content": { "fullName": "Ada Lovelace", "gender": "", "email": "ada@example.invalid", "passportNumber": "X1234567",
              "extraPersonalDetails": [ { "fieldName": "shoe size", "type": "text", "data": { "content": "38" } } ],
              "extraSections": [ { "sectionName": "Clubs", "sectionFields": [ { "fieldName": "chess", "type": "text", "data": { "content": "since 1833" } } ] } ] } } },
        { "itemId": "I9", "state": 1, "createTime": 1, "modifyTime": 1,
          "data": { "type": "custom", "metadata": { "name": "licence", "note": "" }, "extraFields": [],
            "content": { "sections": [ { "sectionName": "", "sectionFields": [
              { "fieldName": "product", "type": "text", "data": { "content": "Difference Engine" } },
              { "fieldName": "key", "type": "hidden", "data": { "content": "AAAA-BBBB" } } ] } ] } } }
      ] }
  }
}"##;

fn protonpass_archive() -> Vec<u8> {
    packed(&[("Proton Pass/files/codes.1f3a9c0b72e4.txt", b"12345"), ("Proton Pass/data.json", PROTONPASS.as_bytes())])
}

#[test]
fn a_proton_pass_export_maps_every_type() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    let report = exchange::import(&mut vault, protonpass_archive()).unwrap();
    assert_eq!(report.format, Format::ProtonPass);
    assert_eq!(
        added(&report),
        [
            (ItemKind::Note, 2),
            (ItemKind::Login, 3),
            (ItemKind::Card, 1),
            (ItemKind::SshKey, 1),
            (ItemKind::Wifi, 1),
            (ItemKind::File, 1),
        ]
    );

    let mail = payload_of(&vault, "mail");
    assert_eq!(field(&mail, "login"), public("ada"));
    assert_eq!(field(&mail, "email"), public("ada@example.invalid"));
    assert_eq!(field(&mail, "password"), secret("current"));
    assert_eq!(field(&mail, "url"), public("https://mail.example.invalid/"));
    assert_eq!(field(&mail, "url-2"), public("https://sso.example.invalid/"));
    assert_eq!(field(&mail, "url-3"), None);
    assert_eq!(
        field(&mail, "totp"),
        secret("otpauth://totp/mail?secret=JBSWY3DPEHPK3PXP&algorithm=SHA1&digits=6&period=30")
    );
    assert_eq!(field(&mail, "totp-2"), secret("GEZDGNBVGY3TQOJQ"));
    assert_eq!(field(&mail, "Recovery"), secret("abc-def"));
    assert_eq!(field(&mail, "Plan"), public("family"));
    assert_eq!(field(&mail, "Renews"), public("2027-01-31"));
    assert_eq!(field(&mail, "Unfilled"), None);
    let summary = vault.resolve("mail").unwrap();
    assert_eq!(summary.tags, ["Office/Clients", "Personal"]);
    assert_eq!((summary.created_at, summary.updated_at), (1_704_067_200, 1_709_337_600));

    assert_eq!(text_of(&vault, "shed"), "combination 4815");
    assert_eq!(field(&payload_of(&vault, "shop"), "login"), public("shop.random@alias.invalid"));
    let visa = payload_of(&vault, "visa");
    assert_eq!(field(&visa, "number"), secret("4111111111111111"));
    assert_eq!(field(&visa, "expires"), public("2029-03"));
    assert_eq!(field(&visa, "pin"), secret("0000"));
    let wifi = payload_of(&vault, "loft wifi");
    assert_eq!(field(&wifi, "password"), secret("on-the-air"));
    assert_eq!(field(&wifi, "security"), public("WPA3"));
    let key = payload_of(&vault, "server key");
    assert_eq!(field(&key, "private-key"), secret("-----BEGIN SYNTHETIC KEY-----"));
    assert_eq!(field(&key, "host"), public("build box"));

    assert_eq!(
        text_of(&vault, "me"),
        "full name: Ada Lovelace\nemail: ada@example.invalid\npassport number: X1234567\nshoe size: 38\n\nClubs\nchess: since 1833\n\nkeep current"
    );
    let licence = payload_of(&vault, "licence");
    assert_eq!(field(&licence, "key"), secret("AAAA-BBBB"));
    assert_eq!(field(&licence, "product"), public("Difference Engine"));
}

#[test]
fn what_proton_pass_cannot_hand_over_is_said() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    let report = exchange::import(&mut vault, protonpass_archive()).unwrap();

    assert_eq!(said_about(&report, "thrown away"), [(Outcome::NotImported, "in the trash")]);
    assert_eq!(said_about(&report, "shop").len(), 1);
    let mail = said_about(&report, "mail");
    assert!(mail.iter().any(|(_, reason)| reason.contains("passkey")), "{mail:?}");
    assert!(mail.contains(&(Outcome::InPart, "its attachment \"gone.txt\" is not in the file")), "{mail:?}");
    assert!(mail.contains(&(Outcome::Reshaped, "its attachment \"codes.txt\" is a file item of its own")), "{mail:?}");

    let again = exchange::import(&mut vault, protonpass_archive()).unwrap();
    assert_eq!((again.added_total(), again.skipped), (0, report.added_total()));
}

#[test]
fn the_json_of_proton_pass_reads_without_its_archive() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    let report = exchange::import(&mut vault, PROTONPASS).unwrap();
    assert_eq!(report.format, Format::ProtonPass);
    assert_eq!(field(&payload_of(&vault, "mail"), "password"), secret("current"));

    // The older shape: one box for the account, and no folders at all.
    let older = r#"{ "version": "1.12.0", "vaults": { "S": { "name": "Personal", "items": [ { "itemId": "I", "state": 1,
        "data": { "type": "login", "metadata": { "name": "old mail", "note": "" },
        "content": { "username": "ada", "password": "p", "urls": [], "totpUri": "" } } } ] } } }"#;
    exchange::import(&mut vault, older).unwrap();
    let mail = payload_of(&vault, "old mail");
    assert_eq!(field(&mail, "login"), public("ada"));
    assert_eq!(field(&mail, "email"), None);
    assert!(vault.resolve("old mail").unwrap().tags.is_empty(), "the name of the only vault is no tag");
}

#[test]
fn an_encrypted_proton_pass_export_is_refused_with_the_way_out() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    let sealed = "-----BEGIN PGP MESSAGE-----\n\nsynthetic\n-----END PGP MESSAGE-----\n";
    for file in [packed(&[("Proton Pass/data.pgp", sealed.as_bytes())]), sealed.as_bytes().to_vec()] {
        match exchange::import(&mut vault, file) {
            Err(error @ Error::SealedImport { .. }) => assert!(error.to_string().contains("choosing ZIP"), "{error}"),
            other => panic!("expected a refusal, got {:?}", other.map(|report| report.format)),
        }
    }
}

// ---------------------------------------------------------------------------
// Neither

#[test]
fn an_archive_of_anything_else_is_refused_and_adds_nothing() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    for file in [
        packed(&[("holiday.jpg", b"jpeg")]),
        packed(&[]),
        packed(&[("data.json", br#"{"rows": []}"#)]),
        // Right name, someone else's contents.
        packed(&[("export.data", br#"{"encrypted": false, "folders": [], "items": []}"#)]),
    ] {
        assert!(matches!(exchange::import(&mut vault, file), Err(Error::UnrecognizedImport)));
    }
    let mut cut = onepassword_archive();
    cut.truncate(cut.len() / 2);
    assert!(matches!(exchange::import(&mut vault, cut), Err(Error::UnreadableImport { .. })));
    assert!(vault.list().unwrap().is_empty());
}

#[test]
fn a_damaged_attachment_stops_the_import_before_anything_is_added() {
    let fixture = fixture();
    let mut vault = empty_vault(&fixture);
    let mut file = packed(&[
        ("export.data", ONEPASSWORD.as_bytes()),
        ("files/docone__codes.txt", b"12345"),
        ("export.attributes", b"{}"),
        ("files/doctwo__deed.pdf", b"%PDF"),
    ]);
    let at = file.windows(5).position(|bytes| bytes == b"12345").unwrap();
    file[at] = b'9';
    assert!(matches!(exchange::import(&mut vault, file), Err(Error::UnreadableImport { .. })));
    assert!(vault.list().unwrap().is_empty());
}
