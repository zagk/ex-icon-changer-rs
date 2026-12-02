use std::path::{Path, PathBuf};
use winreg::enums::*;
use winreg::RegKey;

const HKCU_CLASSES: &str = r"Software\Classes";

/// 이미지 확장자 기본값 복원 대상
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "jfif", "bmp", "gif", "tif", "tiff", "webp", "ico", "heic", "avif",
];

/// "rar" / ".RAR" / " rar " → ".rar"
pub fn normalize_extension(input: &str) -> Result<String, String> {
    let trimmed = input.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        return Err("확장자를 입력하세요. (예: rar)".into());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("확장자에 사용할 수 없는 문자가 있습니다.".into());
    }
    if trimmed.len() > 16 {
        return Err("확장자가 너무 깁니다.".into());
    }
    Ok(format!(".{}", trimmed.to_ascii_lowercase()))
}

fn read_default_string(key: &RegKey) -> Option<String> {
    key.get_value::<String, _>("")
        .ok()
        .filter(|v| !v.trim().is_empty())
}

/// Win10+ 기본 앱(UserChoice) → HKCU\.ext → HKCR\.ext 순으로 ProgID 조회
pub fn resolve_prog_id(ext: &str) -> Option<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let user_choice = format!(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{}\UserChoice",
        ext
    );
    if let Ok(key) = hkcu.open_subkey(&user_choice) {
        if let Ok(prog) = key.get_value::<String, _>("ProgId") {
            if !prog.trim().is_empty() {
                return Some(prog.trim().to_string());
            }
        }
    }

    if let Ok(key) = hkcu.open_subkey(format!(r"{}\{}", HKCU_CLASSES, ext)) {
        if let Some(v) = read_default_string(&key) {
            return Some(v.trim().to_string());
        }
    }

    let hkcr = RegKey::predef(HKEY_CLASSES_ROOT);
    if let Ok(key) = hkcr.open_subkey(ext) {
        if let Some(v) = read_default_string(&key) {
            return Some(v.trim().to_string());
        }
    }

    None
}

/// 셸이 실제로 참조하는 DefaultIcon 값 (병합 뷰 기준)
pub fn current_icon_value(ext: &str) -> Option<String> {
    let hkcr = RegKey::predef(HKEY_CLASSES_ROOT);

    if let Some(prog) = resolve_prog_id(ext) {
        let path = format!(r"{}\DefaultIcon", prog);
        if let Ok(key) = hkcr.open_subkey(&path) {
            if let Some(v) = read_default_string(&key) {
                return Some(format!("{}  →  {}", prog, v));
            }
        }
    }

    let path = format!(r"{}\DefaultIcon", ext);
    if let Ok(key) = hkcr.open_subkey(&path) {
        if let Some(v) = read_default_string(&key) {
            return Some(format!("{}  →  {}", ext, v));
        }
    }

    None
}

/// 아이콘 적용: .ext\DefaultIcon + ProgID\DefaultIcon 양쪽에 HKCU 오버라이드 기록
pub fn set_custom_icon(ext: &str, ico_path: &Path) -> Result<(), String> {
    if !ico_path.exists() {
        return Err("ICO 파일을 찾을 수 없습니다.".into());
    }
    let value = format!("\"{}\",0", ico_path.display());

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (ext_key, _) = hkcu
        .create_subkey(format!(r"{}\{}", HKCU_CLASSES, ext))
        .map_err(|e| format!("확장자 키 생성 실패: {e}"))?;
    let (icon_key, _) = ext_key
        .create_subkey("DefaultIcon")
        .map_err(|e| format!("DefaultIcon 생성 실패: {e}"))?;
    icon_key
        .set_value("", &value)
        .map_err(|e| format!("아이콘 값 기록 실패: {e}"))?;

    if let Some(prog) = resolve_prog_id(ext) {
        let (prog_key, _) = hkcu
            .create_subkey(format!(r"{}\{}", HKCU_CLASSES, prog))
            .map_err(|e| format!("ProgID 키 생성 실패: {e}"))?;
        let (prog_icon, _) = prog_key
            .create_subkey("DefaultIcon")
            .map_err(|e| format!("ProgID DefaultIcon 생성 실패: {e}"))?;
        prog_icon
            .set_value("", &value)
            .map_err(|e| format!("ProgID 아이콘 값 기록 실패: {e}"))?;
    }

    Ok(())
}

fn delete_default_icon(relative: &str) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey_with_flags(relative, KEY_WRITE) {
        let _ = key.delete_subkey_all("DefaultIcon");
    }
}

/// Windows 기본값 복원 (HKCU 오버라이드 삭제)
pub fn reset_to_default(ext: &str) -> Result<(), String> {
    delete_default_icon(&format!(r"{}\{}", HKCU_CLASSES, ext));
    if let Some(prog) = resolve_prog_id(ext) {
        delete_default_icon(&format!(r"{}\{}", HKCU_CLASSES, prog));
    }
    Ok(())
}

/// 아이콘 파일을 AppData에 보관하고 그 경로를 반환 (원본 삭제 대비)
pub fn store_icon_copy(ext: &str, source: &Path) -> Result<PathBuf, String> {
    let dir = dirs_appdata().join("ex-icon-changer").join("icons");
    std::fs::create_dir_all(&dir).map_err(|e| format!("폴더 생성 실패: {e}"))?;
    let dest = dir.join(format!("{}.ico", ext.trim_start_matches('.')));
    std::fs::copy(source, &dest).map_err(|e| format!("아이콘 복사 실패: {e}"))?;
    Ok(dest)
}

fn dirs_appdata() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn reset_image_extensions() -> (usize, Vec<String>) {
    let mut done = 0;
    let mut errors = Vec::new();
    for ext in IMAGE_EXTENSIONS {
        let normalized = format!(".{}", ext);
        match reset_to_default(&normalized) {
            Ok(()) => done += 1,
            Err(e) => errors.push(format!("{ext}: {e}")),
        }
    }
    (done, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_input() {
        assert_eq!(normalize_extension("rar").unwrap(), ".rar");
        assert_eq!(normalize_extension(" .RAR ").unwrap(), ".rar");
        assert_eq!(normalize_extension("7z").unwrap(), ".7z");
        assert!(normalize_extension("").is_err());
        assert!(normalize_extension("r ar").is_err());
        assert!(normalize_extension("a/b").is_err());
    }

    /// HKCU에 임시 확장자를 만들었다가 지우는 왕복 테스트.
    /// 레지스트리를 잠깐 건드리므로 기본 실행에서는 제외: `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn apply_then_reset_roundtrip() {
        let ico = Path::new(r"C:\Users\zagk\Desktop\coding\ico-test\File RAR.ico");
        if !ico.exists() {
            return;
        }

        let ext = ".zzzicontest";
        set_custom_icon(ext, ico).expect("apply should succeed");

        let value = current_icon_value(ext).expect("value should exist after apply");
        assert!(value.to_lowercase().contains("file rar.ico"), "got: {value}");

        reset_to_default(ext).expect("reset should succeed");

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let leftover = hkcu
            .open_subkey(format!(r"{}\{}\DefaultIcon", HKCU_CLASSES, ext))
            .and_then(|k| k.get_value::<String, _>(""))
            .ok();
        assert!(leftover.is_none(), "override should be removed: {leftover:?}");

        // 테스트가 만든 확장자 키 정리
        if let Ok(classes) = hkcu.open_subkey_with_flags(HKCU_CLASSES, KEY_WRITE) {
            let _ = classes.delete_subkey_all(ext);
        }
    }
}

