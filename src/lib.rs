#![doc = include_str!("../README.md")]
#![no_std]
// The crate holds no unsafe code. The `unsafe(link_section)` attribute in `carry_interfaces!`
// expands in the program that calls the macro, never here.
#![forbid(unsafe_code)]

/// **The note's owner string**, without its null (NUL) terminator. A reader matches the note by
/// this owner and the type [`INTERFACES`]. The owner names the operating system that reads the
/// note, and the sibling manifest-note crate holds the same bytes; this crate repeats them so that
/// it depends on nothing. The name is provisional.
pub const OWNER: &[u8] = b"nife"; // wire literal

/// **The input section [`carry_interfaces!`] places the note in**: the manifest note section, which
/// a family of manifest notes shares. The link script keeps it in a `PT_NOTE` segment. The name is
/// provisional.
pub const NOTE_SECTION: &str = ".note.nife.manifest"; // wire literal

/// `OWNER` with its NUL terminator, padded to the note's 4-byte alignment.
const NAME_FIELD_BYTES: usize = 8;

/// The note's three header words.
const HEADER_BYTES: usize = 12;

/// Why a descriptor was refused. A later descriptor version may add a cause, so a match on it
/// needs a wildcard arm.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Error {
    /// Fewer than four bytes, so not even a version.
    NoVersion,
    /// A version this reader does not know. A later layout is refused rather than guessed at.
    UnknownVersion,
    /// A descriptor that is not exactly as long as its count says: cut short, or with bytes after
    /// the last record.
    WrongLength,
    /// The count word holds more than [`MAXIMUM_INTERFACES`].
    #[non_exhaustive]
    TooManyInterfaces {
        /// The byte offset of the count word in the descriptor.
        offset: usize,
    },
    /// A record's id is not greater than the id before it: the ids do not strictly ascend.
    #[non_exhaustive]
    IdsNotAscending {
        /// The byte offset in the descriptor of the record whose id is out of order.
        offset: usize,
    },
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::NoVersion => f.write_str("interfaces descriptor too short to hold a version"),
            Error::UnknownVersion => f.write_str("unknown interfaces descriptor version"),
            Error::WrongLength => {
                f.write_str("interfaces descriptor length disagrees with its count")
            }
            Error::TooManyInterfaces { offset } => write!(
                f,
                "interfaces count at byte {offset} exceeds {MAXIMUM_INTERFACES}"
            ),
            Error::IdsNotAscending { offset } => write!(
                f,
                "interface id at byte {offset} does not ascend from the one before"
            ),
        }
    }
}

impl core::error::Error for Error {}

/// Four bytes at `at`, in order. `const` because a note is built at compile time.
const fn put4(out: &mut [u8], at: usize, v: [u8; 4]) {
    let mut i = 0;
    while i < 4 {
        out[at + i] = v[i];
        i += 1;
    }
}

/// The note type that carries the interfaces a program was built against: `4`.
pub const INTERFACES: u32 = 4;

/// **This interface's number**: `21`. It is this interface's for good: no other interface takes
/// it, and a format change is a new version ([`INTERFACES_VERSION`]), never a new number. The
/// system that reads the note holds the table of numbers. A program declares the pair of this id and
/// [`INTERFACES_VERSION`].
pub const INTERFACE_ID: u64 = 21;

/// The first version of the [`INTERFACES`] descriptor. A record's version is one plain number, and
/// the host compares it for equality. The reader still accepts it.
pub const INTERFACES_VERSION_ONE: u32 = 1;

/// The version of the [`INTERFACES`] descriptor this crate writes: 2. A record's version is an
/// [`InterfaceVersion`] pair held in one `u32`. The reader accepts this version and
/// [`INTERFACES_VERSION_ONE`].
pub const INTERFACES_VERSION: u32 = 2;

/// **A version of an interface, as a pair**: a breaking part and an additions part. The breaking
/// part changes when a change can break a program built against an older one. The additions part
/// counts changes that only add, and a program built against an older additions part keeps
/// working.
///
/// The pair travels as one `u32` of two 16-bit halves, the breaking part in the high half and the
/// additions part in the low half, so comparing two words as numbers orders their versions.
///
/// ```
/// use interfaces_note::InterfaceVersion;
/// let program = InterfaceVersion::new(2, 3);
/// assert_eq!(program.word(), 0x0002_0003);
/// assert!(program.is_served_by(InterfaceVersion::new(2, 3)));
/// assert!(program.is_served_by(InterfaceVersion::new(2, 9)));
/// assert!(!program.is_served_by(InterfaceVersion::new(2, 2)));
/// assert!(!program.is_served_by(InterfaceVersion::new(3, 9)));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct InterfaceVersion {
    /// The breaking part, the high half of the word. It must match the provider's exactly.
    pub breaking: u16,
    /// The additions part, the low half of the word. It must be at most the provider's.
    pub additions: u16,
}

impl InterfaceVersion {
    /// The pair with these two parts.
    pub const fn new(breaking: u16, additions: u16) -> Self {
        Self {
            breaking,
            additions,
        }
    }

    /// The pair held in `word`: the high half is the breaking part, the low half the additions
    /// part. Every word is a pair.
    pub const fn from_word(word: u32) -> Self {
        Self {
            breaking: (word >> 16) as u16,
            additions: (word & 0xffff) as u16,
        }
    }

    /// The pair as one word, breaking part in the high half.
    pub const fn word(self) -> u32 {
        let (high, low) = (self.breaking.to_le_bytes(), self.additions.to_le_bytes());
        u32::from_le_bytes([low[0], low[1], high[0], high[1]])
    }

    /// **Whether a provider at `provider` can serve a program built against this version.** The
    /// breaking parts must be equal, and this additions part must be at most the provider's.
    pub const fn is_served_by(self, provider: Self) -> bool {
        self.breaking == provider.breaking && self.additions <= provider.additions
    }
}

/// The most interfaces one note may declare: 64, far past the handful a program links, and a bound
/// on what a malformed count can make a reader walk.
pub const MAXIMUM_INTERFACES: usize = 64;

/// One record: the interface id, then its version, little-endian.
pub const INTERFACE_RECORD_BYTES: usize = 12;

/// One declared interface: the id its crate owns and the version the program was built against.
///
/// The order is by `id`, then by `version`, the order a descriptor lists its records in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DeclaredInterface {
    /// The crate's `INTERFACE_ID`.
    pub id: u64,
    /// The crate's version constant when the program was built. In a descriptor version 2 it is an
    /// [`InterfaceVersion`] word; in a descriptor version 1 it is a plain number.
    pub version: u32,
}

/// An [`INTERFACES`] descriptor's length for `count` records.
///
/// # Examples
///
/// ```
/// use interfaces_note::descriptor_bytes;
/// assert_eq!(descriptor_bytes(0), 8);
/// assert_eq!(descriptor_bytes(2), 8 + 2 * 12);
/// ```
pub const fn descriptor_bytes(count: usize) -> usize {
    8 + count * INTERFACE_RECORD_BYTES
}

