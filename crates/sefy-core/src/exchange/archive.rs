//! The ZIP some password managers export into: their data as JSON, with the
//! attachments beside it.
//!
//! Read from memory and into memory: what is inside is a vault's contents in
//! the clear, and unpacking it to a folder would leave copies on the disk that
//! nobody asked for.

use crate::error::{Error, Result};
use std::io::{Cursor, Read};
use zeroize::Zeroizing;

/// The most one file in the archive may unpack to: far beyond any attachment
/// these tools accept, and short of what would exhaust a machine if the archive
/// were built to do that.
const MOST: u64 = 1 << 30;

pub(super) struct Archive<'a> {
    zip: zip::ZipArchive<Cursor<&'a [u8]>>,
}

impl<'a> Archive<'a> {
    /// Whether the bytes begin the way a ZIP archive does.
    pub fn looks_like(bytes: &[u8]) -> bool {
        bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")
    }

    pub fn open(bytes: &'a [u8]) -> Result<Self> {
        zip::ZipArchive::new(Cursor::new(bytes)).map(|zip| Self { zip }).map_err(|error| unreadable(error.to_string()))
    }

    /// The first file whose path passes, with its path.
    pub fn find(&self, wanted: impl Fn(&str) -> bool) -> Option<String> {
        // A name that is no text at all is none of those anyone looks for.
        let mut names = self.zip.file_names().filter_map(|name| name.ok());
        names.find(|name| !name.ends_with('/') && wanted(name)).map(|name| name.into_owned())
    }

    /// What a file in the archive holds.
    pub fn read(&mut self, name: &str) -> Result<Zeroizing<Vec<u8>>> {
        let file = self.zip.by_name(name).map_err(|error| unreadable(format!("{name}: {error}")))?;
        let mut bytes = Zeroizing::new(Vec::with_capacity(file.size().min(MOST) as usize));
        // One byte past the limit, so that reaching it is told from going over.
        file.take(MOST + 1).read_to_end(&mut bytes).map_err(|error| unreadable(format!("{name}: {error}")))?;
        if bytes.len() as u64 > MOST {
            return Err(unreadable(format!("{name} unpacks to more than 1 GiB")));
        }
        Ok(bytes)
    }

    /// A file that holds text.
    pub fn read_text(&mut self, name: &str) -> Result<Zeroizing<String>> {
        let bytes = self.read(name)?;
        let text = std::str::from_utf8(&bytes).map_err(|_| unreadable(format!("{name} is not UTF-8 text")))?;
        Ok(Zeroizing::new(text.to_owned()))
    }
}

fn unreadable(reason: String) -> Error {
    Error::UnreadableImport { format: "a ZIP archive", reason }
}
