// 릴리스 빌드에서는 콘솔 창 없이 GUI로만 실행
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod registry;
mod winicon;

use std::path::PathBuf;

use eframe::egui;
use egui::{Color32, RichText, TextureHandle, TextureOptions};

fn main() -> eframe::Result<()> {
    install_panic_logger();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([560.0, 720.0])
        .with_min_inner_size([480.0, 620.0])
        .with_title("ex-icon-changer");
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "ex-icon-changer",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

struct App {
    ico_path: Option<PathBuf>,
    ico_tex: Option<TextureHandle>,
    ico_error: Option<String>,

    ext_input: String,

    current_tex: Option<TextureHandle>,
    current_key: String,
    current_desc: Option<String>,

    status: String,
    status_error: bool,
    hover_files: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_korean_font(&cc.egui_ctx);
        Self {
            ico_path: None,
            ico_tex: None,
            ico_error: None,
            ext_input: String::new(),
            current_tex: None,
            current_key: String::new(),
            current_desc: None,
            status: "ICO를 드래그하고 확장자를 입력한 뒤 [적용]을 누르세요.".to_owned(),
            status_error: false,
            hover_files: false,
        }
    }

    fn set_ok(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_error = false;
    }

    fn set_err(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_error = true;
    }

    fn texture_from_rgba(ctx: &egui::Context, name: &str, img: winicon::Rgba) -> TextureHandle {
        let color = egui::ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.pixels);
        ctx.load_texture(name, color, TextureOptions::LINEAR)
    }

    fn pick_ico(&mut self, ctx: &egui::Context, path: PathBuf) {
        if !path
            .extension()
            .map(|e| e.eq_ignore_ascii_case("ico"))
            .unwrap_or(false)
        {
            self.ico_error = Some("ICO 파일(.ico)만 사용할 수 있습니다.".into());
            return;
        }

        match winicon::load_ico_file(&path) {
            Ok(rgba) => {
                self.ico_tex = Some(Self::texture_from_rgba(ctx, "ico_preview", rgba));
                self.ico_error = None;
                self.ico_path = Some(path);
                self.set_ok("ICO를 인식했습니다. 확장자를 입력하고 [적용]을 누르세요.");
            }
            Err(e) => {
                self.ico_path = None;
                self.ico_tex = None;
                self.ico_error = Some(e);
            }
        }
    }

    /// 현재 확장자의 아이콘 미리보기 갱신
    fn refresh_current_icon(&mut self, ctx: &egui::Context, force: bool) {
        let raw = self.ext_input.clone();
        let key = raw.trim().to_ascii_lowercase();

        if !force && key == self.current_key {
            return;
        }
        self.current_key = key.clone();

        self.current_tex = None;
        self.current_desc = None;

        if key.is_empty() {
            return;
        }

        let ext = match registry::normalize_extension(&raw) {
            Ok(v) => v,
            Err(_) => return,
        };

        self.current_desc = registry::current_icon_value(&ext);
        match winicon::shell_icon_for_extension(&ext) {
            Ok(rgba) => {
                self.current_tex = Some(Self::texture_from_rgba(ctx, "current_icon", rgba));
            }
            Err(e) => {
                self.current_desc = Some(format!("아이콘 조회 실패: {e}"));
            }
        }
    }

    fn apply(&mut self, ctx: &egui::Context) {
        let Some(ico) = self.ico_path.clone() else {
            self.set_err("먼저 ICO 파일을 드래그하거나 선택하세요.");
            return;
        };

        let ext = match registry::normalize_extension(&self.ext_input) {
            Ok(v) => v,
            Err(e) => {
                self.set_err(e);
                return;
            }
        };

        let stored = match registry::store_icon_copy(&ext, &ico) {
            Ok(p) => p,
            Err(e) => {
                self.set_err(e);
                return;
            }
        };

        if let Err(e) = registry::set_custom_icon(&ext, &stored) {
            self.set_err(format!("적용 실패: {e}"));
            return;
        }

        winicon::notify_shell_changed();
        self.refresh_current_icon(ctx, true);

        let prog = registry::resolve_prog_id(&ext).unwrap_or_else(|| "ProgID 없음".to_string());
        self.set_ok(format!(
            "완료: *{ext} 아이콘을 변경했습니다.\n대상 ProgID: {prog}\n바로 반영되지 않으면 [탐색기 재시작]을 누르세요."
        ));
    }

    fn reset(&mut self, ctx: &egui::Context) {
        let ext = match registry::normalize_extension(&self.ext_input) {
            Ok(v) => v,
            Err(e) => {
                self.set_err(e);
                return;
            }
        };

        if let Err(e) = registry::reset_to_default(&ext) {
            self.set_err(format!("복원 실패: {e}"));
            return;
        }

        winicon::notify_shell_changed();
        self.refresh_current_icon(ctx, true);
        self.set_ok(format!(
            "완료: *{ext} 아이콘을 Windows 기본값으로 되돌렸습니다.\n바로 반영되지 않으면 [탐색기 재시작]을 누르세요."
        ));
    }

    fn reset_image_extensions(&mut self, ctx: &egui::Context) {
        let (done, errors) = registry::reset_image_extensions();
        winicon::notify_shell_changed();
        self.refresh_current_icon(ctx, true);

        let list = registry::IMAGE_EXTENSIONS
            .iter()
            .map(|e| format!(".{e}"))
            .collect::<Vec<_>>()
            .join(", ");

        if errors.is_empty() {
            self.set_ok(format!(
                "완료: 이미지 확장자 {done}개의 아이콘 오버라이드를 제거했습니다.\n{list}"
            ));
        } else {
            self.set_err(format!(
                "{done}개 처리, 오류 {}건: {}",
                errors.len(),
                errors.join(" / ")
            ));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // 드래그 앤 드롭
        self.hover_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(first) = dropped.first() {
            let first = first.clone();
            self.pick_ico(&ctx, first);
        }

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(4.0);
                ui.heading("ex-icon-changer");
                ui.label(
                    RichText::new("파일 확장자별 아이콘 변경 (Windows 10/11)")
                        .small()
                        .color(Color32::GRAY),
                );
                ui.add_space(10.0);

                // ---------- 1. ICO ----------
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("1. ICO 파일").strong());
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(96.0, 96.0), egui::Sense::hover());
                        let fill = if self.hover_files {
                            Color32::from_rgb(215, 240, 215)
                        } else {
                            Color32::from_rgb(245, 245, 245)
                        };
                        ui.painter()
                            .rect_filled(rect, egui::CornerRadius::same(6), fill);
                        ui.painter().rect_stroke(
                            rect,
                            egui::CornerRadius::same(6),
                            egui::Stroke::new(1.0, Color32::from_gray(200)),
                            egui::StrokeKind::Inside,
                        );

                        if let Some(tex) = &self.ico_tex {
                            let size = egui::vec2(80.0, 80.0);
                            let pos = rect.center() - size / 2.0;
                            ui.painter().image(
                                tex.id(),
                                egui::Rect::from_min_size(pos, size),
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                Color32::WHITE,
                            );
                        } else {
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "ICO",
                                egui::FontId::proportional(18.0),
                                Color32::from_gray(160),
                            );
                        }

                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            if let Some(err) = &self.ico_error {
                                ui.colored_label(Color32::RED, err);
                            } else if let Some(path) = &self.ico_path {
                                ui.label(
                                    RichText::new(
                                        path.file_name()
                                            .map(|s| s.to_string_lossy().to_string())
                                            .unwrap_or_default(),
                                    )
                                    .strong(),
                                );
                                ui.label(
                                    RichText::new(path.display().to_string())
                                        .small()
                                        .color(Color32::GRAY),
                                );
                            } else {
                                ui.label("여기에 .ico 파일을 드래그하세요.");
                                ui.label(
                                    RichText::new("또는 아래 버튼으로 선택")
                                        .small()
                                        .color(Color32::GRAY),
                                );
                            }

                            ui.add_space(8.0);
                            if ui.button("파일 선택...").clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("아이콘 파일", &["ico"])
                                    .pick_file()
                                {
                                    self.pick_ico(&ctx, path);
                                }
                            }
                        });
                    });
                });

                ui.add_space(10.0);

                // ---------- 2. 확장자 + 현재 아이콘 ----------
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("2. 확장자").strong());
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label(".");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ext_input)
                                .hint_text("예: rar")
                                .desired_width(200.0),
                        );
                        ui.label(RichText::new("점(.) 없이 입력").small().color(Color32::GRAY));
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.label(RichText::new("현재 적용된 아이콘").strong());
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(rect, egui::CornerRadius::same(6), Color32::from_rgb(245, 245, 245));
                        ui.painter().rect_stroke(
                            rect,
                            egui::CornerRadius::same(6),
                            egui::Stroke::new(1.0, Color32::from_gray(200)),
                            egui::StrokeKind::Inside,
                        );

                        if let Some(tex) = &self.current_tex {
                            let size = egui::vec2(48.0, 48.0);
                            let pos = rect.center() - size / 2.0;
                            ui.painter().image(
                                tex.id(),
                                egui::Rect::from_min_size(pos, size),
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                Color32::WHITE,
                            );
                        } else {
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "?",
                                egui::FontId::proportional(20.0),
                                Color32::from_gray(170),
                            );
                        }

                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            match &self.current_desc {
                                Some(desc) => {
                                    ui.label(
                                        RichText::new("DefaultIcon")
                                            .small()
                                            .color(Color32::GRAY),
                                    );
                                    ui.label(
                                        RichText::new(desc).monospace().size(12.0),
                                    );
                                }
                                None => {
                                    ui.label(
                                        RichText::new(
                                            "확장자를 입력하면 현재 아이콘을 미리 보여줍니다.",
                                        )
                                        .small()
                                        .color(Color32::GRAY),
                                    );
                                }
                            }
                        });
                    });
                });

                ui.add_space(10.0);

                // ---------- 3. 버튼 ----------
                ui.horizontal(|ui| {
                    let apply =
                        egui::Button::new(RichText::new("적용").size(15.0).color(Color32::BLACK))
                            .fill(Color32::from_rgb(180, 230, 180))
                            .min_size(egui::vec2(170.0, 40.0));
                    if ui.add(apply).clicked() {
                        self.apply(&ctx);
                    }

                    let reset = egui::Button::new(RichText::new("기본값으로 복원").size(15.0))
                        .min_size(egui::vec2(170.0, 40.0));
                    if ui.add(reset).clicked() {
                        self.reset(&ctx);
                    }
                });

                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new("탐색기 재시작").min_size(egui::vec2(170.0, 30.0)))
                        .clicked()
                    {
                        match restart_explorer() {
                            Ok(()) => self.set_ok("탐색기를 재시작했습니다."),
                            Err(e) => self.set_err(e),
                        }
                    }
                    if ui
                        .add(
                            egui::Button::new("아이콘 캐시 삭제 + 재시작")
                                .min_size(egui::vec2(170.0, 30.0)),
                        )
                        .clicked()
                    {
                        match clear_icon_cache_and_restart() {
                            Ok(n) => {
                                self.set_ok(format!("캐시 {n}개 삭제 후 탐색기를 재시작했습니다."))
                            }
                            Err(e) => self.set_err(e),
                        }
                    }
                });

                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);

                // ---------- 이미지 확장자 기본값 ----------
                ui.label(RichText::new("이미지 확장자 아이콘 Windows 기본값으로").strong());
                ui.label(
                    RichText::new(
                        ".png .jpg .jpeg .jfif .bmp .gif .tif .tiff .webp .ico .heic .avif 의 HKCU 아이콘 오버라이드를 제거합니다.",
                    )
                    .small()
                    .color(Color32::GRAY),
                );
                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Button::new("이미지 확장자 전체 기본값으로 변경")
                            .min_size(egui::vec2(ui.available_width(), 34.0)),
                    )
                    .clicked()
                {
                    self.reset_image_extensions(&ctx);
                }

                ui.add_space(10.0);

                // ---------- 상태 ----------
                let color = if self.status_error {
                    Color32::from_rgb(200, 40, 40)
                } else {
                    Color32::from_rgb(70, 70, 70)
                };
                egui::Frame::new()
                    .fill(Color32::from_gray(248))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(&self.status).color(color));
                    });

                // 확장자 입력이 바뀌면 현재 아이콘 갱신
                self.refresh_current_icon(&ctx, false);
            });
        });
    }
}

