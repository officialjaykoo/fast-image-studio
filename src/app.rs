use crate::i18n::{configure_cjk_fonts, Language};
use crate::processor::{
    ai_remove_background, apply_transforms, batch_process, check_model_info, download_ai_model,
    encode_to_memory, export_favicon_pack, paint_arrow, paint_ellipse, paint_line, paint_mosaic,
    paint_rect, paint_text, remove_background, save_image, OutputFormat, ResizeFilter,
    TransformOptions,
};
use eframe::egui;
use image::{DynamicImage, Rgba, RgbaImage};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppTab {
    Viewer,
    Paint,
    Resizer,
    Compressor,
    Cutout,
    Favicon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaintTool {
    Pen,
    Arrow,
    Rect,
    Circle,
    Line,
    Text,
    Mosaic,
    Crop,
}

pub struct FastImageStudio {
    tab: AppTab,
    source_image: Option<DynamicImage>,
    source_path: Option<PathBuf>,
    source_file_bytes: u64,
    folder_images: Vec<PathBuf>,
    folder_index: usize,
    batch_paths: Vec<PathBuf>,

    preview_image: Option<DynamicImage>,
    preview_texture: Option<egui::TextureHandle>,
    opts: TransformOptions,
    keep_aspect: bool,
    aspect_ratio: f32,
    dirty: bool,
    status: String,
    last_process_ms: u128,
    lang: Language,
    fonts_configured: bool,

    // Viewer state
    viewer_zoom: f32,
    viewer_pan: egui::Vec2,

    // Paint state
    paint_canvas: Option<RgbaImage>,
    paint_base: Option<RgbaImage>,
    paint_undo: Vec<RgbaImage>,
    paint_tool: PaintTool,
    paint_color: [u8; 4],
    paint_radius: i32,
    paint_last_pos: Option<(i32, i32)>,
    paint_drag_start: Option<(i32, i32)>,
    paint_drag_curr: Option<(i32, i32)>,
    paint_text_input: String,

    // Compressor state
    compressed_bytes: Option<usize>,
    compressed_preview_image: Option<DynamicImage>,
    compressed_preview_texture: Option<egui::TextureHandle>,
    compressed_dirty: bool,

    // Cutout (AI 누끼) state
    cutout_tolerance: f32,
    cutout_feather: f32,
    cutout_edge_only: bool,
    cutout_picked_rgb: Option<[u8; 3]>,
    cutout_result_image: Option<DynamicImage>,
    cutout_result_texture: Option<egui::TextureHandle>,
    cutout_applied: bool,
    custom_model_path: Option<PathBuf>,

    // Favicon state
    favicon_textures: Vec<(u32, egui::TextureHandle)>,
    favicon_dirty: bool,
}

impl Default for FastImageStudio {
    fn default() -> Self {
        let lang = Language::Ko;
        Self {
            tab: AppTab::Viewer,
            source_image: None,
            source_path: None,
            source_file_bytes: 0,
            folder_images: Vec::new(),
            folder_index: 0,
            batch_paths: Vec::new(),
            preview_image: None,
            preview_texture: None,
            opts: TransformOptions::default(),
            keep_aspect: true,
            aspect_ratio: 1.0,
            dirty: false,
            status: lang.default_status().to_string(),
            last_process_ms: 0,
            lang,
            fonts_configured: false,
            viewer_zoom: 1.0,
            viewer_pan: egui::Vec2::ZERO,
            paint_canvas: None,
            paint_base: None,
            paint_undo: Vec::new(),
            paint_tool: PaintTool::Pen,
            paint_color: [235, 64, 52, 255],
            paint_radius: 4,
            paint_last_pos: None,
            paint_drag_start: None,
            paint_drag_curr: None,
            paint_text_input: "Text".to_string(),
            compressed_bytes: None,
            compressed_preview_image: None,
            compressed_preview_texture: None,
            compressed_dirty: true,
            cutout_tolerance: 35.0,
            cutout_feather: 10.0,
            cutout_edge_only: true,
            cutout_picked_rgb: None,
            cutout_result_image: None,
            cutout_result_texture: None,
            cutout_applied: false,
            custom_model_path: None,
            favicon_textures: Vec::new(),
            favicon_dirty: true,
        }
    }
}

impl FastImageStudio {
    fn scan_folder(&mut self, current_path: &PathBuf) {
        self.folder_images.clear();
        self.folder_index = 0;
        if let Some(parent) = current_path.parent() {
            if let Ok(entries) = std::fs::read_dir(parent) {
                let mut imgs: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| {
                        p.extension()
                            .and_then(|s| s.to_str())
                            .map(|ext| {
                                matches!(
                                    ext.to_lowercase().as_str(),
                                    "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "ico" | "tiff"
                                )
                            })
                            .unwrap_or(false)
                    })
                    .collect();
                imgs.sort();
                if let Some(pos) = imgs.iter().position(|p| p == current_path) {
                    self.folder_index = pos;
                }
                self.folder_images = imgs;
            }
        }
    }

    fn load_file(&mut self, path: PathBuf, rescan_folder: bool) {
        let start = Instant::now();
        match image::open(&path) {
            Ok(img) => {
                let w = img.width();
                let h = img.height();
                self.source_file_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                self.aspect_ratio = if h > 0 { w as f32 / h as f32 } else { 1.0 };
                self.opts.target_width = w;
                self.opts.target_height = h;
                self.opts.crop_x = 0;
                self.opts.crop_y = 0;
                self.opts.crop_w = w;
                self.opts.crop_h = h;
                self.paint_canvas = Some(img.to_rgba8());
                self.paint_base = Some(img.to_rgba8());
                self.paint_undo.clear();
                self.source_image = Some(img);
                self.source_path = Some(path.clone());
                self.compressed_bytes = None;
                self.compressed_dirty = true;
                self.cutout_result_image = None;
                self.cutout_result_texture = None;
                self.cutout_applied = false;
                self.favicon_dirty = true;
                self.viewer_zoom = 1.0;
                self.viewer_pan = egui::Vec2::ZERO;
                self.dirty = true;
                if rescan_folder {
                    self.scan_folder(&path);
                }
                let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("image");
                self.status = format!(
                    "{fname} ({w}x{h}, {:.1} KB) [{} ms]",
                    self.source_file_bytes as f64 / 1024.0,
                    start.elapsed().as_millis()
                );
            }
            Err(e) => {
                self.status = format!("Error: {e}");
            }
        }
    }

    fn navigate_folder(&mut self, delta: isize) {
        if self.folder_images.is_empty() {
            return;
        }
        let len = self.folder_images.len() as isize;
        let next = ((self.folder_index as isize + delta).rem_euclid(len)) as usize;
        self.folder_index = next;
        let path = self.folder_images[next].clone();
        self.load_file(path, false);
    }

    fn paste_from_clipboard(&mut self) {
        let Ok(mut cb) = arboard::Clipboard::new() else {
            self.status = "Clipboard error".to_string();
            return;
        };
        match cb.get_image() {
            Ok(img_data) => {
                let Some(rgba) = RgbaImage::from_raw(
                    img_data.width as u32,
                    img_data.height as u32,
                    img_data.bytes.into_owned(),
                ) else {
                    self.status = "Invalid clipboard image".to_string();
                    return;
                };
                let img = DynamicImage::ImageRgba8(rgba.clone());
                let w = img.width();
                let h = img.height();
                self.source_file_bytes = 0;
                self.aspect_ratio = if h > 0 { w as f32 / h as f32 } else { 1.0 };
                self.opts.target_width = w;
                self.opts.target_height = h;
                self.opts.crop_x = 0;
                self.opts.crop_y = 0;
                self.opts.crop_w = w;
                self.opts.crop_h = h;
                self.paint_canvas = Some(rgba.clone());
                self.paint_base = Some(rgba);
                self.paint_undo.clear();
                self.source_image = Some(img);
                self.source_path = None;
                self.compressed_bytes = None;
                self.compressed_dirty = true;
                self.cutout_result_image = None;
                self.cutout_result_texture = None;
                self.cutout_applied = false;
                self.favicon_dirty = true;
                self.dirty = true;
                self.status = format!("Clipboard: {w}x{h}");
            }
            Err(e) => {
                self.status = format!("Clipboard empty: {e}");
            }
        }
    }

    fn copy_to_clipboard(&mut self) {
        let Some(img) = &self.preview_image else {
            return;
        };
        let Ok(mut cb) = arboard::Clipboard::new() else {
            self.status = "Clipboard error".to_string();
            return;
        };
        let rgba = img.to_rgba8();
        let img_data = arboard::ImageData {
            width: rgba.width() as usize,
            height: rgba.height() as usize,
            bytes: std::borrow::Cow::Owned(rgba.into_raw()),
        };
        match cb.set_image(img_data) {
            Ok(()) => self.status = "Copied to clipboard".to_string(),
            Err(e) => self.status = format!("Copy failed: {e}"),
        }
    }

    fn refresh_preview(&mut self, ctx: &egui::Context) {
        if !self.dirty {
            return;
        }
        self.dirty = false;

        let base_img = if self.tab == AppTab::Paint {
            self.paint_canvas
                .as_ref()
                .map(|c| DynamicImage::ImageRgba8(c.clone()))
        } else {
            self.source_image.clone()
        };

        let Some(src) = base_img else {
            return;
        };

        let start = Instant::now();
        let processed = if self.tab == AppTab::Resizer {
            apply_transforms(&src, &self.opts)
        } else {
            src
        };
        self.last_process_ms = start.elapsed().as_millis();

        let rgba = processed.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        self.preview_texture = Some(ctx.load_texture(
            "preview",
            color_image,
            egui::TextureOptions::LINEAR,
        ));
        self.preview_image = Some(processed);
    }

    fn save_current(&mut self) {
        let Some(img) = &self.preview_image else {
            return;
        };
        let default_name = self
            .source_path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        let ext = self.opts.format.extension();
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("{default_name}_edited.{ext}"))
            .add_filter(self.opts.format.label(), &[ext])
            .save_file()
        {
            let start = Instant::now();
            match save_image(img, &path, self.opts.format, self.opts.quality) {
                Ok(bytes) => {
                    self.status = format!(
                        "Saved {} ({:.1} KB) [{} ms]",
                        path.file_name().and_then(|s| s.to_str()).unwrap_or("file"),
                        bytes as f64 / 1024.0,
                        start.elapsed().as_millis()
                    );
                }
                Err(e) => self.status = e,
            }
        }
    }
}

