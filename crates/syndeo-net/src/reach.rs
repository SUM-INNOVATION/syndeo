//! Whether an address is on the public internet.
//!
//! The classifier lives in `syndeo-reach`, so the browser runtime can use
//! the same reviewed code without linking the network process. It is
//! re-exported here unchanged.

pub use syndeo_reach::*;