/// The bytes of an interface list, as descriptor version [`INTERFACES_VERSION`] (2). A `const fn`,
/// so a program's list is computed by the compiler; `LEN` is [`descriptor_bytes`] of the list's
/// length.
///
/// # Panics
///
/// On a `LEN` that is not [`descriptor_bytes`] of the list's length, more than
/// [`MAXIMUM_INTERFACES`] entries, or ids that do not strictly ascend. In a constant the panic is a
/// compile error.
///
/// # Examples
///
/// ```
/// use interfaces_note::{DeclaredInterface, decode_interfaces, encode_interfaces, descriptor_bytes};
/// let bytes: [u8; descriptor_bytes(2)] = encode_interfaces(&[
///     DeclaredInterface { id: 1, version: 3 },
///     DeclaredInterface { id: 9, version: 1 },
/// ]);
/// assert_eq!(decode_interfaces(&bytes)?.len(), 2);
/// # Ok::<(), interfaces_note::Error>(())
/// ```
pub const fn encode_interfaces<const LEN: usize>(list: &[DeclaredInterface]) -> [u8; LEN] {
    encode_interfaces_version(INTERFACES_VERSION, list)
}

/// The bytes of an interface list as descriptor version `descriptor_version`, which is
/// [`INTERFACES_VERSION_ONE`] or [`INTERFACES_VERSION`]. The two layouts are identical byte for
/// byte except the first word. The version only changes how a host reads each record's version.
///
/// # Panics
///
/// On any other `descriptor_version`, and on everything [`encode_interfaces`] panics on.
///
/// # Examples
///
/// ```
/// use interfaces_note::{
///     DeclaredInterface, INTERFACES_VERSION_ONE, decode_interfaces, descriptor_bytes,
///     encode_interfaces_version,
/// };
/// let bytes: [u8; descriptor_bytes(1)] = encode_interfaces_version(
///     INTERFACES_VERSION_ONE,
///     &[DeclaredInterface { id: 4, version: 7 }],
/// );
/// assert_eq!(decode_interfaces(&bytes)?.descriptor_version(), INTERFACES_VERSION_ONE);
/// # Ok::<(), interfaces_note::Error>(())
/// ```
pub const fn encode_interfaces_version<const LEN: usize>(
    descriptor_version: u32,
    list: &[DeclaredInterface],
) -> [u8; LEN] {
    assert!(
        descriptor_version == INTERFACES_VERSION_ONE || descriptor_version == INTERFACES_VERSION,
        "a descriptor version is 1 or 2"
    );
    assert!(
        list.len() <= MAXIMUM_INTERFACES,
        "an interface list holds at most 64 entries"
    );
    assert!(
        LEN == descriptor_bytes(list.len()),
        "LEN must be descriptor_bytes(list.len())"
    );
    let mut out = [0u8; LEN];
    write_descriptor(&mut out, 0, descriptor_version, list);
    out
}

/// Write the descriptor for `list` into `out` at `at`. The caller checked the version, the count and
/// that `out` has room for [`descriptor_bytes`] there.
const fn write_descriptor(
    out: &mut [u8],
    at: usize,
    descriptor_version: u32,
    list: &[DeclaredInterface],
) {
    put4(out, at, descriptor_version.to_le_bytes());
    put4(out, at + 4, (list.len() as u32).to_le_bytes());
    let mut i = 0;
    while i < list.len() {
        if i > 0 {
            assert!(
                list[i - 1].id < list[i].id,
                "interface ids strictly ascend, each once"
            );
        }
        let at = at + 8 + i * INTERFACE_RECORD_BYTES;
        let id = list[i].id.to_le_bytes();
        put4(out, at, [id[0], id[1], id[2], id[3]]);
        put4(out, at + 4, [id[4], id[5], id[6], id[7]]);
        put4(out, at + 8, list[i].version.to_le_bytes());
        i += 1;
    }
}

/// **A decoded interface list**: a view of the descriptor [`decode_interfaces`] checked whole.
///
/// `for entry in list` walks it, as [`Interfaces::iter`] does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Interfaces<'a> {
    descriptor_version: u32,
    records: &'a [u8],
}

impl<'a> Interfaces<'a> {
    /// The descriptor version this list was read from: [`INTERFACES_VERSION_ONE`] or
    /// [`INTERFACES_VERSION`]. It decides how [`Interfaces::check_served`] compares a version.
    pub const fn descriptor_version(&self) -> u32 {
        self.descriptor_version
    }

    /// How many interfaces.
    ///
    /// # Examples
    ///
    /// ```
    /// use interfaces_note::{DeclaredInterface, decode_interfaces, descriptor_bytes, encode_interfaces};
    /// let bytes: [u8; descriptor_bytes(2)] = encode_interfaces(&[
    ///     DeclaredInterface { id: 1, version: 3 },
    ///     DeclaredInterface { id: 9, version: 1 },
    /// ]);
    /// assert_eq!(decode_interfaces(&bytes)?.len(), 2);
    /// # Ok::<(), interfaces_note::Error>(())
    /// ```
    pub const fn len(&self) -> usize {
        self.records.len() / INTERFACE_RECORD_BYTES
    }

    /// Whether the list is empty, which a descriptor may say.
    ///
    /// # Examples
    ///
    /// ```
    /// use interfaces_note::{decode_interfaces, descriptor_bytes, encode_interfaces};
    /// let bytes: [u8; descriptor_bytes(0)] = encode_interfaces(&[]);
    /// assert!(decode_interfaces(&bytes)?.is_empty());
    /// # Ok::<(), interfaces_note::Error>(())
    /// ```
    pub const fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The declared interfaces in ascending id order. They come by value, not by reference: the
    /// iterator decodes each record from the descriptor's bytes as it goes, so none is stored to
    /// borrow.
    ///
    /// # Examples
    ///
    /// ```
    /// use interfaces_note::{DeclaredInterface, decode_interfaces, descriptor_bytes, encode_interfaces};
    /// const LIST: [DeclaredInterface; 2] = [
    ///     DeclaredInterface { id: 1, version: 3 },
    ///     DeclaredInterface { id: 9, version: 1 },
    /// ];
    /// let bytes: [u8; descriptor_bytes(2)] = encode_interfaces(&LIST);
    /// let list = decode_interfaces(&bytes)?;
    /// assert!(list.iter().eq(LIST));
    /// assert_eq!(list.iter().rev().next(), Some(LIST[1]));
    /// # Ok::<(), interfaces_note::Error>(())
    /// ```
    pub fn iter(&self) -> Iter<'a> {
        Iter {
            records: self.records.as_chunks::<INTERFACE_RECORD_BYTES>().0.iter(),
        }
    }

    /// The version declared for `id`, or `None` when the program declares nothing about it. A
    /// linear walk: a list holds at most 64 records.
    ///
    /// # Examples
    ///
    /// ```
    /// use interfaces_note::{DeclaredInterface, decode_interfaces, encode_interfaces, descriptor_bytes};
    /// let bytes: [u8; descriptor_bytes(1)] = encode_interfaces(&[DeclaredInterface { id: 4, version: 7 }]);
    /// let list = decode_interfaces(&bytes)?;
    /// assert_eq!(list.version_of(4), Some(7));
    /// assert_eq!(list.version_of(5), None);
    /// # Ok::<(), interfaces_note::Error>(())
    /// ```
    pub const fn version_of(&self, id: u64) -> Option<u32> {
        let mut i = 0;
        while i < self.len() {
            let entry = record_at(self.records, i);
            if entry.id == id {
                return Some(entry.version);
            }
            i += 1;
        }
        None
    }
}

