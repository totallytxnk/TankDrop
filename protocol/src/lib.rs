//! Wire / manifest schema types.
//!
//! serde-based schema shared by `tankdrop-core` and both shells.

pub mod framing;
pub mod manifest;
pub mod wire;

#[cfg(test)]
mod tests {
    #[test]
    fn proto_smoke() {
        // smoke test: crate compiles
    }
}