/// exe에 심은 아이콘을 창 아이콘으로도 사용
fn load_window_icon() -> Option<egui::IconData> {
    let bytes: &[u8] = include_bytes!("../assets/icon.ico");
    let dir = ico::IconDir::read(std::io::Cursor::new(bytes)).ok()?;

    let mut best: Option<ico::IconDirEntry> = None;
    let mut best_area = 0u32;
    for entry in dir.entries() {
        let area = entry.width() as u32 * entry.height() as u32;
        if area >= best_area {
            best_area = area;
            best = Some(entry.clone());
        }
    }

    let img = best?.decode().ok()?;
    Some(egui::IconData {
        rgba: img.rgba_data().to_vec(),
        width: img.width(),
        height: img.height(),
    })
}

/// GUI 서브시스템에서는 패닉 메시지가 보이지 않으므로 파일로 남긴다.
fn install_panic_logger() {
    std::panic::set_hook(Box::new(|info| {
        let path = std::env::temp_dir().join("ex-icon-changer-panic.log");
        let text = format!(
            "[{}] {}\n",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            info
        );
        let _ = std::fs::write(&path, text);
    }));
}

fn install_korean_font(ctx: &egui::Context) {    for candidate in [
        r"C:\Windows\Fonts\malgun.ttf",
        r"C:\Windows\Fonts\malgunsl.ttf",
        r"C:\Windows\Fonts\gulim.ttc",
    ] {
        if let Ok(bytes) = std::fs::read(candidate) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "korean".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                list.insert(0, "korean".to_owned());
            }
            if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                list.push("korean".to_owned());
            }
            ctx.set_fonts(fonts);
            return;
        }
    }
}

