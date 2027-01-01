//! What is left of a vault in the memory of a program that has closed it.
//!
//! The desktop app goes on running after it locks, so "locked" has to mean that
//! the secrets are gone rather than that the window no longer shows them. Each
//! buffer a secret passes through could be reasoned about one at a time, and
//! the next one added would be forgotten; this looks at the process instead,
//! the way somebody reading it from outside would.

// Reading one's own memory is not something the standard library offers.
#![cfg(any(windows, target_os = "linux"))]

use sefy_core::crypto::DerivedKey;
use sefy_core::{Field, ItemKind, NewItem, Payload, Query, Vault, memory::Wiping};
use std::path::Path;

#[global_allocator]
static ALLOCATOR: Wiping = Wiping::new();

/// A text this program never holds in one piece except where the test puts it:
/// what it is looked for by is masked, and matched byte by byte.
struct Marker {
    masked: Vec<u8>,
}

const MASK: u8 = 0xA7;

impl Marker {
    fn new(name: &str) -> Self {
        // Not in the binary either: the text is put together here.
        let mut state =
            name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
        let letters = (0..24).map(|_| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (b'a' + u8::try_from((state >> 33) % 26).unwrap()) ^ MASK
        });
        Self { masked: letters.collect() }
    }

    /// The key `password` makes with the salt of the file at `path`.
    fn of_key(path: &Path, password: &str) -> Self {
        let salt = sefy_core::format::salt_of(&std::fs::read(path).unwrap()).unwrap();
        let key = DerivedKey::derive(password.as_bytes(), &salt).unwrap();
        Self { masked: key.as_bytes().iter().map(|byte| byte ^ MASK).collect() }
    }

    /// The text, in a string the allocator wipes when it is dropped.
    fn text(&self) -> String {
        self.masked.iter().map(|byte| char::from(byte ^ MASK)).collect()
    }

    /// How many times the text is in this process's memory.
    fn found(&self) -> usize {
        let mut found = 0;
        memory::each_writable_part(&mut |part| {
            found += part
                .windows(self.masked.len())
                .filter(|window| window.iter().zip(&self.masked).all(|(have, masked)| have ^ MASK == *masked))
                .count();
        });
        found
    }
}

#[test]
fn a_closed_vault_leaves_nothing_of_itself_behind() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("notes.bak");
    let (password, secret, note, earlier) =
        (Marker::new("password"), Marker::new("secret"), Marker::new("note"), Marker::new("earlier"));
    let everything = [("password", &password), ("secret", &secret), ("note", &note), ("earlier", &earlier)];

    {
        let mut vault = Vault::create(&path, password.text().as_bytes()).unwrap();
        let login = |value: &Marker| Payload::fields(ItemKind::Login, [Field::secret("password", value.text())]);
        let id = vault.add(NewItem::new("forum", login(&earlier))).unwrap();
        vault.update(id, None, Some(login(&secret)), None).unwrap();
        // Longer than a page, so that it spans several of SQLite's.
        let text = format!("{}{}{}", "x".repeat(9000), note.text(), "y".repeat(9000));
        vault.add(NewItem::new("long", Payload::Note { text })).unwrap();
        vault.save().unwrap();
    }

    let mut vault = Vault::open(&path, password.text().as_bytes()).unwrap();
    for item in vault.search(&Query::all()).unwrap() {
        vault.get(item.id).unwrap();
        vault.history(item.id).unwrap();
    }
    // Outgrows the block the database was decrypted into, which SQLite then
    // moves to a larger one.
    vault.add(NewItem::new("large", Payload::Note { text: "z".repeat(300_000) })).unwrap();

    // An open vault holds all of it: the search below finds what is there.
    for (name, marker) in everything {
        assert!(marker.found() > 0, "the {name} of an open vault was not found, so nothing here is proven");
    }

    drop(vault);
    for (name, marker) in everything {
        assert_eq!(marker.found(), 0, "the {name} is still in memory after the vault was closed");
    }
    // The key is never in one place while the vault is open: it is made when
    // the file is read or written, out of memory that could tell it again.
    let key = Marker::of_key(&path, &password.text());
    assert_eq!(key.found(), 0, "the key is still in memory after it was used");
}

/// The memory of this process that it can write to: its heaps and its stacks.
#[cfg(target_os = "linux")]
mod memory {
    use std::io::{Read, Seek, SeekFrom};

    pub fn each_writable_part(look: &mut dyn FnMut(&[u8])) {
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
        let mut memory = std::fs::File::open("/proc/self/mem").unwrap();
        // Read in pieces, each starting with the end of the one before, into a
        // buffer on the stack: one on the heap would be read into itself.
        let mut buffer = [0u8; 64 * 1024];
        for line in maps.lines() {
            let mut columns = line.split_whitespace();
            let (range, rights) = (columns.next().unwrap(), columns.next().unwrap());
            if !rights.starts_with("rw") || line.ends_with("[vvar]") {
                continue;
            }
            let (start, end) = range.split_once('-').unwrap();
            let mut at = u64::from_str_radix(start, 16).unwrap();
            let end = u64::from_str_radix(end, 16).unwrap();
            let own = buffer.as_ptr() as u64..buffer.as_ptr() as u64 + buffer.len() as u64;
            while at < end {
                let take = usize::try_from((end - at).min(buffer.len() as u64)).unwrap();
                if own.contains(&at) || own.contains(&(at + take as u64)) {
                    at = own.end;
                    continue;
                }
                if memory.seek(SeekFrom::Start(at)).is_err() || memory.read_exact(&mut buffer[..take]).is_err() {
                    break;
                }
                look(&buffer[..take]);
                let step = if at + (take as u64) < end { take - 64 } else { take };
                at += step as u64;
            }
        }
        buffer.fill(0);
        std::hint::black_box(&buffer);
    }
}

/// The memory of this process that it can write to: its heaps and its stacks.
#[cfg(windows)]
mod memory {
    use std::ffi::c_void;

    #[repr(C)]
    struct Region {
        base: *mut c_void,
        allocation: *mut c_void,
        allocated_as: u32,
        partition: u16,
        size: usize,
        state: u32,
        rights: u32,
        kind: u32,
    }

    unsafe extern "system" {
        fn VirtualQuery(address: *const c_void, region: *mut Region, size: usize) -> usize;
    }

    const COMMITTED: u32 = 0x1000;
    const PAGE_READWRITE: u32 = 0x04;

    pub fn each_writable_part(look: &mut dyn FnMut(&[u8])) {
        let mut at: usize = 0;
        loop {
            let mut region = Region {
                base: std::ptr::null_mut(),
                allocation: std::ptr::null_mut(),
                allocated_as: 0,
                partition: 0,
                size: 0,
                state: 0,
                rights: 0,
                kind: 0,
            };
            // SAFETY: asks about an address and writes the answer to `region`.
            if unsafe { VirtualQuery(at as *const c_void, &raw mut region, size_of::<Region>()) } == 0 {
                return;
            }
            // A guard page has one more bit set, and is not read.
            if region.state == COMMITTED && region.rights == PAGE_READWRITE {
                // SAFETY: committed, readable, and nothing else runs in this
                // program that would give it back meanwhile.
                look(unsafe { std::slice::from_raw_parts(region.base.cast(), region.size) });
            }
            at = region.base as usize + region.size;
        }
    }
}
