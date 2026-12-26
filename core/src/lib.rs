//! tankdrop-core — shared Rust transfer engine.
//!
//! Discovery, TLS framing, manifest negotiation, chunked resume, SHA-256
//! verification, atomic rename, and scoped trust store.

pub mod discovery;
pub mod errors;
pub mod fallback;
pub mod part;
pub mod qrtoken;
pub mod session;
pub mod transfer;
pub mod trust;

#[cfg(test)]
mod tests {
    #[test]
    fn core_smoke() {
        // smoke test: crate compiles
    }
}
