//! TankDrop Windows shell entry point (stub).
//!
//! Thin shell wiring to `tankdrop-core`. UI tech TBD (WinUI 3 / WinForms /
//! WPF / webview). Decision required before Phase 1 implementation.

use tankdrop_core::{errors::TankResult, trust::TrustStore};

fn main() -> TankResult<()> {
    let _store = TrustStore::new();
    println!("TankDrop Windows shell skeleton");
    Ok(())
}
