# interfaces_note

[![check](https://github.com/partsfoundry/interfaces_note/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/partsfoundry/interfaces_note/actions/workflows/ci.yml?query=branch%3Amain)
[![proofs](https://github.com/partsfoundry/interfaces_note/actions/workflows/proofs.yml/badge.svg?branch=main)](https://github.com/partsfoundry/interfaces_note/actions/workflows/proofs.yml?query=branch%3Amain)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/partsfoundry/interfaces_note#license)
[![minimum Rust version](https://img.shields.io/badge/rust-1.88%2B-blue.svg)](https://github.com/partsfoundry/interfaces_note/blob/main/Cargo.toml)

The note that declares which interface versions a program was built against. A program carries one
Executable and Linkable Format (ELF) note listing each interface it links as a pair of an id and a
version. The host that spawns the program decodes the note and refuses a program that declares a
version of an interface the host serves at another version. `no_std`, no allocator, no dependencies.

The note is a compatibility check and not an authority check. A program with no note declares
nothing, and the host spawns it without a check. The host compares only the interfaces it serves,
and carries the other entries unread.

## The note

The note has type `4` (`INTERFACES`), a type of its own and not a descriptor version, and the
owner string `OWNER`. The macro places it in the input section `NOTE_SECTION`, which a family of
manifest notes shares. Its descriptor is little-endian: a version word
(`INTERFACES_VERSION`, 2; the reader also accepts `INTERFACES_VERSION_ONE`, 1), a count word, then
`count` records of `INTERFACE_RECORD_BYTES` (12) bytes. Each record is an interface id (`u64`,
strictly ascending) and that interface's version (`u32`). One list has one encoding. The decoder refuses a count past `MAXIMUM_INTERFACES` (64). This
crate's own interface id is 21 (`INTERFACE_ID`).

### The version pair

In descriptor version 2 a record's version is a pair of two 16-bit halves in one `u32`, the
breaking part in the high half and the additions part in the low half (`InterfaceVersion`). The
breaking part changes when a change can break a program built against an older version. The
additions part counts changes that only add. A host serves a program when the breaking parts are
equal and the program's additions part is at most the host's. In descriptor version 1 the record's
version is one plain number, and the host serves a program only when the two are equal.

- Write with `encode_interfaces`, which is `const`, writes descriptor version 2 and refuses an
  unsorted or repeated list by panicking, which in a constant is a compile error.
  `encode_interfaces_version` writes either descriptor version.
- Declare with `carry_interfaces!`, one line at module scope. It places an `InterfacesNote` in the
  manifest note section. Read its bytes with `InterfacesNote::as_bytes`.
- Read with `decode_interfaces`, which is `const`, returns `Interfaces` or an `Error` and never panics. `Error`
  has one variant per cause: `NoVersion`, `UnknownVersion`, `WrongLength`, and
  `TooManyInterfaces` and `IdsNotAscending`, which name the byte `offset` of the field they
  refuse. It is `#[non_exhaustive]`, so a match on it needs a wildcard arm.
- Walk the list with `Interfaces::iter` or `for entry in list`. The iterator, `Iter`, knows its
  length and walks from either end.
- Read the descriptor version with `Interfaces::descriptor_version`.
- Check with `Interfaces::check_served`. A served version and an absent entry pass. A host may
  still refuse a missing note or a missing entry by its own rule, reading the entry with
  `Interfaces::version_of`. Under descriptor version 2 the pair rule above decides. Under descriptor version 1 only an
  equal version passes. Any other version returns a `CheckServedError` that names the declared and
  the served word. Its fields are public to read, and it is `#[non_exhaustive]`, so only this crate
  builds one.
- Check a host's whole served table in one walk with `Interfaces::check_served_table`, which
  takes the table in ascending id order and returns the first entry the host does not serve. A
  table that is out of order or repeats an id is a fault in the host, and the call panics.
- Both `Error` and `CheckServedError` implement `Display` and `core::error::Error`.

## EXAMPLES

```rust
use interfaces_note::{DeclaredInterface, decode_interfaces, descriptor_bytes, encode_interfaces};

const LIST: [DeclaredInterface; 2] = [
    DeclaredInterface { id: 4, version: 7 },
    DeclaredInterface { id: 9, version: 1 },
];
fn main() -> Result<(), interfaces_note::Error> {
    let bytes: [u8; descriptor_bytes(2)] = encode_interfaces(&LIST);

    let list = decode_interfaces(&bytes)?;
    assert_eq!(list.version_of(4), Some(7));
    assert_eq!(list.check_served(4, 7), Ok(()));
    assert_eq!(list.check_served(5, 3), Ok(())); // no entry, nothing to refuse
    assert_eq!(list.check_served(4, 8), Ok(())); // a host with more additions serves it
    let error = list.check_served(4, 6).unwrap_err();
    assert_eq!((error.declared, error.served), (7, 6));
    for entry in list {
        assert!(LIST.contains(&entry));
    }
    Ok(())
}
```

A host decodes the descriptor once and checks it against its own table, in ascending id order,
refusing a descriptor that does not decode and an entry it does not serve:

```rust
use interfaces_note::{DeclaredInterface, decode_interfaces};

fn check(descriptor: &[u8], served: &[DeclaredInterface]) -> Result<(), Box<dyn core::error::Error>> {
    decode_interfaces(descriptor)?.check_served_table(served)?;
    Ok(())
}

const SERVED: [DeclaredInterface; 2] = [
    DeclaredInterface { id: 4, version: 7 },
    DeclaredInterface { id: 9, version: 1 },
];
assert!(check(&[2, 0, 0, 0, 0, 0, 0, 0], &SERVED).is_ok());
assert!(check(&[9, 0, 0, 0, 0, 0, 0, 0], &SERVED).is_err());
```

## What a stranger needs to place and read the note

- Every word is little-endian, whatever the target's byte order. An ELF note's own header is in the
  file's byte order, so a big-endian file would carry a header this crate does not write, and the
  macro refuses to compile for a big-endian target.
- The linker must keep the section. The link script has to `KEEP` the input section the macro names
  into an output section inside a `PT_NOTE` segment, and that segment has to lie in a readable
  `PT_LOAD`. A link script that drops it leaves the program with no note.
- The note's owner string names the operating system that reads it, and the crate repeats it as a
  constant, `OWNER`, so that it depends on nothing. The rustdoc of `OWNER` and `NOTE_SECTION` gives
  their values.
- A reader matches the note by its owner and its type. `readelf -n` reads type 4 without the owner
  and labels this note a Go build identifier.
- Each interface crate owns its id for good. The registry of ids lives with the system that reads
  the note, and this crate reserves `21` for itself.

## What the proofs cover

Four Kani harnesses in `src/lib.rs` prove the codec. Each has a falsification patch in
`falsifications/` that breaks the code under proof and turns the harness red.

| Harness | Property |
|---|---|
| `interface_verification::an_encoded_interface_list_decodes_back_to_itself` | a list round-trips |
| `interface_verification::a_decoded_interface_list_encodes_back_to_its_bytes` | one list has one encoding |
| `interface_verification::a_version_is_served_when_breaking_parts_match_and_additions_do_not_exceed` | the pair rule, for any two words |
| `interface_verification::decode_interfaces_never_panics` | any bytes give a list or an `Error` |

Unit tests cover the whole-note layout, both descriptor versions and the edges of the pair comparison.

## Building and testing

```sh
cargo test
rustup target add x86_64-unknown-none aarch64-unknown-none-softfloat riscv64imac-unknown-none-elf
cargo build --lib --target x86_64-unknown-none
cargo build --lib --target aarch64-unknown-none-softfloat
cargo build --lib --target riscv64imac-unknown-none-elf
```

### Running the proofs

Install Kani first: run `cargo install --locked kani-verifier --version 0.68.0`, then `cargo kani
setup`. Setup downloads a model checker and the Rust toolchain that Kani pins, so it needs
network access. Then run every harness, in about a minute and a half at about 1.6 gigabytes of peak
memory:

```sh
cargo kani
```

A passing run prints two warnings that look like failures. One says `register_tool` is an unstable
feature. The other lists unsupported constructs (`caller_location`, a foreign function) and says
verification fails if one is reachable, and none is. The answer is the last line, `Complete - 4
successfully verified harnesses, 0 failures, 4 total.`

### Running one falsification patch

Apply the patch, confirm the proof fails, then undo it with the same patch reversed:

```sh
patch -p1 --no-backup-if-mismatch < falsifications/interface_verification.decode_interfaces_never_panics.patch
cargo kani --harness interface_verification::decode_interfaces_never_panics --exact
patch -R -p1 --no-backup-if-mismatch < falsifications/interface_verification.decode_interfaces_never_panics.patch
```

The failing run prints `VERIFICATION:- FAILED` and `cargo kani` exits 1. This one takes about two
minutes.

### Fuzzing

The `fuzz/` crate feeds arbitrary bytes to `decode_interfaces` and checks that an accepted list
encodes back to the same bytes under its own descriptor version and that `version_of` and `check_served` agree with its records. It
needs nightly and `cargo install --locked cargo-fuzz --version 0.13.2`:

```sh
mkdir -p fuzz/corpus/interfaces_decode
cargo +nightly fuzz run interfaces_decode fuzz/corpus/interfaces_decode fuzz/seeds/interfaces_decode -- -max_total_time=60
```

Without `-max_total_time` the run goes on until it finds a crash or is stopped.

The weekly fuzz workflow runs it on a schedule.

## Using it

The project has not published this crate, and publishing is on hold. No release tag exists yet.
Depend on it by git, pinned to a commit of this repository's `main` and never to a branch:

```toml
[dependencies]
interfaces_note = { git = "https://github.com/partsfoundry/interfaces_note", rev = "<full commit hash>" }
```

Once a pre-release tag exists, use `tag = "<that tag>"` in place of `rev`.

## BUGS

- A program names its interfaces by hand in `carry_interfaces!`, although each version comes from
  the interface crate's constant. Deriving the list from the dependency graph at package build is
  not built.
- `check_served` cannot tell a program that left an interface out of its note from one that does
  not use it, so it passes both. A host that requires an entry has to refuse its absence itself.

## Minimum Rust version

Rust 1.88. To check it, install the toolchain and run the tests with `+1.88`:

```sh
rustup toolchain install 1.88 --profile minimal
cargo +1.88 test
```

## License

Licensed under either of MIT (LICENSE-MIT) or Apache-2.0 (LICENSE-APACHE), at your option.
