use std::env;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use minisign::{SecretKeyBox, SignatureBox};

fn decode_secret_key_text(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("TAURI_SIGNING_PRIVATE_KEY 为空".into());
    }
    if trimmed.starts_with("untrusted comment:") {
        return Ok(trimmed.to_string());
    }
    let cleaned: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    let decoded = BASE64
        .decode(cleaned)
        .map_err(|e| format!("私钥 Base64 解码失败: {e}"))?;
    String::from_utf8(decoded).map_err(|e| format!("私钥 UTF-8 解码失败: {e}"))
}

fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 生成与旧版 Tauri updater 完全兼容的单行 Base64 编码 minisign 签名。
pub fn sign_bytes_to_tauri_sig(
    data: &[u8],
    secret_key_raw: &str,
    password: Option<&str>,
    file_name: &str,
    timestamp_secs: u64,
) -> Result<String, String> {
    let secret_key_text = decode_secret_key_text(secret_key_raw)?;
    let sk_box = SecretKeyBox::from_string(&secret_key_text)
        .map_err(|e| format!("解析 minisign 私钥失败: {e}"))?;
    let password_opt = password.filter(|p| !p.is_empty()).map(str::to_string);
    let sk = match password_opt {
        Some(pw) => sk_box
            .into_secret_key(Some(pw))
            .map_err(|e| format!("解密 minisign 私钥失败: {e}"))?,
        None => {
            let unenc_box = SecretKeyBox::from_string(&secret_key_text)
                .map_err(|e| format!("解析 minisign 私钥失败: {e}"))?;
            unenc_box
                .into_unencrypted_secret_key()
                .or_else(|_| sk_box.into_secret_key(Some(String::new())))
                .map_err(|e| format!("解密 minisign 私钥失败: {e}"))?
        }
    };

    let trusted_comment = format!("timestamp:{timestamp_secs}\tfile:{file_name}");
    let untrusted_comment = "signature from miniserve-gui release key";
    let sig_box: SignatureBox = minisign::sign(
        None,
        &sk,
        Cursor::new(data),
        Some(&trusted_comment),
        Some(untrusted_comment),
    )
    .map_err(|e| format!("签名失败: {e}"))?;

    Ok(BASE64.encode(sig_box.to_string().as_bytes()))
}

fn cmd_sign(file_path: &Path) -> Result<(), String> {
    let raw_key = env::var("TAURI_SIGNING_PRIVATE_KEY")
        .map_err(|_| "缺少环境变量 TAURI_SIGNING_PRIVATE_KEY".to_string())?;
    let password = env::var("TAURI_SIGNING_PRIVATE_KEY_PASSWORD").ok();

    let data = fs::read(file_path)
        .map_err(|e| format!("读取待签名文件失败 ({}): {e}", file_path.display()))?;
    let file_name = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "无效的文件名".to_string())?;

    let sig_b64 = sign_bytes_to_tauri_sig(
        &data,
        &raw_key,
        password.as_deref(),
        file_name,
        unix_timestamp_secs(),
    )?;

    let mut sig_path = file_path.as_os_str().to_os_string();
    sig_path.push(".sig");
    fs::write(&sig_path, &sig_b64).map_err(|e| format!("写入签名文件失败: {e}"))?;

    println!(
        "Signed {} -> {}.sig",
        file_path.display(),
        file_path.display()
    );
    Ok(())
}

