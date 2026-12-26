//! Headless transfer session: Hello handshake + single-file transfer over TCP.

use crate::discovery::Connection;
use crate::errors::{TankError, TankResult};
use crate::part::part_path;
use crate::transfer::{compute_resume_state, resume_offset_from_part, PartWriter};
use crate::trust::PinStore;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tankdrop_proto::manifest::ChunkMeta;
use tankdrop_proto::wire::Hello;

const CHUNK_SIZE: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SessionMsg {
    Hello(Hello),
    HelloAck {
        accepted: bool,
        reason: Option<String>,
    },
    FileRequest {
        path: String,
        resume_offset: u64,
    },
    FileMeta {
        size: u64,
        sha256: String,
        chunks: Vec<ChunkMeta>,
    },
    Chunk {
        index: u64,
        offset: u64,
        data: Vec<u8>,
        sha256: String,
    },
    ChunkAck {
        index: u64,
    },
    Done {
        sha256: String,
    },
    Error {
        message: String,
    },
}

fn send_msg(conn: &mut dyn Connection, msg: &SessionMsg) -> TankResult<()> {
    let json = serde_json::to_string(msg)
        .map_err(|e| TankError::Io(std::io::Error::other(e.to_string())))?;
    let bytes = json.as_bytes();
    conn.write_all(&(bytes.len() as u32).to_be_bytes())?;
    conn.write_all(bytes)?;
    conn.flush()?;
    Ok(())
}

fn recv_msg(conn: &mut dyn Connection) -> TankResult<SessionMsg> {
    let mut len_buf = [0u8; 4];
    conn.read_exact(&mut len_buf)?;
    let len = u32::from_be_bytes(len_buf) as usize;
    let mut buf = vec![0u8; len];
    conn.read_exact(&mut buf)?;
    serde_json::from_slice(&buf).map_err(|e| {
        TankError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            e.to_string(),
        ))
    })
}

/// Server side: accept a connection, handshake, send file.
pub fn serve_file(
    conn: &mut dyn Connection,
    file_path: &Path,
    peer_id: &str,
    cert_fingerprint: &str,
    pin_store: &PinStore,
    network_scope: &str,
) -> TankResult<()> {
    let msg = recv_msg(conn)?;
    let hello = match msg {
        SessionMsg::Hello(h) => h,
        _ => {
            return Err(TankError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "expected Hello",
            )))
        }
    };

    pin_store
        .verify(peer_id, network_scope, &hello.cert_fingerprint)
        .map_err(|_| TankError::CertFingerprintMismatch)?;

    send_msg(
        conn,
        &SessionMsg::HelloAck {
            accepted: true,
            reason: None,
        },
    )?;

    let (path, resume_offset) = match recv_msg(conn)? {
        SessionMsg::FileRequest {
            path,
            resume_offset,
        } => (path, resume_offset),
        _ => {
            return Err(TankError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "expected FileRequest",
            )))
        }
    };

    let data = std::fs::read(file_path)?;
    let size = data.len() as u64;

    let mut chunks = Vec::new();
    let mut offset = 0u64;
    let mut index = 0u64;
    while offset < size {
        let len = CHUNK_SIZE.min((size - offset) as usize);
        let chunk_data = &data[offset as usize..(offset as usize + len)];
        let mut hasher = sha2::Sha256::new();
        use sha2::Digest;
        hasher.update(chunk_data);
        let sha = hex::encode(hasher.finalize());
        chunks.push(ChunkMeta {
            index,
            offset,
            length: len as u64,
            sha256: sha,
        });
        offset += len as u64;
        index += 1;
    }

    let mut file_hasher = sha2::Sha256::new();
    use sha2::Digest;
    file_hasher.update(&data);
    let file_sha = hex::encode(file_hasher.finalize());

    send_msg(
        conn,
        &SessionMsg::FileMeta {
            size,
            sha256: file_sha.clone(),
            chunks: chunks.clone(),
        },
    )?;

    let start_index = if resume_offset > 0 {
        chunks
            .iter()
            .position(|c| c.offset >= resume_offset)
            .unwrap_or(0)
    } else {
        0
    };

    for chunk in &chunks[start_index..] {
        let chunk_data =
            &data[chunk.offset as usize..(chunk.offset as usize + chunk.length as usize)];
        send_msg(
            conn,
            &SessionMsg::Chunk {
                index: chunk.index,
                offset: chunk.offset,
                data: chunk_data.to_vec(),
                sha256: chunk.sha256.clone(),
            },
        )?;
        match recv_msg(conn)? {
            SessionMsg::ChunkAck { index: ack_idx } if ack_idx == chunk.index => {}
            _ => {
                return Err(TankError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "expected ChunkAck",
                )))
            }
        }
    }

    send_msg(conn, &SessionMsg::Done { sha256: file_sha })?;
    let _ = path;
    let _ = cert_fingerprint;
    Ok(())
}