/// **The declared interfaces of an [`Interfaces`] list**, in ascending id order, by value. Made by
/// [`Interfaces::iter`] and by `for entry in list`. It knows its length and walks from either end.
/// The name is provisional.
#[derive(Clone, Debug)]
pub struct Iter<'a> {
    records: core::slice::Iter<'a, [u8; INTERFACE_RECORD_BYTES]>,
}

impl Iterator for Iter<'_> {
    type Item = DeclaredInterface;

    fn next(&mut self) -> Option<DeclaredInterface> {
        self.records.next().map(|r| record_at(r, 0))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.records.size_hint()
    }
}

impl DoubleEndedIterator for Iter<'_> {
    fn next_back(&mut self) -> Option<DeclaredInterface> {
        self.records.next_back().map(|r| record_at(r, 0))
    }
}

impl ExactSizeIterator for Iter<'_> {}

impl core::iter::FusedIterator for Iter<'_> {}

impl<'a> IntoIterator for Interfaces<'a> {
    type Item = DeclaredInterface;
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

impl<'a> IntoIterator for &Interfaces<'a> {
    type Item = DeclaredInterface;
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

/// The record at index `i` of `records`. `const`, so it indexes byte by byte.
const fn record_at(records: &[u8], i: usize) -> DeclaredInterface {
    let r = i * INTERFACE_RECORD_BYTES;
    DeclaredInterface {
        id: u64::from_le_bytes([
            records[r],
            records[r + 1],
            records[r + 2],
            records[r + 3],
            records[r + 4],
            records[r + 5],
            records[r + 6],
            records[r + 7],
        ]),
        version: u32::from_le_bytes([
            records[r + 8],
            records[r + 9],
            records[r + 10],
            records[r + 11],
        ]),
    }
}

/// **An [`INTERFACES`] descriptor, decoded**, or why not. It reads descriptor versions 1 and 2. A
/// descriptor version other than those, a count past
/// [`MAXIMUM_INTERFACES`] or one that disagrees with the length, and ids that do not strictly
/// ascend all refuse, so no second spelling of a list decodes. A `const fn`, so a program can
/// assert at compile time what a descriptor declares.
///
/// # Errors
///
/// - [`Error::NoVersion`] when `d` is shorter than the version word.
/// - [`Error::UnknownVersion`] when the version word is neither 1 nor 2.
/// - [`Error::TooManyInterfaces`] when the count is past [`MAXIMUM_INTERFACES`].
/// - [`Error::WrongLength`] when `d` is not exactly as long as its count says.
/// - [`Error::IdsNotAscending`] when a record's id does not exceed the one before it.
///
/// # Examples
///
/// ```
/// use interfaces_note::{Error, decode_interfaces};
/// assert_eq!(decode_interfaces(&[1, 0]), Err(Error::NoVersion));
/// assert_eq!(decode_interfaces(&[7, 0, 0, 0, 0, 0, 0, 0]), Err(Error::UnknownVersion));
/// assert!(decode_interfaces(&[1, 0, 0, 0, 0, 0, 0, 0])?.is_empty());
/// # Ok::<(), Error>(())
/// ```
pub const fn decode_interfaces(d: &[u8]) -> Result<Interfaces<'_>, Error> {
    let Some((version, rest)) = d.split_first_chunk::<4>() else {
        return Err(Error::NoVersion);
    };
    let descriptor_version = u32::from_le_bytes(*version);
    if descriptor_version != INTERFACES_VERSION_ONE && descriptor_version != INTERFACES_VERSION {
        return Err(Error::UnknownVersion);
    }
    let Some((count, records)) = rest.split_first_chunk::<4>() else {
        return Err(Error::WrongLength);
    };
    let count = u32::from_le_bytes(*count) as usize;
    if count > MAXIMUM_INTERFACES {
        return Err(Error::TooManyInterfaces { offset: 4 });
    }
    if d.len() != descriptor_bytes(count) {
        return Err(Error::WrongLength);
    }
    let mut i = 1;
    while i < count {
        if record_at(records, i - 1).id >= record_at(records, i).id {
            return Err(Error::IdsNotAscending {
                offset: descriptor_bytes(i),
            });
        }
        i += 1;
    }
    Ok(Interfaces {
        descriptor_version,
        records,
    })
}

/// **A program was built against a version of an interface that its host does not serve**, with
/// both sides: what the program declared and what the host serves. The host refuses a spawn with
/// it, so the error names both. [`Interfaces::check_served`] and
/// [`Interfaces::check_served_table`] return it. The name is provisional.
///
/// The fields stay readable. The struct is `#[non_exhaustive]`, so only this crate builds one and a
/// later field breaks no caller; a pattern on it needs `..`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub struct CheckServedError {
    /// The interface's `INTERFACE_ID`.
    pub interface: u64,
    /// The version the program declared.
    pub declared: u32,
    /// The version the host serves.
    pub served: u32,
}

impl core::fmt::Display for CheckServedError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "interface {} declared at version {:#x}, which a host at version {:#x} does not serve",
            self.interface, self.declared, self.served
        )
    }
}

impl core::error::Error for CheckServedError {}

