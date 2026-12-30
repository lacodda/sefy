# ADR-0017: Exports that come as an archive

- **Status:** accepted
- **Date:** 2026-12-30

## Context

ADR-0006 gave every import one path: a reader turns a file into entries and
notices, and one routine puts them in the vault. 1Password and Proton Pass came
in through it as CSVs, which carry logins and nothing else: no kinds, no
history, no extra fields, no attachments. Both also write a full export, and in
both it is a ZIP of JSON with the attachments beside it.

## Decision

### An archive is a file like any other, and stays in memory

`import` takes bytes instead of text. Bytes that begin as a ZIP does are opened,
and what is inside says whose it is - `export.data` with accounts and vaults, or
`data.json` with vaults by their ids - the same way a JSON or an XML file does.
There is still no format flag. The JSON taken out of either archive reads on its
own too, with every attachment it names reported as missing.

Nothing is unpacked to disk. The archive holds a whole vault in the clear, and a
copy of it in a temporary folder is one nobody asked for and nobody would think
to destroy (ADR-0001).

The `zip` crate reads the archive, with its default features off: no encryption,
no clock, and only the compression the two programs use. One file may unpack to
1 GiB at most, so an archive built to exhaust a machine is refused instead.

### Fields are found by id, and what has no kind is sorted by what it hid

1Password's templates give each field an id that stays English whatever language
the app is in; its title is what a person sees, and is what a field sefy has no
name for is called. Eight categories map onto sefy's kinds. Any other that holds
a password becomes a login, because it is something one signs in to.

The rest - a passport, a membership, a license, an item of a person's own making
- has no kind here. ADR-0006 made a Bitwarden identity a note listing its fields.
That holds where every field was in plain view. Where the source hid one, a note
would lay it out for whoever stands behind the screen, so the item becomes a
login that keeps hiding it.

A type of field or item neither program had when this was written is kept, as a
secret: for a value of unknown meaning, hiding it is the mistake that can be
undone.

### Identity comes from the item and the vault it was in

1Password promises an item's id to be unique within its vault only, so the
identity here is worked out from both. Proton Pass's is made the same way.
Neither is a UUID in the source, and both are recognised on a second import.

### A vault's name is a tag when there are several

With one vault in the file, its name would be on every item and tell nothing
about any of them. With more, it is what the owner sorted by.

### An error names the place in the file, not what is there

A JSON parser's "invalid type: string ..." goes on to quote the string, and in
these files that is a password as easily as not. A file that does not have the
shape it should is described by what was expected and where.

## Consequences

- The library's `exchange::import` and `exchange::detect` take anything that is
  bytes; a caller passing text is unaffected.
- 1Password's previous passwords become versions, by the same walk back that
  Bitwarden's do. Proton Pass exports none.
- A damaged attachment fails the import before anything is added, as a malformed
  entry does.