/// 将 Unix 秒级时间戳转换为 UTC `YYYY-MM-DD`（Howard Hinnant civil_from_days 算法）。
pub fn utc_date_from_unix(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

/// 更新根 Cargo.toml 中 `[workspace.package]` 下的 `version = "..."`。
pub fn sync_version_in_cargo_toml(content: &str, version: &str) -> Result<String, String> {
    let mut in_workspace_package = false;
    let mut replaced = false;
    let mut out = String::with_capacity(content.len() + 16);

    for segment in content.split_inclusive('\n') {
        let (line, ending) = if let Some(stripped) = segment.strip_suffix("\r\n") {
            (stripped, "\r\n")
        } else if let Some(stripped) = segment.strip_suffix('\n') {
            (stripped, "\n")
        } else {
            (segment, "")
        };

        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_workspace_package = trimmed == "[workspace.package]";
        } else if in_workspace_package && !replaced && trimmed.starts_with("version = \"") {
            out.push_str(&format!("version = \"{version}\""));
            out.push_str(ending);
            replaced = true;
            continue;
        }

        out.push_str(line);
        out.push_str(ending);
    }

    if !replaced {
        return Err("未在 Cargo.toml 的 [workspace.package] 中找到 version 字段".into());
    }
    Ok(out)
}

/// 更新 AppStream metainfo.xml 中 `<release version="..." date="..."/>`。
pub fn sync_version_in_metainfo(
    content: &str,
    version: &str,
    date: &str,
) -> Result<String, String> {
    let marker = "<release version=\"";
    let start = content
        .find(marker)
        .ok_or_else(|| "未在 metainfo.xml 中找到 <release version=...>".to_string())?;
    let end_rel = content[start..]
        .find("/>")
        .ok_or_else(|| "metainfo.xml 中的 <release> 标签未闭合".to_string())?;
    let end = start + end_rel + 2;
    let replacement = format!("<release version=\"{version}\" date=\"{date}\"/>");
    let mut out = String::with_capacity(content.len() + 16);
    out.push_str(&content[..start]);
    out.push_str(&replacement);
    out.push_str(&content[end..]);
    Ok(out)
}