impl Interfaces<'_> {
    /// **Whether this list's entry for `interface` is a version the host serves.** `served` is the
    /// host's version word. `Ok` when the host serves the entry, and also when the list declares
    /// nothing about `interface`: this function compares an entry and has none to compare. A host
    /// that requires the entry refuses its absence itself, with [`Interfaces::version_of`]; `Ok`
    /// here does not mean the program may run. How the entry compares depends on the descriptor
    /// version:
    ///
    /// - Descriptor version 1: equality. Either side of `served` refuses.
    /// - Descriptor version 2: both words are [`InterfaceVersion`] pairs. The breaking parts must be
    ///   equal, and the program's additions part must be at most the host's.
    ///
    /// # Errors
    ///
    /// [`CheckServedError`], naming both words, when the list declares `interface` at a version a
    /// host at `served` does not serve.
    ///
    /// # Examples
    ///
    /// ```
    /// use interfaces_note::{DeclaredInterface, decode_interfaces, encode_interfaces, descriptor_bytes};
    /// let bytes: [u8; descriptor_bytes(1)] = encode_interfaces(&[DeclaredInterface { id: 4, version: 7 }]);
    /// let list = decode_interfaces(&bytes)?;
    /// // Descriptor version 2: the entry is the pair 0.7, so a host at 0.8 serves it.
    /// assert!(list.check_served(4, 7).is_ok());
    /// assert!(list.check_served(4, 8).is_ok());
    /// assert!(list.check_served(4, 6).is_err());
    /// assert!(list.check_served(4, 0x0001_0007).is_err(), "a different breaking part");
    /// assert!(list.check_served(5, 1).is_ok(), "no entry, nothing to refuse");
    /// # Ok::<(), interfaces_note::Error>(())
    /// ```
    pub const fn check_served(&self, interface: u64, served: u32) -> Result<(), CheckServedError> {
        match self.version_of(interface) {
            Some(declared) if !self.serves(declared, served) => Err(CheckServedError {
                interface,
                declared,
                served,
            }),
            _ => Ok(()),
        }
    }

    /// **[`Interfaces::check_served`] for a host's whole served table, in one walk.** `served`
    /// lists each interface the host serves as a [`DeclaredInterface`] of its id and the host's
    /// version word, in strictly ascending id order. The walk merges the two ascending lists, so it
    /// reads each record once where a call of `check_served` per interface restarts from the first.
    /// An interface on one side only passes, as it does in `check_served`. The name is
    /// provisional.
    ///
    /// # Errors
    ///
    /// [`CheckServedError`] for the entry with the lowest id that the host does not serve.
    ///
    /// # Panics
    ///
    /// When the ids of `served` do not strictly ascend. A host's table is its own constant, so the
    /// order is the caller's to keep.
    ///
    /// # Examples
    ///
    /// ```
    /// use interfaces_note::{DeclaredInterface, decode_interfaces, descriptor_bytes, encode_interfaces};
    /// let bytes: [u8; descriptor_bytes(2)] = encode_interfaces(&[
    ///     DeclaredInterface { id: 4, version: 7 },
    ///     DeclaredInterface { id: 9, version: 1 },
    /// ]);
    /// let list = decode_interfaces(&bytes)?;
    /// let host = [
    ///     DeclaredInterface { id: 2, version: 5 },
    ///     DeclaredInterface { id: 4, version: 8 },
    ///     DeclaredInterface { id: 9, version: 1 },
    /// ];
    /// assert_eq!(list.check_served_table(&host), Ok(()));
    /// let older = [DeclaredInterface { id: 4, version: 6 }];
    /// assert_eq!(list.check_served_table(&older).unwrap_err().interface, 4);
    /// # Ok::<(), interfaces_note::Error>(())
    /// ```
    pub const fn check_served_table(
        &self,
        served: &[DeclaredInterface],
    ) -> Result<(), CheckServedError> {
        let mut j = 1;
        while j < served.len() {
            assert!(
                served[j - 1].id < served[j].id,
                "served interface ids strictly ascend, each once"
            );
            j += 1;
        }
        let (mut i, mut j) = (0, 0);
        while i < self.len() && j < served.len() {
            let entry = record_at(self.records, i);
            let host = served[j];
            if entry.id < host.id {
                i += 1;
            } else if entry.id > host.id {
                j += 1;
            } else if self.serves(entry.version, host.version) {
                // The next step passes the host entry, whose id is now below the list's.
                i += 1;
            } else {
                return Err(CheckServedError {
                    interface: entry.id,
                    declared: entry.version,
                    served: host.version,
                });
            }
        }
        Ok(())
    }

    /// Whether a host at `served` serves a record that declares `declared`, by this list's
    /// descriptor version.
    const fn serves(&self, declared: u32, served: u32) -> bool {
        if self.descriptor_version == INTERFACES_VERSION_ONE {
            declared == served
        } else {
            InterfaceVersion::from_word(declared).is_served_by(InterfaceVersion::from_word(served))
        }
    }
}

/// How long a whole [`INTERFACES`] note is for `count` records: header, owner and descriptor. Every
/// part is a multiple of four, so there is no trailing pad.
///
/// # Examples
///
/// ```
/// use interfaces_note::{descriptor_bytes, note_bytes};
/// assert_eq!(note_bytes(1), 12 + 8 + descriptor_bytes(1));
/// ```
pub const fn note_bytes(count: usize) -> usize {
    HEADER_BYTES + NAME_FIELD_BYTES + descriptor_bytes(count)
}

/// **A whole [`INTERFACES`] note**, what [`carry_interfaces!`] places. `N` is
/// [`note_bytes`] of the list. The bytes are private, so only [`InterfacesNote::of`] makes one;
/// read them with [`InterfacesNote::as_bytes`].
#[derive(Clone, PartialEq, Eq, Debug)]
#[repr(C, align(4))]
pub struct InterfacesNote<const N: usize>([u8; N]);

impl<const N: usize> InterfacesNote<N> {
    /// The note declaring `list`.
    ///
    /// # Panics
    ///
    /// On an `N` that is not [`note_bytes`] of the list, and on everything [`encode_interfaces`]
    /// panics on. In a constant the panic is a compile error.
    ///
    /// # Examples
    ///
    /// ```
    /// use interfaces_note::{DeclaredInterface, InterfacesNote, OWNER, note_bytes};
    /// const NOTE: InterfacesNote<{ note_bytes(1) }> =
    ///     InterfacesNote::of(&[DeclaredInterface { id: 4, version: 7 }]);
    /// assert_eq!(NOTE.as_bytes().len(), note_bytes(1));
    /// assert_eq!(&NOTE.as_bytes()[12..12 + OWNER.len()], OWNER);
    /// ```
    pub const fn of(list: &[DeclaredInterface]) -> Self {
        assert!(
            N == note_bytes(list.len()),
            "N must be note_bytes(list.len())"
        );
        assert!(
            list.len() <= MAXIMUM_INTERFACES,
            "an interface list holds at most 64 entries"
        );
        let descriptor = N - HEADER_BYTES - NAME_FIELD_BYTES;
        let mut out = [0u8; N];
        put4(&mut out, 0, ((OWNER.len() + 1) as u32).to_le_bytes());
        put4(&mut out, 4, (descriptor as u32).to_le_bytes());
        put4(&mut out, 8, INTERFACES.to_le_bytes());
        put4(
            &mut out,
            HEADER_BYTES,
            [OWNER[0], OWNER[1], OWNER[2], OWNER[3]],
        );
        write_descriptor(
            &mut out,
            HEADER_BYTES + NAME_FIELD_BYTES,
            INTERFACES_VERSION,
            list,
        );
        Self(out)
    }

    /// The note's bytes, as a loader reads them.
    pub const fn as_bytes(&self) -> &[u8; N] {
        &self.0
    }
}

