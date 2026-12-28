use anyhow::{anyhow, Context, Result};
use dp_common::models::CoreKind;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

fn binary_name(core: CoreKind) -> &'static str {
    match core {
        CoreKind::Xray => "xray",
        CoreKind::Wireguard => "wg",
        CoreKind::SudokuV1 | CoreKind::SudokuV2 => "sudoku-node",
    }
}

/// CORE-03: Download core binary, verify SHA-256 checksum, keep `.prev` for rollback.
pub async fn install_verified_binary(
    cores_dir: &Path,
    core: CoreKind,
    url: &str,
    expected_sha256: &str,
) -> Result<()> {
    fs::create_dir_all(cores_dir)?;
    let bytes = reqwest::get(url)
        .await
        .context("download core binary")?
        .error_for_status()?
        .bytes()
        .await?;

    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected_sha256.trim()) {
        return Err(anyhow!(
            "SHA256 mismatch: expected {}, got {}",
            expected_sha256,
            actual
        ));
    }

    let target = cores_dir.join(binary_name(core));
    let tmp = cores_dir.join(format!("{}.tmp", binary_name(core)));
    let prev = cores_dir.join(format!("{}.prev", binary_name(core)));

    fs::write(&tmp, &bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))?;
    }
    if target.exists() {
        let _ = fs::copy(&target, &prev);
    }
    fs::rename(&tmp, &target)?;
    Ok(())
}

/// CORE-03: Rollback core binary to `.prev`.
pub fn rollback_binary(cores_dir: &Path, core: CoreKind) -> Result<()> {
    let target = cores_dir.join(binary_name(core));
    let prev = cores_dir.join(format!("{}.prev", binary_name(core)));
    if !prev.exists() {
        return Err(anyhow!("no previous version available for rollback"));
    }
    fs::rename(&prev, &target)?;
    Ok(())
}
