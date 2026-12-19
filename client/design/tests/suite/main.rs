//! The crate's integration tests as one binary: a module for each subject, the helpers beside them.
#![expect(clippy::panic, reason = "a test crate: a helper that cannot read its table fails the test")]

mod call;
mod looks;
mod palette;
mod reference;
mod tokens;