fn cmd_sync_version(raw_version: &str) -> Result<(), String> {
    let version = raw_version.trim().trim_start_matches('v');
    if version.is_empty() {
        return Err("版本号不能为空".into());
    }
    let today = utc_date_from_unix(unix_timestamp_secs());

    let cargo_path = Path::new("Cargo.toml");
    let cargo_raw =
        fs::read_to_string(cargo_path).map_err(|e| format!("读取 Cargo.toml 失败: {e}"))?;
    let cargo_next = sync_version_in_cargo_toml(&cargo_raw, version)?;
    fs::write(cargo_path, cargo_next).map_err(|e| format!("写入 Cargo.toml 失败: {e}"))?;

    let meta_path = Path::new("packaging/linux/com.kim.miniserve-gui.metainfo.xml");
    if meta_path.exists() {
        let meta_raw =
            fs::read_to_string(meta_path).map_err(|e| format!("读取 metainfo.xml 失败: {e}"))?;
        let meta_next = sync_version_in_metainfo(&meta_raw, version, &today)?;
        fs::write(meta_path, meta_next).map_err(|e| format!("写入 metainfo.xml 失败: {e}"))?;
    }

    println!("Synced version to {version} (date: {today})");
    Ok(())
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  release-tool sign <file_path>");
    eprintln!("  release-tool sync-version <version>");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let result = match args.get(1).map(String::as_str) {
        Some("sign") => match args.get(2) {
            Some(path) => cmd_sign(Path::new(path)),
            None => {
                print_usage();
                Err("缺少待签名文件路径".into())
            }
        },
        Some("sync-version") => match args.get(2) {
            Some(ver) => cmd_sync_version(ver),
            None => {
                print_usage();
                Err("缺少版本号参数".into())
            }
        },
        Some("-h") | Some("--help") | None => {
            print_usage();
            return;
        }
        Some(other) => {
            print_usage();
            Err(format!("未知子命令: {other}"))
        }
    };

    if let Err(err) = result {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use minisign::{KeyAlgorithm, KeyPair};

    #[test]
    fn test_sign_and_verify_unencrypted_ed25519_tauri_compat() {
        let kp = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        let sk_b64 = BASE64.encode(kp.sk.to_box(None).unwrap().to_string().as_bytes());
        let pk_b64 = BASE64.encode(kp.pk.to_box().unwrap().to_string().as_bytes());

        let payload = b"miniserve-gui test release payload";
        let sig_b64 = sign_bytes_to_tauri_sig(
            payload,
            &sk_b64,
            None,
            "miniserve-gui_v0.9.0_portable_x64.zip",
            1_791_002_018,
        )
        .unwrap();

        // 与旧版 v0.8.2 完全相同的验签实现
        miniserve_core::updater::verify_signature(payload, &sig_b64, &pk_b64).unwrap();

        // 篡改 1 字节必须验签失败
        let mut tampered = payload.to_vec();
        tampered[0] ^= 0x01;
        assert!(miniserve_core::updater::verify_signature(&tampered, &sig_b64, &pk_b64).is_err());
    }

    #[test]
    fn test_sign_and_verify_encrypted_ed25519_tauri_compat() {
        let password = "test-strong-password";
        let kp =
            KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, Some(password.to_string()))
                .unwrap();
        let sk_raw = kp.sk.to_box(None).unwrap().to_string();
        let pk_b64 = BASE64.encode(kp.pk.to_box().unwrap().to_string().as_bytes());

        let payload = b"encrypted key signature payload";
        let sig_b64 = sign_bytes_to_tauri_sig(
            payload,
            &sk_raw,
            Some(password),
            "miniserve-gui_0.9.0_x64-setup.exe",
            1_791_002_018,
        )
        .unwrap();

        miniserve_core::updater::verify_signature(payload, &sig_b64, &pk_b64).unwrap();

        // 错误密码必须失败
        assert!(sign_bytes_to_tauri_sig(payload, &sk_raw, Some("wrong"), "test.exe", 0).is_err());
    }

    #[test]
    fn test_sign_and_verify_empty_password_encrypted_ed25519() {
        let kp = KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, Some(String::new()))
            .unwrap();
        let sk_raw = kp.sk.to_box(None).unwrap().to_string();
        let pk_b64 = BASE64.encode(kp.pk.to_box().unwrap().to_string().as_bytes());
        let payload = b"empty password encrypted key signature payload";

        let sig_none = sign_bytes_to_tauri_sig(
            payload,
            &sk_raw,
            None,
            "miniserve-gui_0.9.0_x64-setup.exe",
            1_791_002_018,
        )
        .unwrap();
        miniserve_core::updater::verify_signature(payload, &sig_none, &pk_b64).unwrap();

        let sig_empty = sign_bytes_to_tauri_sig(
            payload,
            &sk_raw,
            Some(""),
            "miniserve-gui_0.9.0_x64-setup.exe",
            1_791_002_018,
        )
        .unwrap();
        miniserve_core::updater::verify_signature(payload, &sig_empty, &pk_b64).unwrap();
    }

    #[test]
    fn test_sync_version_in_cargo_toml_and_metainfo() {
        let cargo = "[workspace]\nmembers = [\"a\"]\n\n[workspace.package]\nversion = \"0.8.2\"\nedition = \"2021\"\n\n[dependencies]\nversion = \"1\"\n";
        let updated = sync_version_in_cargo_toml(cargo, "0.9.0").unwrap();
        assert!(updated.contains("[workspace.package]\nversion = \"0.9.0\"\n"));
        assert!(updated.contains("[dependencies]\nversion = \"1\"\n"));

        let meta =
            "<releases>\n    <release version=\"0.8.2\" date=\"2026-10-04\"/>\n  </releases>";
        let updated_meta = sync_version_in_metainfo(meta, "0.9.0", "2026-12-25").unwrap();
        assert!(updated_meta.contains("<release version=\"0.9.0\" date=\"2026-12-25\"/>"));
    }

    #[test]
    fn test_utc_date_from_unix() {
        assert_eq!(utc_date_from_unix(0), "1970-01-01");
        assert_eq!(utc_date_from_unix(1_791_002_018), "2026-10-03");
    }
}