/// **Declare the interface versions this program was built against.** One line at module scope in
/// the program's root. It takes a `&[DeclaredInterface]` in ascending id order, each version read from the
/// interface crate's constant, and places one [`InterfacesNote`] in [`NOTE_SECTION`]:
///
/// ```
/// # // The section name is an ELF one, and a Mach-O host refuses it, so `cargo test` on macOS
/// # // builds the example only where the note can exist.
/// # #[cfg(not(target_vendor = "apple"))]
/// # mod program_root {
/// interfaces_note::carry_interfaces!(&[
///     interfaces_note::DeclaredInterface { id: 1, version: 1 },
/// ]);
/// # }
/// ```
///
/// An unsorted list is a compile error, and so is a big-endian target, whose readers expect a note
/// header this crate does not write. A program calls this macro once, in its root, and a library
/// never calls it. The static it declares is named `CARRIED_INTERFACES_NOTE` and exports the
/// provisional symbol `carried_interfaces_note`, so a second call anywhere in a program is a
/// duplicate symbol, refused when the program is built or linked:
///
/// ```compile_fail
/// mod first {
///     interfaces_note::carry_interfaces!(&[
///         interfaces_note::DeclaredInterface { id: 1, version: 1 },
///     ]);
/// }
/// mod second {
///     interfaces_note::carry_interfaces!(&[
///         interfaces_note::DeclaredInterface { id: 2, version: 1 },
///     ]);
/// }
/// fn main() {}
/// ```
#[macro_export]
macro_rules! carry_interfaces {
    ($list:expr) => {
        #[cfg(target_endian = "big")]
        ::core::compile_error!(
            "interfaces_note writes a little-endian note, which no reader of a big-endian file can walk"
        );
        #[used]
        #[unsafe(export_name = "carried_interfaces_note")] // provisional symbol name
        #[unsafe(link_section = ".note.nife.manifest")] // wire literal
        static CARRIED_INTERFACES_NOTE: $crate::InterfacesNote<
            { $crate::note_bytes($list.len()) },
        > = $crate::InterfacesNote::of($list);
    };
}

#[cfg(kani)]
mod interface_verification {
    use super::*;

    /// Falsification: replayable `falsifications/interface_verification.a_decoded_interface_list_encodes_back_to_its_bytes.patch`
    /// **Whatever `decode_interfaces` accepts, `encode_interfaces` spells back byte for byte**,
    /// for a list of two. This is the one-encoding claim: one list has one encoding.
    ///
    #[kani::proof]
    #[kani::unwind(33)]
    fn a_decoded_interface_list_encodes_back_to_its_bytes() {
        let d: [u8; descriptor_bytes(2)] = kani::any();
        if let Ok(list) = decode_interfaces(&d) {
            let mut declared = [DeclaredInterface { id: 0, version: 0 }; 2];
            let mut n = 0;
            for entry in list.iter() {
                declared[n] = entry;
                n += 1;
            }
            assert!(n == 2);
            let again = encode_interfaces_version::<{ descriptor_bytes(2) }>(
                list.descriptor_version(),
                &declared,
            );
            assert!(again == d);
        }
    }

    /// Falsification: replayable `falsifications/interface_verification.an_encoded_interface_list_decodes_back_to_itself.patch`
    /// **Whatever `encode_interfaces` writes, `decode_interfaces` reads back**, for a list of two
    /// with symbolic versions and symbolic ascending ids: the other direction of the one-encoding
    /// claim.
    ///
    #[kani::proof]
    #[kani::unwind(33)]
    fn an_encoded_interface_list_decodes_back_to_itself() {
        let (first_id, second_id): (u64, u64) = (kani::any(), kani::any());
        kani::assume(first_id < second_id);
        let list = [
            DeclaredInterface {
                id: first_id,
                version: kani::any(),
            },
            DeclaredInterface {
                id: second_id,
                version: kani::any(),
            },
        ];
        let bytes: [u8; descriptor_bytes(2)] = encode_interfaces(&list);
        let Ok(decoded) = decode_interfaces(&bytes) else {
            panic!("an encoded list was refused");
        };
        let mut n = 0;
        for entry in decoded.iter() {
            assert!(n < 2 && entry == list[n]);
            n += 1;
        }
        assert!(n == 2);
    }

    /// Falsification: replayable `falsifications/interface_verification.a_version_is_served_when_breaking_parts_match_and_additions_do_not_exceed.patch`
    /// **A version is served exactly when the breaking parts are equal and the program's additions
    /// part is at most the host's**, for any two words, and the pair survives a trip through its
    /// word.
    ///
    #[kani::proof]
    fn a_version_is_served_when_breaking_parts_match_and_additions_do_not_exceed() {
        let (program, host): (u32, u32) = (kani::any(), kani::any());
        let served =
            InterfaceVersion::from_word(program).is_served_by(InterfaceVersion::from_word(host));
        assert!(
            served == ((program >> 16) == (host >> 16) && (program & 0xffff) <= (host & 0xffff))
        );
        assert!(InterfaceVersion::from_word(program).word() == program);
    }

    /// Falsification: replayable `falsifications/interface_verification.decode_interfaces_never_panics.patch`
    /// **`decode_interfaces` never panics, at any length up to one past a list of two.**
    ///
    #[kani::proof]
    #[kani::unwind(34)]
    fn decode_interfaces_never_panics() {
        let d: [u8; descriptor_bytes(2) + 1] = kani::any();
        let len: usize = kani::any();
        kani::assume(len <= d.len());
        let _ = decode_interfaces(&d[..len]);
    }
}

#[cfg(test)]
mod interface_tests {
    extern crate std;

    use super::*;

    const LIST: [DeclaredInterface; 3] = [
        DeclaredInterface { id: 1, version: 1 },
        DeclaredInterface { id: 4, version: 7 },
        DeclaredInterface {
            id: 0x0102_0304_0506_0708,
            version: 0x0a0b_0c0d,
        },
    ];