impl eframe::App for FastImageStudio {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.fonts_configured {
            configure_cjk_fonts(ctx);
            self.fonts_configured = true;
        }

        // Handle drag-and-drop
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            let paths: Vec<PathBuf> = dropped.into_iter().filter_map(|f| f.path).collect();
            if paths.len() == 1 {
                self.batch_paths.clear();
                self.load_file(paths[0].clone(), true);
            } else if paths.len() > 1 {
                self.load_file(paths[0].clone(), true);
                self.batch_paths = paths;
                self.status = self.lang.batch_queue_status(self.batch_paths.len());
            }
        }

        // Keyboard shortcuts
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::V)) {
            self.paste_from_clipboard();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::C)) {
            self.copy_to_clipboard();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
            self.save_current();
        }
        if self.tab == AppTab::Viewer {
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                self.navigate_folder(-1);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                self.navigate_folder(1);
            }
        }
        if self.tab == AppTab::Paint && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z)) {
            if let Some(prev) = self.paint_undo.pop() {
                self.paint_canvas = Some(prev);
                self.dirty = true;
            }
        }

        self.refresh_preview(ctx);
        let lang = self.lang;

        // Top toolbar + 6-mode tab bar
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(lang.app_title());
                ui.separator();

                if ui.button(lang.open()).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "ico", "tiff"])
                        .pick_file()
                    {
                        self.batch_paths.clear();
                        self.load_file(path, true);
                    }
                }
                if ui.button(lang.batch_open()).clicked() {
                    if let Some(paths) = rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "ico", "tiff"])
                        .pick_files()
                    {
                        if !paths.is_empty() {
                            self.load_file(paths[0].clone(), true);
                            self.batch_paths = paths;
                            self.status = lang.batch_queue_status(self.batch_paths.len());
                        }
                    }
                }
                if ui.button(lang.paste()).clicked() {
                    self.paste_from_clipboard();
                }
                if ui.button(lang.copy()).clicked() {
                    self.copy_to_clipboard();
                }
                ui.separator();
                if ui.button(lang.save_as()).clicked() {
                    self.save_current();
                }
                if !self.batch_paths.is_empty() && ui.button(lang.batch_export(self.batch_paths.len())).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        let res = batch_process(&self.batch_paths, &dir, &self.opts);
                        self.status = lang.batch_done_status(res.succeeded, res.failed.len(), res.elapsed_ms);
                    }
                }

                // Language switcher
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("lang_combo")
                        .selected_text(self.lang.display_name())
                        .show_ui(ui, |ui| {
                            for &l in Language::ALL {
                                if ui.selectable_value(&mut self.lang, l, l.display_name()).clicked() {
                                    if self.source_image.is_none() {
                                        self.status = self.lang.default_status().to_string();
                                    }
                                }
                            }
                        });
                });
            });

            ui.separator();

            // 6 Mode Tabs
            ui.horizontal(|ui| {
                let tabs = [
                    (AppTab::Viewer, lang.tab_viewer()),
                    (AppTab::Paint, lang.tab_paint()),
                    (AppTab::Resizer, lang.tab_resizer()),
                    (AppTab::Compressor, lang.tab_compressor()),
                    (AppTab::Cutout, lang.tab_cutout()),
                    (AppTab::Favicon, lang.tab_favicon()),
                ];
                for (t, label) in tabs {
                    if ui.selectable_label(self.tab == t, label).clicked() {
                        self.tab = t;
                        self.dirty = true;
                    }
                }
            });
        });

        // Bottom status bar
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                if let Some(img) = &self.preview_image {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(lang.output_info(img.width(), img.height(), self.last_process_ms));
                    });
                }
            });
        });

        // Left controls panel (context-sensitive to active tab)
        egui::SidePanel::left("controls")
            .resizable(true)
            .default_width(280.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    AppTab::Viewer => {
                        ui.heading(lang.tab_viewer());
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("◀ Prev").clicked() {
                                self.navigate_folder(-1);
                            }
                            if ui.button("Next ▶").clicked() {
                                self.navigate_folder(1);
                            }
                        });
                        if !self.folder_images.is_empty() {
                            ui.label(format!(
                                "{}/{}",
                                self.folder_index + 1,
                                self.folder_images.len()
                            ));
                        }
                        ui.separator();
                        ui.label(format!("Zoom: {:.0}%", self.viewer_zoom * 100.0));
                        ui.horizontal(|ui| {
                            if ui.button("➖").clicked() {
                                self.viewer_zoom = (self.viewer_zoom / 1.25).max(0.1);
                            }
                            if ui.button("100%").clicked() {
                                self.viewer_zoom = 1.0;
                                self.viewer_pan = egui::Vec2::ZERO;
                            }
                            if ui.button("➕").clicked() {
                                self.viewer_zoom = (self.viewer_zoom * 1.25).min(10.0);
                            }
                        });
                        if let Some(img) = &self.source_image {
                            ui.separator();
                            ui.label(format!("Dimensions: {} x {}", img.width(), img.height()));
                            if self.source_file_bytes > 0 {
                                ui.label(format!(
                                    "File Size: {:.1} KB",
                                    self.source_file_bytes as f64 / 1024.0
                                ));
                            }
                        }
                    }

                    AppTab::Paint => {
                        ui.heading("PAINT & ANNOTATION");
                        ui.add_space(6.0);
                        ui.label("그리기 도구 선택");
                        egui::Grid::new("paint_tools_grid").num_columns(2).spacing([6.0, 6.0]).show(ui, |ui| {
                            ui.selectable_value(&mut self.paint_tool, PaintTool::Pen, "✏ 자유 펜");
                            ui.selectable_value(&mut self.paint_tool, PaintTool::Arrow, "↗ 화살표");
                            ui.end_row();
                            ui.selectable_value(&mut self.paint_tool, PaintTool::Rect, "▢ 사각형 박스");
                            ui.selectable_value(&mut self.paint_tool, PaintTool::Circle, "◯ 원형 강조");
                            ui.end_row();
                            ui.selectable_value(&mut self.paint_tool, PaintTool::Line, "╲ 직선");
                            ui.selectable_value(&mut self.paint_tool, PaintTool::Text, "🔤 텍스트 삽입");
                            ui.end_row();
                            ui.selectable_value(&mut self.paint_tool, PaintTool::Mosaic, "▦ 모자이크");
                            ui.selectable_value(&mut self.paint_tool, PaintTool::Crop, "✂ 영역 자르기");
                            ui.end_row();
                        });

                        if self.paint_tool == PaintTool::Text {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label("텍스트:");
                                ui.text_edit_singleline(&mut self.paint_text_input);
                            });
                        }

                        ui.separator();
                        ui.label("색상 선택");
                        ui.horizontal(|ui| {
                            let presets = [
                                [235, 64, 52, 255],
                                [250, 204, 21, 255],
                                [34, 211, 238, 255],
                                [74, 222, 128, 255],
                                [255, 255, 255, 255],
                                [15, 23, 42, 255],
                            ];
                            for c in presets {
                                let c32 = egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
                                let (rect, resp) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click());
                                ui.painter().circle_filled(rect.center(), 9.0, c32);
                                if self.paint_color == c {
                                    ui.painter().circle_stroke(rect.center(), 10.0, egui::Stroke::new(2.0_f32, egui::Color32::WHITE));
                                }
                                if resp.clicked() {
                                    self.paint_color = c;
                                }
                            }
                            let mut color32 = egui::Color32::from_rgba_unmultiplied(
                                self.paint_color[0],
                                self.paint_color[1],
                                self.paint_color[2],
                                self.paint_color[3],
                            );
                            if ui.color_edit_button_srgba(&mut color32).changed() {
                                self.paint_color = color32.to_array();
                            }
                        });

                        ui.add_space(4.0);
                        ui.add(egui::Slider::new(&mut self.paint_radius, 1..=50).text("선 굵기 / 강도 (px)"));

                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button("↩ 실행 취소 (Ctrl+Z)").clicked() {
                                if let Some(prev) = self.paint_undo.pop() {
                                    self.paint_canvas = Some(prev);
                                    self.dirty = true;
                                }
                            }
                            if ui.button("🧹 마킹만 지우기").clicked() {
                                if let Some(base) = &self.paint_base {
                                    self.paint_canvas = Some(base.clone());
                                    self.paint_undo.clear();
                                    self.dirty = true;
                                    self.status = "마킹 초기화됨".to_string();
                                }
                            }
                        });
                        if ui.button("🗑 원본 이미지로 되돌리기 (Reset)").clicked() {
                            if let Some(src) = &self.source_image {
                                let rgba = src.to_rgba8();
                                self.paint_canvas = Some(rgba.clone());
                                self.paint_base = Some(rgba);
                                self.paint_undo.clear();
                                self.dirty = true;
                                self.status = "원본 이미지로 복원됨".to_string();
                            }
                        }
                        if ui.button("✅ 마킹 병합 확정 (작업 이미지에 합치기)").clicked() {
                            if let Some(canvas) = &self.paint_canvas {
                                self.source_image = Some(DynamicImage::ImageRgba8(canvas.clone()));
                                self.paint_base = Some(canvas.clone());
                                self.dirty = true;
                                self.status = "마킹이 작업 이미지에 병합되었습니다.".to_string();
                            }
                        }
                        ui.separator();
                        if ui.button("📋 클립보드 복사 (Ctrl+C)").clicked() {
                            self.copy_to_clipboard();
                        }
                        if ui.button("💾 로컬 파일로 저장 (Ctrl+S)").clicked() {
                            self.save_current();
                        }
                    }

                    AppTab::Resizer => {
                        ui.heading(lang.tab_resizer());
                        ui.add_space(4.0);
                        self.opts.resize_enabled = true;
                        ui.checkbox(&mut self.keep_aspect, lang.lock_aspect());
                        ui.horizontal(|ui| {
                            ui.label(lang.width_label());
                            if ui
                                .add(egui::DragValue::new(&mut self.opts.target_width).range(1..=16384))
                                .changed()
                            {
                                if self.keep_aspect && self.aspect_ratio > 0.0 {
                                    self.opts.target_height =
                                        ((self.opts.target_width as f32) / self.aspect_ratio)
                                            .round()
                                            .max(1.0) as u32;
                                }
                                self.dirty = true;
                            }
                            ui.label(lang.height_label());
                            if ui
                                .add(egui::DragValue::new(&mut self.opts.target_height).range(1..=16384))
                                .changed()
                            {
                                if self.keep_aspect && self.aspect_ratio > 0.0 {
                                    self.opts.target_width =
                                        ((self.opts.target_height as f32) * self.aspect_ratio)
                                            .round()
                                            .max(1.0) as u32;
                                }
                                self.dirty = true;
                            }
                        });

                        // Quick scale presets
                        if let Some(src) = &self.source_image {
                            let (sw, sh) = (src.width(), src.height());
                            ui.horizontal(|ui| {
                                for (label, scale) in [("25%", 0.25), ("50%", 0.5), ("75%", 0.75), ("200%", 2.0)] {
                                    if ui.button(label).clicked() {
                                        self.opts.target_width = ((sw as f32) * scale).round().max(1.0) as u32;
                                        self.opts.target_height = ((sh as f32) * scale).round().max(1.0) as u32;
                                        self.dirty = true;
                                    }
                                }
                            });
                        }

                        egui::ComboBox::from_label(lang.filter_label())
                            .selected_text(self.opts.filter.label())
                            .show_ui(ui, |ui| {
                                for &f in ResizeFilter::ALL {
                                    if ui.selectable_value(&mut self.opts.filter, f, f.label()).changed() {
                                        self.dirty = true;
                                    }
                                }
                            });

                        ui.separator();
                        if ui.checkbox(&mut self.opts.crop_enabled, lang.crop()).changed() {
                            self.dirty = true;
                        }
                        if self.opts.crop_enabled {
                            ui.horizontal(|ui| {
                                ui.label("X:");
                                if ui.add(egui::DragValue::new(&mut self.opts.crop_x)).changed() {
                                    self.dirty = true;
                                }
                                ui.label("Y:");
                                if ui.add(egui::DragValue::new(&mut self.opts.crop_y)).changed() {
                                    self.dirty = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(lang.width_label());
                                if ui.add(egui::DragValue::new(&mut self.opts.crop_w).range(1..=16384)).changed() {
                                    self.dirty = true;
                                }
                                ui.label(lang.height_label());
                                if ui.add(egui::DragValue::new(&mut self.opts.crop_h).range(1..=16384)).changed() {
                                    self.dirty = true;
                                }
                            });
                        }

                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button("⟲ 90°").clicked() {
                                self.opts.rotate_deg = (self.opts.rotate_deg + 270) % 360;
                                self.dirty = true;
                            }
                            if ui.button("⟳ 90°").clicked() {
                                self.opts.rotate_deg = (self.opts.rotate_deg + 90) % 360;
                                self.dirty = true;
                            }
                            ui.label(format!("{}°", self.opts.rotate_deg));
                        });
                        if ui.checkbox(&mut self.opts.flip_h, lang.flip_h()).changed() {
                            self.dirty = true;
                        }
                        if ui.checkbox(&mut self.opts.flip_v, lang.flip_v()).changed() {
                            self.dirty = true;
                        }
                        if ui.checkbox(&mut self.opts.grayscale, lang.grayscale()).changed() {
                            self.dirty = true;
                        }
                        if ui.checkbox(&mut self.opts.invert, lang.invert()).changed() {
                            self.dirty = true;
                        }
                    }

                    AppTab::Compressor => {
                        ui.heading("COMPRESSION OPTIONS");
                        ui.add_space(6.0);
                        if self.opts.format.supports_quality() {
                            if ui
                                .add(egui::Slider::new(&mut self.opts.quality, 1..=100).text(lang.quality_label()))
                                .changed()
                            {
                                self.compressed_dirty = true;
                            }
                        }
                        egui::ComboBox::from_label(lang.format_label())
                            .selected_text(self.opts.format.label())
                            .show_ui(ui, |ui| {
                                for &fmt in OutputFormat::ALL {
                                    if ui.selectable_value(&mut self.opts.format, fmt, fmt.label()).changed() {
                                        self.compressed_dirty = true;
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        if ui.button("✅ 압축본을 작업 이미지로 적용").clicked() {
                            if let Some(comp_img) = &self.compressed_preview_image {
                                self.source_image = Some(comp_img.clone());
                                self.paint_canvas = Some(comp_img.to_rgba8());
                                self.paint_base = Some(comp_img.to_rgba8());
                                self.dirty = true;
                                self.status = "압축본이 작업 이미지로 적용되었습니다.".to_string();
                            }
                        }
                        if ui.button("✏ 압축 결과로 마킹 편집 이어가기").clicked() {
                            if let Some(comp_img) = &self.compressed_preview_image {
                                self.source_image = Some(comp_img.clone());
                                self.paint_canvas = Some(comp_img.to_rgba8());
                                self.paint_base = Some(comp_img.to_rgba8());
                                self.tab = AppTab::Paint;
                                self.dirty = true;
                            }
                        }
                        ui.separator();
                        if ui.button("📋 클립보드 복사 (Ctrl+C)").clicked() {
                            self.copy_to_clipboard();
                        }
                        if ui.button("💾 로컬 파일로 저장 (Ctrl+S)").clicked() {
                            self.save_current();
                        }
                    }

                    AppTab::Cutout => {
                        ui.heading("AI BACKGROUND CUTOUT");
                        ui.add_space(6.0);
                        ui.label("초고속 네이티브 배경 제거 엔진으로 투명 배경(PNG) 누끼를 추출합니다.");
                        ui.add_space(6.0);
                        ui.add(egui::Slider::new(&mut self.cutout_tolerance, 1.0..=150.0).text("허용 오차 (Tolerance)"));
                        ui.add(egui::Slider::new(&mut self.cutout_feather, 0.0..=50.0).text("경계 부드럽게 (Feather)"));
                        ui.checkbox(&mut self.cutout_edge_only, "외곽선 기준 제거 (Edge Flood)");
                        if let Some(rgb) = self.cutout_picked_rgb {
                            ui.label(format!("추출 대상 색상: RGB({}, {}, {})", rgb[0], rgb[1], rgb[2]));
                        } else {
                            ui.label("추출 대상: 자동 (4모서리 배경)");
                        }
                        ui.add_space(6.0);
                        if ui.button("✂ AI 배경 제거 실행 (U2Netp ONNX)").clicked() {
                            if let Some(src) = &self.source_image {
                                match ai_remove_background(src, self.custom_model_path.as_deref()) {
                                    Ok(out) => {
                                        let rgba = out.to_rgba8();
                                        let size = [rgba.width() as usize, rgba.height() as usize];
                                        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                                        self.cutout_result_texture = Some(ctx.load_texture(
                                            "cutout_preview",
                                            color_image,
                                            egui::TextureOptions::LINEAR,
                                        ));
                                        self.cutout_result_image = Some(out.clone());
                                        self.paint_canvas = Some(rgba);
                                        self.paint_base = Some(out.to_rgba8());
                                        self.opts.format = OutputFormat::Png;
                                        self.cutout_applied = true;
                                        self.status = "AI 딥러닝 누끼 추출 완료 (PNG)".to_string();
                                    }
                                    Err(e) => {
                                        self.status = format!("AI 누끼 오류: {e}");
                                    }
                                }
                            }
                        }
                        if ui.button("🎨 색상 기준 빠른 누끼").clicked() {
                            if let Some(src) = &self.source_image {
                                let out = remove_background(
                                    src,
                                    self.cutout_picked_rgb,
                                    self.cutout_tolerance,
                                    self.cutout_feather,
                                    self.cutout_edge_only,
                                );
                                let rgba = out.to_rgba8();
                                let size = [rgba.width() as usize, rgba.height() as usize];
                                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                                self.cutout_result_texture = Some(ctx.load_texture(
                                    "cutout_preview",
                                    color_image,
                                    egui::TextureOptions::LINEAR,
                                ));
                                self.cutout_result_image = Some(out.clone());
                                self.paint_canvas = Some(rgba);
                                self.paint_base = Some(out.to_rgba8());
                                self.opts.format = OutputFormat::Png;
                                self.cutout_applied = true;
                                self.status = "색상 기준 누끼 추출 완료 (PNG)".to_string();
                            }
                        }
                        if self.cutout_applied {
                            ui.colored_label(
                                egui::Color32::from_rgb(74, 222, 128),
                                "✅ 투명 PNG 결과가 현재 작업 이미지 및 그림판 베이스에 즉시 반영되었습니다.",
                            );
                        }
                        if ui.button("✏ 누끼 결과 위에 마킹하기").clicked() {
                            if let Some(out) = &self.cutout_result_image {
                                self.source_image = Some(out.clone());
                                self.paint_canvas = Some(out.to_rgba8());
                                self.paint_base = Some(out.to_rgba8());
                                self.tab = AppTab::Paint;
                                self.dirty = true;
                            }
                        }
                        if ui.button("🔄 색상 선택 초기화").clicked() {
                            self.cutout_picked_rgb = None;
                        }

                        ui.separator();
                        ui.label("⚙ AI ENGINE & MODEL MANAGEMENT");
                        ui.weak("엔진: Tract ONNX v0.21.10 (On-Device)");
                        let (model_exists, model_sz, model_file) =
                            check_model_info(self.custom_model_path.as_deref());
                        let fname = model_file
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("u2netp.onnx");
                        if model_exists {
                            ui.colored_label(
                                egui::Color32::from_rgb(74, 222, 128),
                                format!("● 모델: {fname} ({:.2} MB)", model_sz as f64 / (1024.0 * 1024.0)),
                            );
                        } else {
                            ui.colored_label(
                                egui::Color32::from_rgb(248, 113, 113),
                                format!("○ 모델 없음: {fname}"),
                            );
                        }
                        ui.horizontal(|ui| {
                            if ui.button("🔄 모델 다운로드 / 업데이트").clicked() {
                                match download_ai_model() {
                                    Ok(bytes) => {
                                        self.status = format!("AI 모델 다운로드 완료 ({:.2} MB)", bytes as f64 / (1024.0 * 1024.0));
                                    }
                                    Err(e) => {
                                        self.status = format!("다운로드 실패: {e}");
                                    }
                                }
                            }
                            if ui.button("📂 모델 선택").clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("ONNX Model", &["onnx"])
                                    .pick_file()
                                {
                                    self.custom_model_path = Some(path);
                                    self.status = "커스텀 ONNX 모델 지정됨".to_string();
                                }
                            }
                        });
                        if self.custom_model_path.is_some() && ui.button("기본 모델(u2netp)로 초기화").clicked() {
                            self.custom_model_path = None;
                        }

                        ui.separator();
                        if ui.button("📋 클립보드 복사 (Ctrl+C)").clicked() {
                            self.copy_to_clipboard();
                        }
                        if ui.button("💾 로컬 파일로 저장 (Ctrl+S)").clicked() {
                            self.save_current();
                        }
                    }

                    AppTab::Favicon => {
                        ui.heading("ICON GENERATOR (아이콘 생성기)");
                        ui.add_space(6.0);
                        ui.label("Windows 아이콘(.ico), 데스크톱, 모바일 앱, 웹 표준 아이콘 6종(16x16 ~ 512x512)이 자동 생성되었습니다. 각 카드의 개별 저장 버튼을 누르거나 전체 팩을 내보내세요.");
                        ui.add_space(8.0);
                        if ui.button("🚀 전체 아이콘 팩 일괄 저장").clicked() {
                            if let Some(img) = &self.preview_image {
                                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                    match export_favicon_pack(img, &dir) {
                                        Ok(files) => {
                                            self.status = format!("아이콘 {}개 파일 내보내기 완료!", files.len());
                                        }
                                        Err(e) => self.status = e,
                                    }
                                }
                            }
                        }
                        ui.separator();
                        if ui.button("📋 클립보드 복사 (Ctrl+C)").clicked() {
                            self.copy_to_clipboard();
                        }
                        if ui.button("💾 로컬 파일로 저장 (Ctrl+S)").clicked() {
                            self.save_current();
                        }
                    }
                });
            });

        // Central preview / interactive canvas
        if self.tab == AppTab::Compressor && self.compressed_dirty {
            self.compressed_dirty = false;
            if let Some(img) = &self.preview_image {
                if let Ok(bytes) = encode_to_memory(img, self.opts.format, self.opts.quality) {
                    self.compressed_bytes = Some(bytes.len());
                    if let Ok(decoded) = image::load_from_memory(&bytes) {
                        let rgba = decoded.to_rgba8();
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                        self.compressed_preview_texture = Some(ctx.load_texture(
                            "compressed_preview",
                            color_image,
                            egui::TextureOptions::LINEAR,
                        ));
                        self.compressed_preview_image = Some(decoded);
                    }
                }
            }
        }

        if self.tab == AppTab::Favicon && self.favicon_dirty {
            self.favicon_dirty = false;
            self.favicon_textures.clear();
            if let Some(img) = &self.preview_image {
                for sz in [16u32, 32, 48, 180, 192, 512] {
                    let resized = img.resize_exact(sz, sz, image::imageops::FilterType::Lanczos3);
                    let rgba = resized.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    let tex = ctx.load_texture(
                        format!("fav_{sz}"),
                        color_image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.favicon_textures.push((sz, tex));
                }
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            if self.tab == AppTab::Cutout {
                if let Some(orig_tex) = &self.preview_texture {
                    ui.columns(2, |cols| {
                        cols[0].vertical_centered(|ui| {
                            ui.label("원본 이미지");
                            let avail = ui.available_size();
                            let ts = orig_tex.size_vec2();
                            let sc = (avail.x / ts.x).min(avail.y / ts.y).min(1.0);
                            ui.image((orig_tex.id(), ts * sc));
                        });
                        cols[1].vertical_centered(|ui| {
                            ui.colored_label(
                                egui::Color32::from_rgb(56, 189, 248),
                                "투명 배경 결과 (AI Cutout)",
                            );
                            if let Some(res_tex) = &self.cutout_result_texture {
                                let avail = ui.available_size();
                                let ts = res_tex.size_vec2();
                                let sc = (avail.x / ts.x).min(avail.y / ts.y).min(1.0);
                                ui.image((res_tex.id(), ts * sc));
                            } else {
                                ui.add_space(40.0);
                                ui.label("우측 패널에서 '✂ AI 배경 제거 실행'을 클릭하세요.");
                            }
                        });
                    });
                    return;
                }
            }
            if self.tab == AppTab::Favicon && !self.favicon_textures.is_empty() {
                let meta_tags = "<link rel=\"icon\" type=\"image/png\" sizes=\"32x32\" href=\"/favicon-32x32.png\">\n<link rel=\"icon\" type=\"image/png\" sizes=\"16x16\" href=\"/favicon-16x16.png\">\n<link rel=\"apple-touch-icon\" sizes=\"180x180\" href=\"/apple-touch-icon.png\">";
                let specs = [
                    (16u32, "16x16", "Browser tab", "favicon-16x16.png"),
                    (32, "32x32", "Desktop icon", "favicon-32x32.png"),
                    (48, "48x48", "Windows icon", "favicon-48x48.png"),
                    (180, "180x180", "Apple Touch", "apple-touch-icon.png"),
                    (192, "192x192", "Android App", "android-chrome-192x192.png"),
                    (512, "512x512", "PWA Splash", "android-chrome-512x512.png"),
                ];
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("favicon_grid").num_columns(3).spacing([16.0, 16.0]).show(ui, |ui| {
                        for (idx, (sz, title, subtitle, filename)) in specs.iter().enumerate() {
                            ui.group(|ui| {
                                ui.set_min_size(egui::vec2(200.0, 140.0));
                                ui.vertical_centered(|ui| {
                                    if let Some((_, tex)) = self.favicon_textures.iter().find(|(s, _)| s == sz) {
                                        let disp = (*sz as f32).clamp(24.0, 64.0);
                                        ui.image((tex.id(), egui::vec2(disp, disp)));
                                    }
                                    ui.strong(*title);
                                    ui.weak(*subtitle);
                                    if ui.button("개별 저장").clicked() {
                                        if let Some(src) = &self.preview_image {
                                            if let Some(path) = rfd::FileDialog::new()
                                                .set_file_name(*filename)
                                                .add_filter("PNG", &["png"])
                                                .save_file()
                                            {
                                                let resized = src.resize_exact(*sz, *sz, image::imageops::FilterType::Lanczos3);
                                                match save_image(&resized, &path, OutputFormat::Png, 100) {
                                                    Ok(_) => self.status = format!("저장 완료: {filename}"),
                                                    Err(e) => self.status = e,
                                                }
                                            }
                                        }
                                    }
                                });
                            });
                            if (idx + 1) % 3 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                    ui.add_space(12.0);
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong("HTML Meta Tags");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("태그 복사").clicked() {
                                    if let Ok(mut cb) = arboard::Clipboard::new() {
                                        let _ = cb.set_text(meta_tags.to_string());
                                        self.status = "HTML Meta Tags가 클립보드에 복사되었습니다.".to_string();
                                    }
                                }
                            });
                        });
                        ui.monospace(meta_tags);
                    });
                });
                return;
            }
            if self.tab == AppTab::Compressor {
                if let (Some(orig_tex), Some(comp_tex)) = (&self.preview_texture, &self.compressed_preview_texture) {
                    let orig_kb = self.source_file_bytes as f64 / 1024.0;
                    let comp_kb = self.compressed_bytes.unwrap_or(0) as f64 / 1024.0;
                    let diff_pct = if self.source_file_bytes > 0 {
                        (comp_kb / orig_kb - 1.0) * 100.0
                    } else {
                        0.0
                    };
                    ui.columns(2, |cols| {
                        cols[0].vertical_centered(|ui| {
                            ui.horizontal(|ui| {
                                ui.label("현재 작업 이미지");
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(format!("{orig_kb:.1} KB"));
                                });
                            });
                            let avail = ui.available_size();
                            let ts = orig_tex.size_vec2();
                            let sc = (avail.x / ts.x).min(avail.y / ts.y).min(1.0);
                            ui.image((orig_tex.id(), ts * sc));
                        });
                        cols[1].vertical_centered(|ui| {
                            ui.horizontal(|ui| {
                                ui.colored_label(
                                    egui::Color32::from_rgb(74, 222, 128),
                                    format!("압축 결과 ({diff_pct:+.1}%)"),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(56, 189, 248),
                                        format!("{comp_kb:.1} KB"),
                                    );
                                });
                            });
                            let avail = ui.available_size();
                            let ts = comp_tex.size_vec2();
                            let sc = (avail.x / ts.x).min(avail.y / ts.y).min(1.0);
                            ui.image((comp_tex.id(), ts * sc));
                        });
                    });
                    return;
                }
            }
            if let Some(tex) = &self.preview_texture {
                let avail = ui.available_size();
                let tex_size = tex.size_vec2();
                let base_scale = (avail.x / tex_size.x).min(avail.y / tex_size.y).min(1.0);
                let zoom = if self.tab == AppTab::Viewer {
                    self.viewer_zoom
                } else {
                    1.0
                };
                let display_size = tex_size * base_scale * zoom;

                let (rect, response) = ui.allocate_exact_size(display_size, egui::Sense::click_and_drag());
                let draw_rect = if self.tab == AppTab::Viewer {
                    rect.translate(self.viewer_pan)
                } else {
                    rect
                };
                ui.put(draw_rect, egui::Image::new((tex.id(), display_size)));

                // Viewer mouse wheel zoom & drag pan
                if self.tab == AppTab::Viewer {
                    if response.dragged() {
                        self.viewer_pan += response.drag_delta();
                    }
                    if response.hovered() {
                        let scroll = ctx.input(|i| i.raw_scroll_delta.y);
                        if scroll != 0.0 {
                            let factor = if scroll > 0.0 { 1.1 } else { 0.9 };
                            self.viewer_zoom = (self.viewer_zoom * factor).clamp(0.1, 10.0);
                        }
                    }
                }

                // Paint editor drawing & annotation
                if self.tab == AppTab::Paint {
                    if let Some(canvas) = &mut self.paint_canvas {
                        let (cw_f, ch_f) = (canvas.width() as f32, canvas.height() as f32);
                        let to_img_pos = |pos: egui::Pos2| -> (i32, i32) {
                            let rel = pos - rect.min;
                            let px = ((rel.x / rect.width()) * cw_f).round() as i32;
                            let py = ((rel.y / rect.height()) * ch_f).round() as i32;
                            (px, py)
                        };
                        let to_screen_pos = |px: i32, py: i32| -> egui::Pos2 {
                            egui::pos2(
                                rect.min.x + (px as f32 / cw_f) * rect.width(),
                                rect.min.y + (py as f32 / ch_f) * rect.height(),
                            )
                        };

                        if response.drag_started() {
                            self.paint_undo.push(canvas.clone());
                            if self.paint_undo.len() > 20 {
                                self.paint_undo.remove(0);
                            }
                            self.paint_last_pos = None;
                            if let Some(pointer) = response.interact_pointer_pos() {
                                let p = to_img_pos(pointer);
                                self.paint_drag_start = Some(p);
                                self.paint_drag_curr = Some(p);
                            }
                        }

                        if response.dragged() {
                            if let Some(pointer) = response.interact_pointer_pos() {
                                let p = to_img_pos(pointer);
                                self.paint_drag_curr = Some(p);
                                if self.paint_tool == PaintTool::Pen {
                                    let (lx, ly) = self.paint_last_pos.unwrap_or(p);
                                    paint_line(canvas, lx, ly, p.0, p.1, self.paint_radius, Rgba(self.paint_color));
                                    self.paint_last_pos = Some(p);
                                    self.dirty = true;
                                }
                            }
                        }

                        // Live preview overlay for shape/mosaic/crop tools
                        if let (Some(s), Some(c)) = (self.paint_drag_start, self.paint_drag_curr) {
                            let sp = to_screen_pos(s.0, s.1);
                            let cp = to_screen_pos(c.0, c.1);
                            let c32 = egui::Color32::from_rgba_unmultiplied(
                                self.paint_color[0],
                                self.paint_color[1],
                                self.paint_color[2],
                                self.paint_color[3],
                            );
                            let stroke = egui::Stroke::new(self.paint_radius.max(1) as f32, c32);
                            match self.paint_tool {
                                PaintTool::Line | PaintTool::Arrow => {
                                    ui.painter().line_segment([sp, cp], stroke);
                                }
                                PaintTool::Rect => {
                                    ui.painter().rect_stroke(egui::Rect::from_two_pos(sp, cp), 0.0, stroke, egui::StrokeKind::Middle);
                                }
                                PaintTool::Circle => {
                                    let r = egui::Rect::from_two_pos(sp, cp);
                                    ui.painter().circle_stroke(r.center(), (r.width().max(r.height())) / 2.0, stroke);
                                }
                                PaintTool::Mosaic | PaintTool::Crop => {
                                    ui.painter().rect_stroke(
                                        egui::Rect::from_two_pos(sp, cp),
                                        0.0,
                                        egui::Stroke::new(2.0_f32, egui::Color32::YELLOW),
                                        egui::StrokeKind::Middle,
                                    );
                                }
                                _ => {}
                            }
                        }

                        if response.drag_stopped() {
                            if let (Some(s), Some(c)) = (self.paint_drag_start, self.paint_drag_curr) {
                                let color = Rgba(self.paint_color);
                                match self.paint_tool {
                                    PaintTool::Arrow => {
                                        paint_arrow(canvas, s.0, s.1, c.0, c.1, self.paint_radius, color);
                                        self.dirty = true;
                                    }
                                    PaintTool::Rect => {
                                        paint_rect(canvas, s.0, s.1, c.0, c.1, self.paint_radius, color);
                                        self.dirty = true;
                                    }
                                    PaintTool::Circle => {
                                        paint_ellipse(canvas, s.0, s.1, c.0, c.1, self.paint_radius, color);
                                        self.dirty = true;
                                    }
                                    PaintTool::Line => {
                                        paint_line(canvas, s.0, s.1, c.0, c.1, self.paint_radius, color);
                                        self.dirty = true;
                                    }
                                    PaintTool::Mosaic => {
                                        paint_mosaic(canvas, s.0, s.1, c.0, c.1, (self.paint_radius * 3).max(8));
                                        self.dirty = true;
                                    }
                                    PaintTool::Crop => {
                                        let lx = s.0.min(c.0).clamp(0, canvas.width() as i32 - 1) as u32;
                                        let ty = s.1.min(c.1).clamp(0, canvas.height() as i32 - 1) as u32;
                                        let rx = s.0.max(c.0).clamp(0, canvas.width() as i32) as u32;
                                        let by = s.1.max(c.1).clamp(0, canvas.height() as i32) as u32;
                                        let cw = rx.saturating_sub(lx).max(1);
                                        let ch = by.saturating_sub(ty).max(1);
                                        let cropped = DynamicImage::ImageRgba8(canvas.clone()).crop_imm(lx, ty, cw, ch).to_rgba8();
                                        *canvas = cropped;
                                        self.dirty = true;
                                        self.status = format!("영역 자르기 완료: {cw}x{ch}");
                                    }
                                    _ => {}
                                }
                            }
                            self.paint_last_pos = None;
                            self.paint_drag_start = None;
                            self.paint_drag_curr = None;
                        }

                        if response.clicked() && self.paint_tool == PaintTool::Text && !self.paint_text_input.is_empty() {
                            if let Some(pointer) = response.interact_pointer_pos() {
                                self.paint_undo.push(canvas.clone());
                                let p = to_img_pos(pointer);
                                let font_px = (self.paint_radius as f32 * 5.0).max(18.0);
                                paint_text(canvas, &self.paint_text_input, p.0, p.1, font_px, Rgba(self.paint_color));
                                self.dirty = true;
                                self.status = format!("텍스트 삽입: {}", self.paint_text_input);
                            }
                        }
                    }
                }

                // Cutout color picker on click
                if self.tab == AppTab::Cutout && response.clicked() {
                    if let Some(pointer) = response.interact_pointer_pos() {
                        if let Some(src) = &self.source_image {
                            let rgba = src.to_rgba8();
                            let rel = pointer - rect.min;
                            let px = ((rel.x / rect.width()) * rgba.width() as f32)
                                .clamp(0.0, (rgba.width().saturating_sub(1)) as f32)
                                as u32;
                            let py = ((rel.y / rect.height()) * rgba.height() as f32)
                                .clamp(0.0, (rgba.height().saturating_sub(1)) as f32)
                                as u32;
                            let p = rgba.get_pixel(px, py);
                            self.cutout_picked_rgb = Some([p[0], p[1], p[2]]);
                        }
                    }
                }
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label(lang.central_prompt());
                });
            }
        });
    }
}
