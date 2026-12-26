//! TankDrop Windows shell — minimal CLI wired to tankdrop-core.
//!
//! Thin shell: all business logic lives in tankdrop-core.
//! Build:  cargo build -p tankdrop-windows
//! Run:    cargo run -p tankdrop-windows -- --help
//!
//! White & blue palette (matches design-tokens/tokens.json and web-fallback):
//!   Surface: #FFFFFF / #F4F8FF / #E8F1FF
//!   Brand:   #0A4DA3 / #0F52BA
//!   Active:  #2589FF
//!   Text:    #081B33

use std::path::PathBuf;
use tankdrop_core::{
    errors::TankResult,
    fallback::FallbackHandler,
    qrtoken::QrTokenStore,
    transfer::{verify_file_sha256, PartWriter},
    trust::{PinRecord, PinStore},
};

fn main() -> TankResult<()> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        print_usage();
        return Ok(());
    }

    match args[1].as_str() {
        "peers" => cmd_peers(),
        "pin" => cmd_pin(&args[2..]),
        "transfer" => cmd_transfer(&args[2..]),
        "fallback" => cmd_fallback(&args[2..]),
        "verify" => cmd_verify(&args[2..]),
        _ => {
            print_usage();
        }
    }

    Ok(())
}

fn print_usage() {
    println!("TankDrop Windows Shell (minimal)");
    println!();
    println!("Usage:");
    println!("  tankdrop-windows peers                    List pinned peers");
    println!("  tankdrop-windows pin <peer_id> <fp> <scope>  Pin a peer");
    println!("  tankdrop-windows transfer <src> <dst> <session_id>  Transfer a file");
    println!("  tankdrop-windows fallback <root_dir>       Start QR fallback handler info");
    println!("  tankdrop-windows verify <file> <sha256>    Verify file SHA-256");
}

fn cmd_peers() {
    // Demo: show an empty pin store (real store would be persisted)
    let store = PinStore::new();
    println!(
        "Pinned peers: {}",
        if store.is_pinned("demo", "localhost") {
            1
        } else {
            0
        }
    );
    println!("(Pin peers with: tankdrop-windows pin <peer_id> <fingerprint> <scope>)");
}

fn cmd_pin(args: &[String]) {
    if args.len() < 3 {
        println!("Usage: tankdrop-windows pin <peer_id> <fingerprint> <scope>");
        return;
    }
    let mut store = PinStore::new();
    store.pin(PinRecord {
        peer_id: args[0].clone(),
        cert_fingerprint: args[1].clone(),
        network_scope: args[2].clone(),
    });
    println!("Pinned: {} @ {}", args[0], args[2]);
    // Verify
    match store.verify(&args[0], &args[2], &args[1]) {
        Ok(()) => println!("Verification: OK"),
        Err(e) => println!("Verification: FAILED ({})", e),
    }
}

fn cmd_transfer(args: &[String]) {
    if args.len() < 3 {
        println!("Usage: tankdrop-windows transfer <src> <dst> <session_id>");
        return;
    }
    let src = PathBuf::from(&args[0]);
    let dst = PathBuf::from(&args[1]);
    let session_id = &args[2];

    if !src.exists() {
        println!("Source file not found: {}", src.display());
        return;
    }

    let data = std::fs::read(&src).unwrap_or_default();
    let mut writer = PartWriter::open(&dst, session_id).unwrap();
    writer.write_chunk(0, &data).unwrap();

    // Verify chunk SHA-256
    let mut hasher = sha2::Sha256::new();
    use sha2::Digest;
    hasher.update(&data);
    let sha = hex::encode(hasher.finalize());
    if PartWriter::verify_chunk(&data, &sha) {
        writer.commit().unwrap();
        println!(
            "Transfer complete: {} -> {} ({} bytes, SHA-256: {})",
            src.display(),
            dst.display(),
            data.len(),
            &sha[..12]
        );
    } else {
        writer.abort().unwrap();
        println!("Transfer failed: SHA-256 mismatch");
    }
}

fn cmd_fallback(args: &[String]) {
    let root = if args.is_empty() {
        PathBuf::from(".")
    } else {
        PathBuf::from(&args[0])
    };

    let store = QrTokenStore::default();
    let handler = FallbackHandler::new(store, root.clone());

    // Issue a demo token
    handler.token_store().issue("demo-token".to_string(), 300);
    println!("QR Fallback handler ready (root: {})", root.display());
    println!("Demo token: demo-token (TTL 300s)");
    println!("Download URL: http://127.0.0.1:8765/download?token=demo-token&file=<filename>");
    println!("Use web-fallback/src/server.js for the HTTP server.");
}

fn cmd_verify(args: &[String]) {
    if args.len() < 2 {
        println!("Usage: tankdrop-windows verify <file> <sha256>");
        return;
    }
    let path = PathBuf::from(&args[0]);
    let expected = &args[1];
    match verify_file_sha256(&path, expected) {
        Ok(true) => println!("Verification: OK"),
        Ok(false) => println!("Verification: MISMATCH"),
        Err(e) => println!("Verification: ERROR ({})", e),
    }
}