/// Client side: connect, handshake, receive file with resume.
pub fn fetch_file(
    conn: &mut dyn Connection,
    output_path: &Path,
    session_id: &str,
    hello: Hello,
    pin_store: &PinStore,
    peer_id: &str,
    network_scope: &str,
) -> TankResult<()> {
    send_msg(conn, &SessionMsg::Hello(hello))?;

    match recv_msg(conn)? {
        SessionMsg::HelloAck { accepted: true, .. } => {}
        SessionMsg::HelloAck {
            accepted: false,
            reason,
        } => {
            return Err(TankError::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                reason.unwrap_or_default(),
            )));
        }
        _ => {
            return Err(TankError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "expected HelloAck",
            )))
        }
    };

    let part = part_path(output_path, session_id);
    let resume_offset = resume_offset_from_part(&part);

    send_msg(
        conn,
        &SessionMsg::FileRequest {
            path: output_path.to_string_lossy().to_string(),
            resume_offset,
        },
    )?;

    let (size, file_sha, chunks) = match recv_msg(conn)? {
        SessionMsg::FileMeta {
            size,
            sha256,
            chunks,
        } => (size, sha256, chunks),
        _ => {
            return Err(TankError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "expected FileMeta",
            )))
        }
    };

    let mut verified: Vec<u64> = Vec::new();
    if part.exists() {
        let mut writer_check = PartWriter::open(output_path, session_id)?;
        for chunk in &chunks {
            let data = writer_check
                .read_range(chunk.offset, chunk.length as usize)
                .ok();
            if let Some(d) = data {
                if PartWriter::verify_chunk(&d, &chunk.sha256) {
                    verified.push(chunk.index);
                }
            }
        }
    }
    let _resume = compute_resume_state(&chunks, &verified);

    let mut writer = PartWriter::open(output_path, session_id)?;
    loop {
        match recv_msg(conn)? {
            SessionMsg::Chunk {
                index,
                offset,
                data,
                sha256,
            } => {
                if !PartWriter::verify_chunk(&data, &sha256) {
                    let _ = writer.abort();
                    return Err(TankError::ShaMismatch);
                }
                writer.write_chunk(offset, &data)?;
                send_msg(conn, &SessionMsg::ChunkAck { index })?;
            }
            SessionMsg::Done { sha256 } => {
                if sha256 != file_sha {
                    let _ = writer.abort();
                    return Err(TankError::ShaMismatch);
                }
                writer.commit()?;
                break;
            }
            SessionMsg::Error { message } => {
                let _ = writer.abort();
                return Err(TankError::Io(std::io::Error::other(message)));
            }
            _ => {}
        }
    }

    if !crate::transfer::verify_file_sha256(output_path, &file_sha).unwrap_or(false) {
        return Err(TankError::ShaMismatch);
    }

    let _ = (peer_id, network_scope, pin_store, size);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trust::PinStore;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn hello_handshake_and_file_transfer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let data = b"Hello TankDrop transfer test!".to_vec();
        let tmp = std::env::temp_dir().join("tankdrop-sess-test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let src = tmp.join("src.bin");
        let dst = tmp.join("dst.bin");
        std::fs::write(&src, &data).unwrap();

        let mut pin_store_server = PinStore::new();
        pin_store_server.pin(crate::trust::PinRecord {
            peer_id: "peer-client".into(),
            cert_fingerprint: "client-fp".into(),
            network_scope: "localhost".into(),
        });

        let src_clone = src.clone();
        let ps = pin_store_server.clone();
        let server_handle = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            serve_file(
                &mut conn,
                &src_clone,
                "peer-client",
                "server-fp",
                &ps,
                "localhost",
            )
            .unwrap();
        });

        let mut pin_store_client = PinStore::new();
        pin_store_client.pin(crate::trust::PinRecord {
            peer_id: "peer-server".into(),
            cert_fingerprint: "server-fp".into(),
            network_scope: "localhost".into(),
        });

        let stream = std::net::TcpStream::connect(addr).unwrap();
        let mut conn = stream;
        let hello = Hello {
            protocol_version: 1,
            cert_fingerprint: "client-fp".into(),
            device_name: "test-client".into(),
            supports_clipboard: false,
        };
        fetch_file(
            &mut conn,
            &dst,
            "sess-test",
            hello,
            &pin_store_client,
            "peer-server",
            "localhost",
        )
        .unwrap();

        server_handle.join().unwrap();
        assert_eq!(std::fs::read(&dst).unwrap(), data);
    }

    #[test]
    fn resume_from_partial_part_over_localhost() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let data = (0..10000u32).map(|i| (i % 256) as u8).collect::<Vec<u8>>();
        let tmp = std::env::temp_dir().join("tankdrop-resume-localhost");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let src = tmp.join("src.bin");
        let dst = tmp.join("dst.bin");
        std::fs::write(&src, &data).unwrap();

        let mut pin_store_server = PinStore::new();
        pin_store_server.pin(crate::trust::PinRecord {
            peer_id: "peer-client".into(),
            cert_fingerprint: "client-fp".into(),
            network_scope: "localhost".into(),
        });

        // Pre-write partial .part (first 2 chunks = 8192 bytes) to simulate disconnect
        {
            let mut w = PartWriter::open(&dst, "sess-resume").unwrap();
            w.write_chunk(0, &data[..4096]).unwrap();
            w.write_chunk(4096, &data[4096..8192]).unwrap();
        }
        let part = part_path(&dst, "sess-resume");
        assert!(part.exists());

        let src_clone = src.clone();
        let ps = pin_store_server.clone();
        let server_handle = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            serve_file(
                &mut conn,
                &src_clone,
                "peer-client",
                "server-fp",
                &ps,
                "localhost",
            )
            .unwrap();
        });

        let mut pin_store_client = PinStore::new();
        pin_store_client.pin(crate::trust::PinRecord {
            peer_id: "peer-server".into(),
            cert_fingerprint: "server-fp".into(),
            network_scope: "localhost".into(),
        });

        let stream = std::net::TcpStream::connect(addr).unwrap();
        let mut conn = stream;
        let hello = Hello {
            protocol_version: 1,
            cert_fingerprint: "client-fp".into(),
            device_name: "test-client".into(),
            supports_clipboard: false,
        };
        fetch_file(
            &mut conn,
            &dst,
            "sess-resume",
            hello,
            &pin_store_client,
            "peer-server",
            "localhost",
        )
        .unwrap();

        server_handle.join().unwrap();
        assert_eq!(std::fs::read(&dst).unwrap(), data);
    }
}
