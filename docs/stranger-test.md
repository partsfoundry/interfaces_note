# The stranger cadence

The release's whole claim is that a stranger, given this repository and nothing else, can build
the crate and run its proofs from the README alone. A real agent runs that check on a
cadence, and the weekly `stranger cadence` job fails when the
last run is past 28 days.

What a run is:

1. Clone the repository fresh.
2. Follow the README and nothing else: build, test, and run the proofs.
   The README must name the build and test commands (with any feature a test target needs), the
   bare-metal build with `rustup target add`, the Kani install before the first `cargo kani`, how
   long the proofs take and how to run one harness, what a passing run prints that looks alarming,
   how to run and revert one falsification patch, and how to check the minimum Rust version.
   Each one it lacks is a finding.
3. Note every place the README lied, omitted, or assumed. Those are findings against the README,
   not against the stranger.
4. Record the date on the line below.

Last run: 2026-12-03

Result of that run, against `9477312`: the stranger passed 20 unit tests and 17 documentation
tests, built the crate for the three bare-metal targets, proved all four Kani harnesses in 82
seconds at about 1.6 gigabytes of peak memory, turned each harness red with its falsification patch
and reverted it, checked the minimum Rust version, fuzzed the decoder for a minute without a crash,
and ran a program of its own against the public interface and the rustdoc. Every promise it tested
held. The bare-metal targets, Rust 1.88, Kani and cargo-fuzz were already installed, so the run did
not show whether the install steps work. It linked no note into a program, so it did not check the
linker advice, the big-endian refusal or the `readelf` remark.

It found five gaps in the README, which the change that recorded the run fixed: no proof time or
memory, an alarming warning not named, a fuzz command that failed on a fresh clone for want of a
corpus directory, two panics not stated, and no pointer to the values of `OWNER` and
`NOTE_SECTION`. The same change made the first example compile when copied, a gap the stranger did
not report.
