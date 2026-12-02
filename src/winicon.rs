use std::path::Path;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, DIB_RGB_COLORS,
};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Shell::{
    SHChangeNotify, SHGetFileInfoW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHFILEINFOW, SHGFI_ICON,
    SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, DrawIconEx, DI_NORMAL};

const ICON_SIZE: i32 = 128;

/// RGBA 픽셀 버퍼
pub struct Rgba {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// .ext 파일의 "현재 표시되는" 아이콘을 셸에서 추출 (파일이 실제로 없어도 됨)
pub fn shell_icon_for_extension(ext: &str) -> Result<Rgba, String> {
    let sample = format!("sample{}", ext);
    let wide: Vec<u16> = sample.encode_utf16().chain(std::iter::once(0)).collect();

    let mut sfi: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let flags = SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES;
    let ok = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            0x80, // FILE_ATTRIBUTE_NORMAL
            &mut sfi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        )
    };
    if ok == 0 || sfi.hIcon.is_null() {
        return Err("셸에서 아이콘을 가져오지 못했습니다.".into());
    }

    let result = hicon_to_rgba(sfi.hIcon);
    unsafe { DestroyIcon(sfi.hIcon) };
    result
}

/// HICON → RGBA (마스크/알파 모두 DrawIconEx가 처리)
fn hicon_to_rgba(hicon: windows_sys::Win32::UI::WindowsAndMessaging::HICON) -> Result<Rgba, String> {
    let size = ICON_SIZE as usize;
    unsafe {
        let screen_dc = CreateCompatibleDC(null_mut());
        if screen_dc.is_null() {
            return Err("DC 생성 실패".into());
        }

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ICON_SIZE,
            biHeight: -ICON_SIZE, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0, // BI_RGB
            biSizeImage: (ICON_SIZE * ICON_SIZE * 4) as u32,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };

        let mut bits: *mut std::ffi::c_void = null_mut();
        let dib = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            DeleteDC(screen_dc);
            return Err("DIB 생성 실패".into());
        }

        let old = SelectObject(screen_dc, dib);
        DrawIconEx(
            screen_dc,
            0,
            0,
            hicon,
            ICON_SIZE,
            ICON_SIZE,
            0,
            null_mut(),
            DI_NORMAL,
        );

        // BGRA → RGBA
        let count = size * size * 4;
        let raw = std::slice::from_raw_parts(bits as *const u8, count);
        let mut pixels = Vec::with_capacity(count);
        let mut has_alpha = false;
        for px in raw.chunks_exact(4) {
            let a = px[3];
            if a > 0 {
                has_alpha = true;
            }
            pixels.push(px[2]);
            pixels.push(px[1]);
            pixels.push(px[0]);
            pixels.push(a);
        }
        // 알파가 전혀 없으면(구형 아이콘) 전부 불투명 처리
        if !has_alpha {
            for px in pixels.chunks_exact_mut(4) {
                px[3] = 255;
            }
        }

        SelectObject(screen_dc, old);
        DeleteObject(dib);
        DeleteDC(screen_dc);

        Ok(Rgba {
            width: size,
            height: size,
            pixels,
        })
    }
}

/// 셸에 아이콘/연결 변경을 알림
pub fn notify_shell_changed() {
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST as u32,
            null_mut(),
            null_mut(),
        );
    }
}

/// .ico 파일을 읽어 가장 큰 이미지를 RGBA로 반환
pub fn load_ico_file(path: &Path) -> Result<Rgba, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("파일 열기 실패: {e}"))?;
    let dir = ico::IconDir::read(file).map_err(|e| format!("ICO 파싱 실패: {e}"))?;

    let mut best: Option<ico::IconDirEntry> = None;
    let mut best_area = 0u32;
    for entry in dir.entries() {
        let area = entry.width() as u32 * entry.height() as u32;
        if area >= best_area {
            best_area = area;
            best = Some(entry.clone());
        }
    }
    let entry = best.ok_or_else(|| "ICO 안에 이미지가 없습니다.".to_string())?;
    let img = entry
        .decode()
        .map_err(|e| format!("ICO 디코드 실패: {e}"))?;

    let (w, h) = (img.width() as usize, img.height() as usize);
    Ok(Rgba {
        width: w,
        height: h,
        pixels: img.rgba_data().to_vec(),
    })
}

pub fn _unused(_: HWND) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_icon_returns_non_blank_image() {
        let img = shell_icon_for_extension(".png").expect("shell icon should be available");
        assert_eq!(img.width, ICON_SIZE as usize);
        assert_eq!(img.height, ICON_SIZE as usize);
        assert_eq!(img.pixels.len(), img.width * img.height * 4);

        // 완전 투명/단색이 아닌지 확인 (아이콘이 실제로 그려졌는지)
        let distinct: std::collections::HashSet<[u8; 4]> = img
            .pixels
            .chunks_exact(4)
            .map(|c| [c[0], c[1], c[2], c[3]])
            .collect();
        assert!(distinct.len() > 1, "icon looks blank");
    }

    #[test]
    fn load_ico_file_decodes() {
        let path = std::path::Path::new(r"C:\Users\zagk\Desktop\coding\ico-test\File RAR.ico");
        if !path.exists() {
            return; // 테스트 파일이 없으면 건너뜀
        }
        let img = load_ico_file(path).expect("ico should decode");
        assert!(img.width > 0 && img.height > 0);
        assert_eq!(img.pixels.len(), img.width * img.height * 4);
    }
}