fn restart_explorer() -> Result<(), String> {
    let _ = std::process::Command::new("taskkill")
        .args(["/f", "/im", "explorer.exe"])
        .output();
    std::thread::sleep(std::time::Duration::from_millis(1200));
    std::process::Command::new("explorer.exe")
        .spawn()
        .map_err(|e| format!("탐색기 시작 실패: {e}"))?;
    winicon::notify_shell_changed();
    Ok(())
}

fn clear_icon_cache_and_restart() -> Result<usize, String> {
    let _ = std::process::Command::new("taskkill")
        .args(["/f", "/im", "explorer.exe"])
        .output();
    std::thread::sleep(std::time::Duration::from_millis(1500));

    let mut deleted = 0usize;
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let dir = PathBuf::from(local)
            .join("Microsoft")
            .join("Windows")
            .join("Explorer");
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                let is_cache = (name.starts_with("iconcache") || name.starts_with("thumbcache"))
                    && name.ends_with(".db");
                if is_cache && std::fs::remove_file(entry.path()).is_ok() {
                    deleted += 1;
                }
            }
        }
    }

    std::process::Command::new("explorer.exe")
        .spawn()
        .map_err(|e| format!("탐색기 시작 실패: {e}"))?;
    winicon::notify_shell_changed();
    Ok(deleted)
}
