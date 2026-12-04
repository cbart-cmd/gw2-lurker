//! Instants shared by the core, the API and the addon.
//!
//! One instant type, [`jiff::Timestamp`], always in UTC and with nanosecond precision. It
//! compares, orders and serializes (RFC 3339) the same way everywhere; the machine's timezone is
//! applied only when drawing, in `addon::clock`.

pub use jiff::{SignedDuration, Timestamp};
