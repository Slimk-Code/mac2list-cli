use super::{Scan, StepError};

pub fn run(scan: &mut Scan) -> Result<String, StepError> {
    scan.portal
        .handshake()
        .map_err(|reason| StepError::new("handshake", reason))?;
    Ok("[OK] Handshake OK — token received.".to_string())
}
