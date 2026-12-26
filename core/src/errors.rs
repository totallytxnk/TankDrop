//! TankDrop error types.

#[derive(Debug)]
pub enum TankError {
    DiscoveryTimeout,
    InterfaceFlip,
    CertFingerprintMismatch,
    TrustScopeMismatch,
    Io(std::io::Error),
    ShaMismatch,
    ChunkOutOfOrder,
    QrTokenInvalid,
    QrTokenExpired,
    QrTokenAlreadyUsed,
    Cancelled,
    AndroidBackgroundKilled,
}

impl std::fmt::Display for TankError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TankError::DiscoveryTimeout => write!(f, "discovery timeout"),
            TankError::InterfaceFlip => write!(f, "network interface flip detected"),
            TankError::CertFingerprintMismatch => write!(f, "certificate fingerprint mismatch"),
            TankError::TrustScopeMismatch => {
                write!(f, "trust scope mismatch (ssid/bssid/interface)")
            }
            TankError::Io(e) => write!(f, "io error: {e}"),
            TankError::ShaMismatch => write!(f, "sha-256 verification mismatch"),
            TankError::ChunkOutOfOrder => write!(f, "chunk received out of order"),
            TankError::QrTokenInvalid => write!(f, "qr token invalid"),
            TankError::QrTokenExpired => write!(f, "qr token expired"),
            TankError::QrTokenAlreadyUsed => write!(f, "qr token already used (single-use)"),
            TankError::Cancelled => write!(f, "transfer cancelled"),
            TankError::AndroidBackgroundKilled => write!(f, "android background kill detected"),
        }
    }
}

impl std::error::Error for TankError {}

impl From<std::io::Error> for TankError {
    fn from(e: std::io::Error) -> Self {
        TankError::Io(e)
    }
}

pub type TankResult<T> = Result<T, TankError>;
