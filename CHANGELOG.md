# Changelog

Dates are UTC. One line per release, what changed and why, so a reader of the diff has the
sentence beside it.

## Unreleased

- First version.
- Add descriptor version 2, which this crate now writes: a record's version is a pair of two 16-bit
  halves in one `u32`, breaking part high, so a host can serve a program built against an older
  additions part. The reader still reads descriptor version 1, which compares by equality. New
  names, all provisional: `InterfaceVersion`, `INTERFACES_VERSION_ONE`,
  `encode_interfaces_version`, `Interfaces::descriptor_version`. `INTERFACES_VERSION` is now 2, and
  `check_served` follows the descriptor version of the list it reads.
- Make the bytes of `InterfacesNote` private, so only `InterfacesNote::of` builds one. Read them
  with the new `InterfacesNote::as_bytes`. `of` takes only the note length `N` and works out the
  descriptor length itself. `carry_interfaces!` calls it with no turbofish. The bytes are the same
  as before.
- Give the static that `carry_interfaces!` declares an exported symbol, `carried_interfaces_note`
  (provisional). A program now carries one interface list, because a second call is a duplicate
  symbol that the build refuses. A program calls the macro once, and a library never does.
- Follow the library error convention (ruled 2026-11-26). `Error` is `#[non_exhaustive]`, and
  `BadField(usize)`, which held two causes, becomes two variants with a named `offset`:
  `TooManyInterfaces` for a count past `MAXIMUM_INTERFACES` and `IdsNotAscending` for ids out of
  order (both names provisional). `Refusal` is `#[non_exhaustive]`, so a caller reads its fields
  and no longer builds one. Both types implement `Display` and `core::error::Error`, and
  `decode_interfaces` and `check_served` list what they return under `# Errors`.
- Rename `Refusal` to `CheckServedError` (provisional), since the name of an error type ends in
  `Error` under the library error convention.
- Export the note's owner string as `OWNER` and its input section as `NOTE_SECTION` (both names
  provisional), so a reader finds the note without copying either from the source. A test ties
  the macro's section literal to the constant.
- Make the README the crate page, give every public function an example and a `# Panics` or
  `# Errors` section where it has one, and write the examples with `?`.
- Derive `Hash` on `DeclaredInterface`, `Error`, `CheckServedError` and `Interfaces`, `PartialOrd`
  and `Ord` on `DeclaredInterface` (by id, then version), and `Debug`, `Clone`, `PartialEq` and
  `Eq` on `InterfacesNote`.
- `Interfaces::iter` returns a named iterator, `Iter` (provisional), which is `Clone`,
  `ExactSizeIterator`, `DoubleEndedIterator` and `FusedIterator`. `Interfaces` and
  `&Interfaces` implement `IntoIterator`, so `for entry in list` walks a list.
- Add `Interfaces::check_served_table` (provisional), which checks a host's whole served table in
  one merge walk instead of one walk per interface.
- Make `decode_interfaces`, `Interfaces::len`, `is_empty`, `descriptor_version`, `version_of` and
  `check_served` `const fn`, so a program can assert at compile time what its note declares.
- `carry_interfaces!` refuses to compile for a big-endian target, whose readers expect a note
  header in the file's byte order, which this crate does not write.
- List the packaged files with `include`, so the package carries the source, the README, the
  changelog and the licenses and not the repository's tooling.
- The README states what the proofs cost, what a passing run prints and which calls panic, its fuzz
  command works on a fresh clone, and its first example compiles when copied into a program, all
  after the first stranger run.

## BUGS

- The template's lag check guards the CI pin, not this file; a change that matters to a user of
  the crate belongs in a release line here.
