//! Checks GitHub Releases for a newer Verso and installs it in place.
//!
//! Uses the system `curl`, `hdiutil`, `ditto` and `codesign`, so no HTTP stack is bundled.
//! An update is installed only if its SHA-256 matches the published checksum and the
//! copied app passes `codesign --verify`.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

const LATEST: &str = "https://api.github.com/repos/Ben8t/verso/releases/latest";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    dmg: String,
    checksum: String,
}

/// `Some` when the latest release is newer than this build and ships a disk image for this Mac.
pub fn check() -> Result<Option<Release>, String> {
    let body = run(Command::new("curl").args([
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--max-time",
        "20",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: Verso-updater",
        LATEST,
    ]))?;
    let json: serde_json::Value =
        serde_json::from_slice(&body).map_err(|e| format!("Unreadable release feed: {e}"))?;
    Ok(release_from(&json, std::env::consts::ARCH))
}

fn release_from(json: &serde_json::Value, arch: &str) -> Option<Release> {
    if json["draft"].as_bool() == Some(true) || json["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let version = json["tag_name"].as_str()?.trim_start_matches('v').to_string();
    if !newer(&version, CURRENT) {
        return None;
    }
    // Release disk images are named by `uname -m`, which says arm64 where Rust says aarch64.
    let arch = if arch == "aarch64" { "arm64" } else { arch };
    let name = format!("Verso-{version}-{arch}.dmg");
    let url = |file: &str| {
        json["assets"].as_array()?.iter().find_map(|a| {
            (a["name"].as_str() == Some(file))
                .then(|| a["browser_download_url"].as_str().map(str::to_string))
                .flatten()
        })
    };
    Some(Release {
        dmg: url(&name)?,
        checksum: url(&format!("{name}.sha256"))?,
        version,
    })
}

/// Numeric dotted comparison: 0.10.0 is newer than 0.9.9.
fn newer(candidate: &str, current: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> {
        v.split(['.', '-'])
            .map_while(|p| p.parse().ok())
            .collect()
    };
    let (a, b) = (parts(candidate), parts(current));
    !a.is_empty() && a > b
}

/// The `.app` bundle this binary runs from, if it runs from one.
pub fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let bundle = exe.parent()?.parent()?.parent()?;
    (bundle.extension()? == "app").then(|| bundle.to_path_buf())
}

/// Download, verify and swap the new app into place. Returns the bundle to relaunch.
pub fn install(release: &Release) -> Result<PathBuf, String> {
    let target = bundle().ok_or("Updates install only into a built Verso.app.")?;
    let work = std::env::temp_dir().join(format!("verso-update-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = install_in(release, &target, &work);
    let _ = std::fs::remove_dir_all(&work);
    result.map(|_| target)
}

fn install_in(release: &Release, target: &Path, work: &Path) -> Result<(), String> {
    let dmg = work.join("Verso.dmg");
    download(&release.dmg, &dmg)?;
    let expected = String::from_utf8(download_bytes(&release.checksum)?)
        .ok()
        .and_then(|s| s.split_whitespace().next().map(str::to_lowercase))
        .ok_or("The release checksum is unreadable.")?;
    let actual = format!(
        "{:x}",
        Sha256::digest(std::fs::read(&dmg).map_err(|e| e.to_string())?)
    );
    if actual != expected {
        return Err("The downloaded update did not match its checksum.".into());
    }
    let mount = work.join("mount");
    run(Command::new("hdiutil").args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"])
        .arg(&mount)
        .arg(&dmg))?;
    let staged = target.with_file_name(".Verso-update.app");
    let copied = (|| {
        let _ = std::fs::remove_dir_all(&staged);
        run(Command::new("ditto").arg(mount.join("Verso.app")).arg(&staged))?;
        run(Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(&staged))
    })();
    let _ = run(Command::new("hdiutil").args(["detach", "-quiet"]).arg(&mount));
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&staged);
        return Err(e);
    }
    // Swap: keep the old bundle until the new one is in place.
    let previous = target.with_file_name(".Verso-previous.app");
    let _ = std::fs::remove_dir_all(&previous);
    std::fs::rename(target, &previous).map_err(|e| format!("Could not replace Verso: {e}"))?;
    if let Err(e) = std::fs::rename(&staged, target) {
        let _ = std::fs::rename(&previous, target);
        return Err(format!("Could not replace Verso: {e}"));
    }
    let _ = std::fs::remove_dir_all(&previous);
    Ok(())
}

fn download(url: &str, to: &Path) -> Result<(), String> {
    run(Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location", "--max-time", "600", "-o"])
        .arg(to)
        .arg(url))
    .map(|_| ())
}

fn download_bytes(url: &str) -> Result<Vec<u8>, String> {
    run(Command::new("curl").args([
        "--fail", "--silent", "--show-error", "--location", "--max-time", "30", url,
    ]))
}

fn run(command: &mut Command) -> Result<Vec<u8>, String> {
    let output = command.output().map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        let error = String::from_utf8_lossy(&output.stderr);
        Err(error.trim().lines().last().unwrap_or("Update step failed").to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert!(newer("0.3.6", "0.3.5"));
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0", "0.99.1"));
        assert!(!newer("0.3.5", "0.3.5"));
        assert!(!newer("0.3.4", "0.3.5"));
        assert!(!newer("garbage", "0.3.5"));
    }

    #[test]
    fn release_needs_a_newer_tag_and_this_macs_disk_image_with_checksum() {
        let feed = |tag: &str, names: &[&str]| {
            serde_json::json!({
                "tag_name": tag,
                "assets": names.iter().map(|n| serde_json::json!({"name": n, "browser_download_url": format!("https://example.test/{n}")})).collect::<Vec<_>>()
            })
        };
        let both = ["Verso-99.0.0-arm64.dmg", "Verso-99.0.0-arm64.dmg.sha256"];
        let release = release_from(&feed("v99.0.0", &both), "aarch64").unwrap();
        assert_eq!(release.version, "99.0.0");
        assert!(release.dmg.ends_with("arm64.dmg"));
        assert!(release_from(&feed("v99.0.0", &both), "x86_64").is_none());
        assert!(release_from(&feed("v99.0.0", &both[..1]), "aarch64").is_none());
        assert!(release_from(&feed(&format!("v{CURRENT}"), &both), "aarch64").is_none());
    }
}
