//! The parts of the `reef` program that are more than a thin command: serving a tank and
//! migrating one. They live in a library so that the tests in `tests/` can reach them.

pub mod experiment;
pub mod migrate;
pub mod serve;