    /// **A list round-trips, and the wire bytes are where the table says.** An id whose eight bytes
    /// all differ and a version whose four differ, so a swapped or shifted byte shows.
    #[test]
    fn a_list_round_trips_at_the_documented_offsets() {
        let bytes: [u8; descriptor_bytes(3)] = encode_interfaces(&LIST);
        assert_eq!(&bytes[..8], &[2, 0, 0, 0, 3, 0, 0, 0]);
        assert_eq!(
            &bytes[8 + 24..],
            &[8, 7, 6, 5, 4, 3, 2, 1, 0x0d, 0x0c, 0x0b, 0x0a]
        );
        let list = decode_interfaces(&bytes).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list.descriptor_version(), INTERFACES_VERSION);
        assert!(list.iter().eq(LIST.iter().copied()));
        assert_eq!(list.version_of(4), Some(7));
        assert_eq!(list.version_of(0x0102_0304_0506_0708), Some(0x0a0b_0c0d));
        assert_eq!(list.version_of(2), None);
        assert_eq!(list.version_of(u64::MAX), None);
    }

    /// **An empty list is a list**: a program may declare nothing and still carry the note.
    #[test]
    fn an_empty_list_round_trips() {
        let bytes: [u8; descriptor_bytes(0)] = encode_interfaces(&[]);
        let list = decode_interfaces(&bytes).unwrap();
        assert!(list.is_empty());
        assert_eq!(list.version_of(1), None);
        let one: [u8; descriptor_bytes(1)] =
            encode_interfaces(&[DeclaredInterface { id: 9, version: 2 }]);
        assert!(!decode_interfaces(&one).unwrap().is_empty());
    }

    /// **The largest list decodes and is searched whole**, and one more record is refused: the
    /// bound is on the count, `MAXIMUM_INTERFACES` itself being allowed.
    #[test]
    fn a_list_of_exactly_the_maximum_round_trips() {
        let mut list = [DeclaredInterface { id: 0, version: 0 }; MAXIMUM_INTERFACES];
        for (i, entry) in list.iter_mut().enumerate() {
            *entry = DeclaredInterface {
                id: i as u64 + 1,
                version: i as u32 + 100,
            };
        }
        let bytes: [u8; descriptor_bytes(MAXIMUM_INTERFACES)] = encode_interfaces(&list);
        let decoded = decode_interfaces(&bytes).unwrap();
        assert_eq!(decoded.len(), MAXIMUM_INTERFACES);
        assert_eq!(decoded.version_of(1), Some(100));
        assert_eq!(decoded.version_of(64), Some(163));
        assert_eq!(decoded.version_of(65), None);
        let mut over = [0u8; descriptor_bytes(MAXIMUM_INTERFACES + 1)];
        over[..bytes.len()].copy_from_slice(&bytes);
        over[0..4].copy_from_slice(&INTERFACES_VERSION.to_le_bytes());
        over[4..8].copy_from_slice(&(MAXIMUM_INTERFACES as u32 + 1).to_le_bytes());
        assert_eq!(
            decode_interfaces(&over),
            Err(Error::TooManyInterfaces { offset: 4 })
        );
        // The same count past the maximum is refused under descriptor version 1 as well.
        let mut over_one = over;
        over_one[0..4].copy_from_slice(&INTERFACES_VERSION_ONE.to_le_bytes());
        assert_eq!(
            decode_interfaces(&over_one),
            Err(Error::TooManyInterfaces { offset: 4 })
        );
    }

    /// **One list, one encoding**: each byte the layout fixes is checked, and so is the order.
    #[test]
    fn a_respelled_list_is_refused() {
        let good: [u8; descriptor_bytes(3)] = encode_interfaces(&LIST);
        let refused = |at: usize, b: u8| {
            let mut d = good;
            d[at] = b;
            decode_interfaces(&d).err()
        };
        assert_eq!(refused(0, 3), Some(Error::UnknownVersion));
        assert_eq!(refused(0, 0), Some(Error::UnknownVersion));
        assert_eq!(refused(1, 1), Some(Error::UnknownVersion));
        assert_eq!(refused(4, 2), Some(Error::WrongLength));
        assert_eq!(
            refused(5, 1),
            Some(Error::TooManyInterfaces { offset: 4 }),
            "a count past the maximum"
        );
        // The first two records swapped, and the first one repeated: every byte valid, the order not.
        let mut swapped = good;
        swapped.copy_within(8 + 12..8 + 24, 8);
        swapped[8 + 12..8 + 24].copy_from_slice(&good[8..8 + 12]);
        assert_eq!(
            decode_interfaces(&swapped),
            Err(Error::IdsNotAscending { offset: 8 + 12 })
        );
        let mut twice = good;
        twice.copy_within(8..8 + 12, 8 + 12);
        assert_eq!(
            decode_interfaces(&twice),
            Err(Error::IdsNotAscending { offset: 8 + 12 })
        );
        assert_eq!(decode_interfaces(&good[..3]), Err(Error::NoVersion));
        assert_eq!(decode_interfaces(&good[..6]), Err(Error::WrongLength));
        assert_eq!(
            decode_interfaces(&good[..good.len() - 1]),
            Err(Error::WrongLength)
        );
    }

    /// **Both refusals print one lower-case line with no closing period**, and each is a
    /// `core::error::Error` with no source.
    #[test]
    fn the_refusals_print_themselves() {
        use std::string::ToString;
        let errors = [
            (
                Error::NoVersion,
                "interfaces descriptor too short to hold a version",
            ),
            (
                Error::UnknownVersion,
                "unknown interfaces descriptor version",
            ),
            (
                Error::WrongLength,
                "interfaces descriptor length disagrees with its count",
            ),
            (
                Error::TooManyInterfaces { offset: 4 },
                "interfaces count at byte 4 exceeds 64",
            ),
            (
                Error::IdsNotAscending { offset: 20 },
                "interface id at byte 20 does not ascend from the one before",
            ),
        ];
        for (error, message) in errors {
            assert_eq!(error.to_string(), message);
            assert!(core::error::Error::source(&error).is_none());
        }
        let refusal = CheckServedError {
            interface: 4,
            declared: 7,
            served: 0x0001_0007,
        };
        assert_eq!(
            refusal.to_string(),
            "interface 4 declared at version 0x7, which a host at version 0x10007 does not serve"
        );
        assert!(core::error::Error::source(&refusal).is_none());
    }

    /// **The encoder refuses an unsorted or repeated list**, which in a constant is a compile error.
    #[test]
    #[should_panic(expected = "ascend")]
    fn a_list_out_of_order_is_not_encoded() {
        let _: [u8; descriptor_bytes(2)] = encode_interfaces(&[
            DeclaredInterface { id: 2, version: 1 },
            DeclaredInterface { id: 1, version: 1 },
        ]);
    }

    /// **A whole note has the header, the owner, the type and the descriptor** that a loader
    /// finds, and nothing after.
    #[test]
    fn a_whole_note_carries_its_header_and_descriptor() {
        const N: usize = note_bytes(3);
        let note = InterfacesNote::<N>::of(&LIST);
        let b = *note.as_bytes();
        assert_eq!(&b[..4], &5u32.to_le_bytes());
        assert_eq!(&b[4..8], &(descriptor_bytes(3) as u32).to_le_bytes());
        assert_eq!(&b[8..12], &INTERFACES.to_le_bytes());
        assert_eq!(&b[12..16], b"nife"); // wire literal
        assert_eq!(&b[12..16], OWNER);
        assert_eq!(&b[16..20], &[0, 0, 0, 0]);
        assert_eq!(b.len(), 20 + descriptor_bytes(3));
        assert_eq!(decode_interfaces(&b[20..]).unwrap().version_of(4), Some(7));
    }

    /// **The version pair is two halves of one word**, breaking part high, and the word orders
    /// versions as numbers do.
    #[test]
    fn a_pair_is_two_halves_of_one_word() {
        let pair = InterfaceVersion::new(0x0102, 0x0304);
        assert_eq!(pair.word(), 0x0102_0304);
        assert_eq!(InterfaceVersion::from_word(0x0102_0304), pair);
        assert_eq!(InterfaceVersion::from_word(0), InterfaceVersion::new(0, 0));
        assert_eq!(
            InterfaceVersion::from_word(u32::MAX),
            InterfaceVersion::new(u16::MAX, u16::MAX)
        );
        assert_eq!(InterfaceVersion::new(u16::MAX, 0).word(), 0xffff_0000);
        assert_eq!(InterfaceVersion::new(0, u16::MAX).word(), 0x0000_ffff);
        assert!(InterfaceVersion::new(1, 0).word() > InterfaceVersion::new(0, u16::MAX).word());
    }

    /// **The comparison edges**: the breaking part must be equal, and the additions part must be
    /// at most the provider's. Each edge is tried one step either side.
    #[test]
    fn a_pair_is_served_when_breaking_matches_and_additions_do_not_exceed() {
        let served = |program: (u16, u16), host: (u16, u16)| {
            InterfaceVersion::new(program.0, program.1)
                .is_served_by(InterfaceVersion::new(host.0, host.1))
        };
        assert!(served((2, 5), (2, 5)), "equal");
        assert!(served((2, 4), (2, 5)), "fewer additions");
        assert!(served((2, 0), (2, 0)), "zero additions");
        assert!(!served((2, 6), (2, 5)), "more additions than the provider");
        assert!(!served((1, 5), (2, 5)), "an older breaking part");
        assert!(!served((3, 5), (2, 5)), "a newer breaking part");
        assert!(
            !served((1, 0), (2, 9)),
            "fewer additions never excuse an older breaking part"
        );
        assert!(
            !served((3, 0), (2, 9)),
            "fewer additions never excuse a newer breaking part"
        );
        assert!(
            served((u16::MAX, u16::MAX), (u16::MAX, u16::MAX)),
            "the largest pair"
        );
        assert!(served((0, 0), (0, u16::MAX)));
        assert!(!served((0, u16::MAX), (0, u16::MAX - 1)));
        assert!(!served((u16::MAX, 0), (0, 0)));
    }

    /// **A descriptor version 2 list checks by the pair**: a host at a later additions part serves
    /// the program, a host at an earlier one or another breaking part refuses it with both words.
    #[test]
    fn a_version_two_entry_checks_by_the_pair() {
        let program = InterfaceVersion::new(2, 5).word();
        let bytes: [u8; descriptor_bytes(1)] = encode_interfaces(&[DeclaredInterface {
            id: 4,
            version: program,
        }]);
        let list = decode_interfaces(&bytes).unwrap();
        assert_eq!(list.descriptor_version(), INTERFACES_VERSION);
        let check =
            |host: (u16, u16)| list.check_served(4, InterfaceVersion::new(host.0, host.1).word());
        assert_eq!(check((2, 5)), Ok(()));
        assert_eq!(check((2, 6)), Ok(()));
        assert_eq!(check((2, u16::MAX)), Ok(()));
        let refusal = |host: (u16, u16)| {
            Err(CheckServedError {
                interface: 4,
                declared: program,
                served: InterfaceVersion::new(host.0, host.1).word(),
            })
        };
        assert_eq!(check((2, 4)), refusal((2, 4)));
        assert_eq!(check((1, 9)), refusal((1, 9)));
        assert_eq!(check((3, 0)), refusal((3, 0)));
        assert_eq!(
            list.check_served(5, 0),
            Ok(()),
            "no entry, nothing to refuse"
        );
    }

    /// **A descriptor version 1 list is still read, and still checks by equality**: either side of
    /// the served word refuses, even where the pair rule would accept. The same words under
    /// version 2 are served.
    #[test]
    fn a_version_one_entry_checks_by_equality() {
        let entries = [DeclaredInterface { id: 4, version: 7 }];
        let one: [u8; descriptor_bytes(1)] =
            encode_interfaces_version(INTERFACES_VERSION_ONE, &entries);
        assert_eq!(&one[..4], &[1, 0, 0, 0]);
        let list = decode_interfaces(&one).unwrap();
        assert_eq!(list.descriptor_version(), INTERFACES_VERSION_ONE);
        assert_eq!(list.version_of(4), Some(7));
        assert_eq!(list.check_served(4, 7), Ok(()));
        let refusal = |served| {
            Err(CheckServedError {
                interface: 4,
                declared: 7,
                served,
            })
        };
        assert_eq!(
            list.check_served(4, 8),
            refusal(8),
            "a larger word is not served"
        );
        assert_eq!(list.check_served(4, 6), refusal(6));
        assert_eq!(list.check_served(4, 0x0001_0007), refusal(0x0001_0007));
        assert_eq!(
            list.check_served(5, 99),
            Ok(()),
            "no entry, nothing to refuse"
        );

        let two: [u8; descriptor_bytes(1)] = encode_interfaces(&entries);
        assert_eq!(
            decode_interfaces(&two).unwrap().check_served(4, 8),
            Ok(()),
            "the pair rule serves what equality refuses"
        );
        // The two descriptors differ in the first word and nowhere else.
        assert_eq!(&one[4..], &two[4..]);
        assert_eq!(&two[..4], &[2, 0, 0, 0]);
    }

    /// **A whole version 1 list and its empty form both decode**, and the encoder refuses a
    /// descriptor version it does not write.
    #[test]
    fn the_reader_keeps_descriptor_version_one() {
        let empty_one = [1, 0, 0, 0, 0, 0, 0, 0];
        let empty_two = [2, 0, 0, 0, 0, 0, 0, 0];
        assert!(decode_interfaces(&empty_one).unwrap().is_empty());
        assert!(decode_interfaces(&empty_two).unwrap().is_empty());
        assert_eq!(
            decode_interfaces(&empty_one).unwrap().descriptor_version(),
            1
        );
        assert_eq!(
            decode_interfaces(&empty_two).unwrap().descriptor_version(),
            2
        );
        assert_eq!(
            decode_interfaces(&[3, 0, 0, 0, 0, 0, 0, 0]),
            Err(Error::UnknownVersion)
        );
    }

    /// **The encoder refuses a descriptor version it does not write.**
    #[test]
    #[should_panic(expected = "descriptor version")]
    fn an_unknown_descriptor_version_is_not_encoded() {
        let _: [u8; descriptor_bytes(0)] = encode_interfaces_version(3, &[]);
    }

    /// **An absent entry passes under both descriptor versions**, and an empty list passes.
    #[test]
    fn an_absent_entry_passes_under_both_versions() {
        for version in [INTERFACES_VERSION_ONE, INTERFACES_VERSION] {
            let empty: [u8; descriptor_bytes(0)] = encode_interfaces_version(version, &[]);
            let list = decode_interfaces(&empty).unwrap();
            assert_eq!(list.check_served(1, 1), Ok(()));
        }
    }

    /// **The section constant is the literal the macro writes.** An attribute takes only a literal,
    /// so the macro spells the section out, and this test reads the macro's source to tie the two.
    #[test]
    fn the_macro_places_the_note_in_the_section_constant() {
        let source = include_str!("lib.rs");
        let attribute = std::format!("#[unsafe(link_section = \"{NOTE_SECTION}\")]");
        assert_eq!(source.matches(attribute.as_str()).count(), 1);
        assert_eq!(
            source.matches("link_section = \"").count(),
            1,
            "the macro writes one section"
        );
    }

    /// **The iterator is named, knows its length and walks from either end**, and a list walks
    /// with `for` by value and by reference.
    #[test]
    fn the_iterator_knows_its_length_and_walks_both_ways() {
        let bytes: [u8; descriptor_bytes(3)] = encode_interfaces(&LIST);
        let list = decode_interfaces(&bytes).unwrap();
        let mut walk: Iter<'_> = list.iter();
        assert_eq!(walk.len(), 3);
        assert_eq!(walk.size_hint(), (3, Some(3)));
        assert_eq!(walk.next(), Some(LIST[0]));
        assert_eq!(walk.len(), 2);
        let mut again = walk.clone();
        assert_eq!(walk.next_back(), Some(LIST[2]));
        assert_eq!(walk.len(), 1);
        assert_eq!(walk.next_back(), Some(LIST[1]));
        assert_eq!(walk.next_back(), None);
        assert_eq!(walk.next(), None);
        assert_eq!(again.next(), Some(LIST[1]), "a clone walks on its own");
        assert!(list.iter().rev().eq(LIST.iter().rev().copied()));
        let mut by_value = std::vec::Vec::new();
        for entry in list {
            by_value.push(entry);
        }
        let mut by_reference = std::vec::Vec::new();
        for entry in &list {
            by_reference.push(entry);
        }
        assert_eq!(by_value, LIST);
        assert_eq!(by_reference, LIST);
    }

    /// **The decoder and the check run in a constant**, so a program can assert at compile time
    /// what its descriptor declares.
    #[test]
    fn the_decoder_runs_at_compile_time() {
        const BYTES: [u8; descriptor_bytes(3)] = encode_interfaces(&LIST);
        const DECLARED: usize = match decode_interfaces(&BYTES) {
            Ok(list) => list.len(),
            Err(_) => panic!("the list decodes"),
        };
        const SEVEN: Option<u32> = match decode_interfaces(&BYTES) {
            Ok(list) => list.version_of(4),
            Err(_) => None,
        };
        const SERVED: bool = match decode_interfaces(&BYTES) {
            Ok(list) => list.check_served(4, 8).is_ok() && list.check_served(4, 6).is_err(),
            Err(_) => false,
        };
        const TABLE: bool = match decode_interfaces(&BYTES) {
            Ok(list) => {
                let behind = [DeclaredInterface { id: 4, version: 6 }];
                let ahead = [
                    DeclaredInterface { id: 0, version: 0 },
                    DeclaredInterface { id: 4, version: 8 },
                    DeclaredInterface { id: 5, version: 0 },
                ];
                list.check_served_table(&ahead).is_ok() && list.check_served_table(&behind).is_err()
            }
            Err(_) => false,
        };
        const REFUSED: Result<Interfaces<'static>, Error> = decode_interfaces(&[2, 0, 0, 0, 1]);
        assert_eq!(DECLARED, 3);
        assert_eq!(SEVEN, Some(7));
        const { assert!(SERVED) };
        const { assert!(TABLE) };
        assert_eq!(REFUSED, Err(Error::WrongLength));
    }

    /// **The order of declared interfaces is the descriptor's**: by id, then by version.
    #[test]
    fn declared_interfaces_order_by_id_then_version() {
        let mut shuffled = [LIST[2], LIST[0], LIST[1]];
        shuffled.sort();
        assert_eq!(shuffled, LIST);
        assert!(DeclaredInterface { id: 1, version: 9 } < DeclaredInterface { id: 2, version: 0 });
        assert!(DeclaredInterface { id: 1, version: 1 } < DeclaredInterface { id: 1, version: 2 });
        let note = InterfacesNote::<{ note_bytes(3) }>::of(&LIST);
        assert_eq!(note.clone(), note);
        assert!(std::format!("{note:?}").starts_with("InterfacesNote(["));
    }

    /// **The table check merges the two lists**: an entry the host serves passes, an interface on
    /// one side only passes, and the first entry the host does not serve is the error.
    #[test]
    fn the_table_check_finds_the_first_entry_not_served() {
        let bytes: [u8; descriptor_bytes(3)] = encode_interfaces(&LIST);
        let list = decode_interfaces(&bytes).unwrap();
        let host = |entries: &[(u64, u32)]| -> std::vec::Vec<DeclaredInterface> {
            entries
                .iter()
                .map(|&(id, version)| DeclaredInterface { id, version })
                .collect()
        };
        let big = 0x0102_0304_0506_0708;
        assert_eq!(list.check_served_table(&[]), Ok(()));
        assert_eq!(
            list.check_served_table(&host(&[(1, 1), (4, 7), (big, 0x0a0b_0c0d)])),
            Ok(())
        );
        assert_eq!(
            list.check_served_table(&host(&[(0, 0), (2, 0), (4, 9), (5, 0), (u64::MAX, 0)])),
            Ok(()),
            "interfaces on one side only, and a host with more additions"
        );
        let error = |interface, declared, served| {
            Err(CheckServedError {
                interface,
                declared,
                served,
            })
        };
        assert_eq!(
            list.check_served_table(&host(&[(1, 1), (4, 6), (big, 0)])),
            error(4, 7, 6),
            "the lowest entry not served"
        );
        assert_eq!(
            list.check_served_table(&host(&[(1, 0x0001_0001)])),
            error(1, 1, 0x0001_0001),
            "the first record"
        );
        assert_eq!(
            list.check_served_table(&host(&[(3, 1), (big, 0x0a0b_0c0c)])),
            error(big, 0x0a0b_0c0d, 0x0a0b_0c0c),
            "the last record, after a host entry the list lacks"
        );
        // Each entry checks as `check_served` checks it, under both descriptor versions.
        let one: [u8; descriptor_bytes(3)] =
            encode_interfaces_version(INTERFACES_VERSION_ONE, &LIST);
        let one = decode_interfaces(&one).unwrap();
        assert_eq!(one.check_served_table(&host(&[(4, 8)])), error(4, 7, 8));
        assert_eq!(list.check_served_table(&host(&[(4, 8)])), Ok(()));
    }

    /// **A served table out of order is the caller's error**, and panics rather than answering.
    #[test]
    #[should_panic(expected = "served interface ids strictly ascend")]
    fn a_served_table_out_of_order_panics() {
        let bytes: [u8; descriptor_bytes(0)] = encode_interfaces(&[]);
        let list = decode_interfaces(&bytes).unwrap();
        let _ = list.check_served_table(&[
            DeclaredInterface { id: 2, version: 1 },
            DeclaredInterface { id: 2, version: 1 },
        ]);
    }
}
