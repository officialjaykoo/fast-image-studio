use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::imageops::FilterType;
use image::{DynamicImage, ImageEncoder, ImageFormat, Rgba, RgbaImage};
use rayon::prelude::*;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufWriter, Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tract_onnx::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Png,
    Jpeg,
    WebP,
    Bmp,
    Gif,
    Ico,
    Tiff,
}

impl OutputFormat {
    pub const ALL: &'static [OutputFormat] = &[
        OutputFormat::Png,
        OutputFormat::Jpeg,
        OutputFormat::WebP,
        OutputFormat::Bmp,
        OutputFormat::Gif,
        OutputFormat::Ico,
        OutputFormat::Tiff,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::WebP => "WebP",
            Self::Bmp => "BMP",
            Self::Gif => "GIF",
            Self::Ico => "ICO",
            Self::Tiff => "TIFF",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::WebP => "webp",
            Self::Bmp => "bmp",
            Self::Gif => "gif",
            Self::Ico => "ico",
            Self::Tiff => "tiff",
        }
    }

    pub fn supports_quality(self) -> bool {
        matches!(self, Self::Jpeg | Self::WebP)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeFilter {
    Nearest,
    Triangle,
    CatmullRom,
    Gaussian,
    Lanczos3,
}

impl ResizeFilter {
    pub const ALL: &'static [ResizeFilter] = &[
        ResizeFilter::Lanczos3,
        ResizeFilter::CatmullRom,
        ResizeFilter::Triangle,
        ResizeFilter::Gaussian,
        ResizeFilter::Nearest,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Nearest => "Nearest (Fastest)",
            Self::Triangle => "Bilinear",
            Self::CatmullRom => "Bicubic (Catmull-Rom)",
            Self::Gaussian => "Gaussian",
            Self::Lanczos3 => "Lanczos3 (Best)",
        }
    }

    pub fn to_image_filter(self) -> FilterType {
        match self {
            Self::Nearest => FilterType::Nearest,
            Self::Triangle => FilterType::Triangle,
            Self::CatmullRom => FilterType::CatmullRom,
            Self::Gaussian => FilterType::Gaussian,
            Self::Lanczos3 => FilterType::Lanczos3,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TransformOptions {
    pub resize_enabled: bool,
    pub target_width: u32,
    pub target_height: u32,
    pub filter: ResizeFilter,

    pub crop_enabled: bool,
    pub crop_x: u32,
    pub crop_y: u32,
    pub crop_w: u32,
    pub crop_h: u32,

    pub rotate_deg: u16, // 0, 90, 180, 270
    pub flip_h: bool,
    pub flip_v: bool,
    pub grayscale: bool,
    pub invert: bool,

    pub format: OutputFormat,
    pub quality: u8, // 1..=100 for JPEG
}

impl Default for TransformOptions {
    fn default() -> Self {
        Self {
            resize_enabled: false,
            target_width: 0,
            target_height: 0,
            filter: ResizeFilter::Lanczos3,
            crop_enabled: false,
            crop_x: 0,
            crop_y: 0,
            crop_w: 0,
            crop_h: 0,
            rotate_deg: 0,
            flip_h: false,
            flip_v: false,
            grayscale: false,
            invert: false,
            format: OutputFormat::Png,
            quality: 90,
        }
    }
}

pub fn apply_transforms(img: &DynamicImage, opts: &TransformOptions) -> DynamicImage {
    let mut out = img.clone();

    if opts.crop_enabled && opts.crop_w > 0 && opts.crop_h > 0 {
        let max_x = out.width().saturating_sub(1);
        let max_y = out.height().saturating_sub(1);
        let x = opts.crop_x.min(max_x);
        let y = opts.crop_y.min(max_y);
        let w = opts.crop_w.min(out.width().saturating_sub(x)).max(1);
        let h = opts.crop_h.min(out.height().saturating_sub(y)).max(1);
        out = out.crop_imm(x, y, w, h);
    }

    match opts.rotate_deg % 360 {
        90 => out = out.rotate90(),
        180 => out = out.rotate180(),
        270 => out = out.rotate270(),
        _ => {}
    }

    if opts.flip_h {
        out = out.fliph();
    }
    if opts.flip_v {
        out = out.flipv();
    }
    if opts.grayscale {
        out = out.grayscale();
    }
    if opts.invert {
        out.invert();
    }

    if opts.resize_enabled && opts.target_width > 0 && opts.target_height > 0 {
        if out.width() != opts.target_width || out.height() != opts.target_height {
            out = out.resize_exact(
                opts.target_width,
                opts.target_height,
                opts.filter.to_image_filter(),
            );
        }
    }

    out
}

pub fn encode_to_memory(
    img: &DynamicImage,
    format: OutputFormat,
    quality: u8,
) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let mut writer = Cursor::new(&mut buf);

    match format {
        OutputFormat::Png => {
            let rgba = img.to_rgba8();
            let encoder = PngEncoder::new_with_quality(
                &mut writer,
                CompressionType::Best,
                PngFilterType::Adaptive,
            );
            encoder
                .write_image(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(|e| format!("PNG encode error: {e}"))?;
        }
        OutputFormat::Jpeg => {
            let rgb = img.to_rgb8();
            let mut encoder = JpegEncoder::new_with_quality(&mut writer, quality.clamp(1, 100));
            encoder
                .encode(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .map_err(|e| format!("JPEG encode error: {e}"))?;
        }
        OutputFormat::WebP => {
            let rgba = img.to_rgba8();
            let encoder = webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height());
            let webp_data = encoder.encode(quality.clamp(1, 100) as f32);
            buf.extend_from_slice(&webp_data);
        }
        OutputFormat::Bmp => {
            img.write_to(&mut writer, ImageFormat::Bmp)
                .map_err(|e| format!("BMP encode error: {e}"))?;
        }
        OutputFormat::Gif => {
            img.write_to(&mut writer, ImageFormat::Gif)
                .map_err(|e| format!("GIF encode error: {e}"))?;
        }
        OutputFormat::Ico => {
            let resized = if img.width() > 256 || img.height() > 256 {
                img.resize_exact(256, 256, FilterType::Lanczos3)
            } else {
                img.clone()
            };
            resized
                .write_to(&mut writer, ImageFormat::Ico)
                .map_err(|e| format!("ICO encode error: {e}"))?;
        }
        OutputFormat::Tiff => {
            img.write_to(&mut writer, ImageFormat::Tiff)
                .map_err(|e| format!("TIFF encode error: {e}"))?;
        }
    }

    Ok(buf)
}

pub fn save_image(
    img: &DynamicImage,
    path: &Path,
    format: OutputFormat,
    quality: u8,
) -> Result<u64, String> {
    let bytes = encode_to_memory(img, format, quality)?;
    std::fs::write(path, &bytes).map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
    Ok(bytes.len() as u64)
}

#[derive(Debug)]
pub struct BatchResult {
    pub succeeded: usize,
    pub failed: Vec<(PathBuf, String)>,
    pub elapsed_ms: u128,
}

pub fn batch_process(
    inputs: &[PathBuf],
    output_dir: &Path,
    opts: &TransformOptions,
) -> BatchResult {
    let start = Instant::now();
    let results: Vec<Result<(), (PathBuf, String)>> = inputs
        .par_iter()
        .map(|input_path| {
            let img = image::open(input_path)
                .map_err(|e| (input_path.clone(), format!("Open failed: {e}")))?;
            let transformed = apply_transforms(&img, opts);
            let stem = input_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("output");
            let out_path = output_dir.join(format!("{stem}.{}", opts.format.extension()));
            save_image(&transformed, &out_path, opts.format, opts.quality)
                .map(|_| ())
                .map_err(|e| (input_path.clone(), e))
        })
        .collect();

    let mut succeeded = 0;
    let mut failed = Vec::new();
    for r in results {
        match r {
            Ok(()) => succeeded += 1,
            Err(e) => failed.push(e),
        }
    }

    BatchResult {
        succeeded,
        failed,
        elapsed_ms: start.elapsed().as_millis(),
    }
}

/// Smart background removal (flood-fill from borders + color distance + edge feathering)
pub fn remove_background(
    img: &DynamicImage,
    target_rgb: Option<[u8; 3]>,
    tolerance: f32,
    feather: f32,
    edge_flood_only: bool,
) -> DynamicImage {
    let mut rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return DynamicImage::ImageRgba8(rgba);
    }

    // Determine background color: either user-picked or average of 4 corners
    let bg = target_rgb.unwrap_or_else(|| {
        let corners = [
            rgba.get_pixel(0, 0),
            rgba.get_pixel(w - 1, 0),
            rgba.get_pixel(0, h - 1),
            rgba.get_pixel(w - 1, h - 1),
        ];
        let r = (corners.iter().map(|p| p[0] as u32).sum::<u32>() / 4) as u8;
        let g = (corners.iter().map(|p| p[1] as u32).sum::<u32>() / 4) as u8;
        let b = (corners.iter().map(|p| p[2] as u32).sum::<u32>() / 4) as u8;
        [r, g, b]
    });

    let color_dist = |p: &Rgba<u8>| -> f32 {
        let dr = p[0] as f32 - bg[0] as f32;
        let dg = p[1] as f32 - bg[1] as f32;
        let db = p[2] as f32 - bg[2] as f32;
        (dr * dr + dg * dg + db * db).sqrt()
    };

    let max_dist = tolerance.max(1.0);
    let feather_range = feather.max(0.0);

    if edge_flood_only {
        let mut visited = vec![false; (w * h) as usize];
        let mut queue = VecDeque::new();

        for x in 0..w {
            queue.push_back((x, 0));
            queue.push_back((x, h - 1));
        }
        for y in 0..h {
            queue.push_back((0, y));
            queue.push_back((w - 1, y));
        }

        while let Some((x, y)) = queue.pop_front() {
            let idx = (y * w + x) as usize;
            if visited[idx] {
                continue;
            }
            visited[idx] = true;

            let p = rgba.get_pixel_mut(x, y);
            let d = color_dist(p);
            if d <= max_dist {
                p[3] = 0;
                if x > 0 {
                    queue.push_back((x - 1, y));
                }
                if x + 1 < w {
                    queue.push_back((x + 1, y));
                }
                if y > 0 {
                    queue.push_back((x, y - 1));
                }
                if y + 1 < h {
                    queue.push_back((x, y + 1));
                }
            } else if feather_range > 0.0 && d <= max_dist + feather_range {
                let alpha_ratio = (d - max_dist) / feather_range;
                p[3] = ((p[3] as f32) * alpha_ratio).round().clamp(0.0, 255.0) as u8;
            }
        }
    } else {
        for p in rgba.pixels_mut() {
            let d = color_dist(p);
            if d <= max_dist {
                p[3] = 0;
            } else if feather_range > 0.0 && d <= max_dist + feather_range {
                let alpha_ratio = (d - max_dist) / feather_range;
                p[3] = ((p[3] as f32) * alpha_ratio).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    DynamicImage::ImageRgba8(rgba)
}

pub fn get_default_model_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("u2netp.onnx")))
        .unwrap_or_else(|| PathBuf::from("u2netp.onnx"))
}

pub fn check_model_info(custom: Option<&Path>) -> (bool, u64, PathBuf) {
    let p = custom
        .map(|p| p.to_path_buf())
        .unwrap_or_else(get_default_model_path);
    if p.exists() {
        let sz = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        (true, sz, p)
    } else {
        (false, 0, p)
    }
}

pub fn download_ai_model() -> Result<u64, String> {
    let model_path = get_default_model_path();
    let url = "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx";
    let resp = ureq::get(url)
        .call()
        .map_err(|e| format!("모델 다운로드 실패 ({url}): {e}"))?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(50 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("데이터 수신 실패: {e}"))?;
    std::fs::write(&model_path, &bytes)
        .map_err(|e| format!("파일 저장 실패 ({}): {e}", model_path.display()))?;
    Ok(bytes.len() as u64)
}

/// Real AI Background Removal using U2Netp ONNX model via pure-Rust tract-onnx
pub fn ai_remove_background(img: &DynamicImage, custom_model: Option<&Path>) -> Result<DynamicImage, String> {
    let model_path = custom_model
        .map(|p| p.to_path_buf())
        .unwrap_or_else(get_default_model_path);

    if !model_path.exists() {
        download_ai_model()?;
    }

    let model = tract_onnx::onnx()
        .model_for_path(&model_path)
        .map_err(|e| {
            let mut s = format!("ONNX load error: {e}");
            for cause in e.chain() {
                s.push_str(&format!("\n  Caused by: {cause}"));
            }
            s
        })?
        .with_input_fact(0, f32::fact([1, 3, 320, 320]).into())
        .map_err(|e| format!("ONNX input fact error: {e}"))?
        .into_optimized()
        .map_err(|e| format!("ONNX optimize error: {e}"))?
        .into_runnable()
        .map_err(|e| format!("ONNX runnable error: {e}"))?;

    let resized = img.resize_exact(320, 320, FilterType::Triangle).to_rgb8();
    let mean = [0.485_f32, 0.456, 0.406];
    let std_dev = [0.229_f32, 0.224, 0.225];

    let input = tract_ndarray::Array4::from_shape_fn((1, 3, 320, 320), |(_, c, y, x)| {
        let p = resized.get_pixel(x as u32, y as u32)[c] as f32 / 255.0;
        (p - mean[c]) / std_dev[c]
    });

    let result = model
        .run(tvec!(input.into_tensor().into()))
        .map_err(|e| format!("ONNX inference error: {e}"))?;

    let output = result[0]
        .to_array_view::<f32>()
        .map_err(|e| format!("ONNX output error: {e}"))?;

    let mut min_v = f32::MAX;
    let mut max_v = f32::MIN;
    for &v in output.iter() {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    let range = (max_v - min_v).max(1e-6);

    let mut mask_320 = image::GrayImage::new(320, 320);
    for y in 0..320 {
        for x in 0..320 {
            let v = output[[0, 0, y, x]];
            let norm = ((v - min_v) / range * 255.0).clamp(0.0, 255.0) as u8;
            mask_320.put_pixel(x as u32, y as u32, image::Luma([norm]));
        }
    }

    let (orig_w, orig_h) = (img.width(), img.height());
    let mask_full =
        image::imageops::resize(&mask_320, orig_w, orig_h, FilterType::CatmullRom);

    let mut out_rgba = img.to_rgba8();
    for y in 0..orig_h {
        for x in 0..orig_w {
            let a = mask_full.get_pixel(x, y)[0];
            out_rgba.get_pixel_mut(x, y)[3] = a;
        }
    }

    Ok(DynamicImage::ImageRgba8(out_rgba))
}

/// Export a full Favicon package (.ico + standard PNG sizes) to a directory
pub fn export_favicon_pack(img: &DynamicImage, out_dir: &Path) -> Result<Vec<String>, String> {
    let mut created = Vec::new();

    // 1. favicon.ico (64x64 or 32x32)
    let ico_img = img.resize_exact(64, 64, FilterType::Lanczos3);
    let ico_path = out_dir.join("favicon.ico");
    let file = File::create(&ico_path).map_err(|e| format!("Failed to create favicon.ico: {e}"))?;
    let mut writer = BufWriter::new(file);
    ico_img
        .write_to(&mut writer, ImageFormat::Ico)
        .map_err(|e| format!("ICO write error: {e}"))?;
    created.push("favicon.ico".to_string());

    // 2. Standard PNG sizes
    let sizes = [
        ("favicon-16x16.png", 16),
        ("favicon-32x32.png", 32),
        ("favicon-48x48.png", 48),
        ("apple-touch-icon.png", 180),
        ("android-chrome-192x192.png", 192),
        ("android-chrome-512x512.png", 512),
    ];

    for (name, size) in sizes {
        let resized = img.resize_exact(size, size, FilterType::Lanczos3);
        let path = out_dir.join(name);
        save_image(&resized, &path, OutputFormat::Png, 100)?;
        created.push(name.to_string());
    }

    Ok(created)
}

/// Paint helper: draw a filled circle on an RgbaImage
pub fn paint_disc(img: &mut RgbaImage, cx: i32, cy: i32, radius: i32, color: Rgba<u8>) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let r2 = radius * radius;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy <= r2 {
                let x = cx + dx;
                let y = cy + dy;
                if x >= 0 && x < w && y >= 0 && y < h {
                    img.put_pixel(x as u32, y as u32, color);
                }
            }
        }
    }
}

/// Paint helper: draw a line between two points with thickness
pub fn paint_line(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: i32,
    color: Rgba<u8>,
) {
    let steps = ((x1 - x0).abs().max((y1 - y0).abs())).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
        let y = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
        paint_disc(img, x, y, radius, color);
    }
}

/// Paint helper: draw a rectangle outline
pub fn paint_rect(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: i32,
    color: Rgba<u8>,
) {
    let (lx, rx) = (x0.min(x1), x0.max(x1));
    let (ty, by) = (y0.min(y1), y0.max(y1));
    paint_line(img, lx, ty, rx, ty, radius, color);
    paint_line(img, rx, ty, rx, by, radius, color);
    paint_line(img, rx, by, lx, by, radius, color);
    paint_line(img, lx, by, lx, ty, radius, color);
}

/// Paint helper: draw an ellipse outline
pub fn paint_ellipse(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: i32,
    color: Rgba<u8>,
) {
    let cx = (x0 + x1) as f32 / 2.0;
    let cy = (y0 + y1) as f32 / 2.0;
    let rx = ((x1 - x0).abs() as f32 / 2.0).max(1.0);
    let ry = ((y1 - y0).abs() as f32 / 2.0).max(1.0);
    let steps = ((rx + ry) * 3.14).ceil() as i32;
    let steps = steps.max(32);
    for i in 0..steps {
        let angle = (i as f32 / steps as f32) * std::f32::consts::TAU;
        let x = (cx + rx * angle.cos()).round() as i32;
        let y = (cy + ry * angle.sin()).round() as i32;
        paint_disc(img, x, y, radius, color);
    }
}

/// Paint helper: draw an arrow from (x0, y0) to (x1, y1)
pub fn paint_arrow(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: i32,
    color: Rgba<u8>,
) {
    paint_line(img, x0, y0, x1, y1, radius, color);
    let dx = (x1 - x0) as f32;
    let dy = (y1 - y0) as f32;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 2.0 {
        return;
    }
    let angle = dy.atan2(dx);
    let head_len = (radius as f32 * 4.5).clamp(12.0, 48.0);
    let spread = 0.45_f32;
    let wx1 = x1 as f32 - head_len * (angle - spread).cos();
    let wy1 = y1 as f32 - head_len * (angle - spread).sin();
    let wx2 = x1 as f32 - head_len * (angle + spread).cos();
    let wy2 = y1 as f32 - head_len * (angle + spread).sin();
    paint_line(img, x1, y1, wx1.round() as i32, wy1.round() as i32, radius, color);
    paint_line(img, x1, y1, wx2.round() as i32, wy2.round() as i32, radius, color);
}

/// Paint helper: apply mosaic (pixelation) to a rectangular region
pub fn paint_mosaic(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    block_size: i32,
) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let lx = x0.min(x1).clamp(0, w.saturating_sub(1));
    let rx = x0.max(x1).clamp(0, w);
    let ty = y0.min(y1).clamp(0, h.saturating_sub(1));
    let by = y0.max(y1).clamp(0, h);
    let bs = block_size.max(4);

    let mut y = ty;
    while y < by {
        let mut x = lx;
        while x < rx {
            let bw = (rx - x).min(bs);
            let bh = (by - y).min(bs);
            let mut sum = [0u64; 4];
            let mut count = 0u64;
            for py in y..(y + bh) {
                for px in x..(x + bw) {
                    let p = img.get_pixel(px as u32, py as u32);
                    sum[0] += p[0] as u64;
                    sum[1] += p[1] as u64;
                    sum[2] += p[2] as u64;
                    sum[3] += p[3] as u64;
                    count += 1;
                }
            }
            if count > 0 {
                let avg = Rgba([
                    (sum[0] / count) as u8,
                    (sum[1] / count) as u8,
                    (sum[2] / count) as u8,
                    (sum[3] / count) as u8,
                ]);
                for py in y..(y + bh) {
                    for px in x..(x + bw) {
                        img.put_pixel(px as u32, py as u32, avg);
                    }
                }
            }
            x += bs;
        }
        y += bs;
    }
}

/// Paint helper: rasterize real anti-aliased text onto an RgbaImage using ab_glyph
pub fn paint_text(
    img: &mut RgbaImage,
    text: &str,
    x: i32,
    y: i32,
    size_px: f32,
    color: Rgba<u8>,
) {
    use ab_glyph::{Font, FontArc, PxScale, ScaleFont};

    let font_bytes = std::fs::read("C:\\Windows\\Fonts\\malgun.ttf")
        .or_else(|_| std::fs::read("C:\\Windows\\Fonts\\arial.ttf"));
    let Ok(bytes) = font_bytes else {
        return;
    };
    let Ok(font) = FontArc::try_from_vec(bytes) else {
        return;
    };

    let scale = PxScale::from(size_px.max(12.0));
    let scaled_font = font.as_scaled(scale);
    let mut cursor_x = x as f32;
    let baseline_y = y as f32 + scaled_font.ascent();
    let (w, h) = (img.width() as i32, img.height() as i32);

    for ch in text.chars() {
        let glyph_id = font.glyph_id(ch);
        let glyph = glyph_id.with_scale_and_position(scale, ab_glyph::point(cursor_x, baseline_y));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, coverage| {
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px >= 0 && px < w && py >= 0 && py < h && coverage > 0.01 {
                    let dst = img.get_pixel_mut(px as u32, py as u32);
                    let a = (coverage * (color[3] as f32 / 255.0)).clamp(0.0, 1.0);
                    let inv = 1.0 - a;
                    dst[0] = (color[0] as f32 * a + dst[0] as f32 * inv).round() as u8;
                    dst[1] = (color[1] as f32 * a + dst[1] as f32 * inv).round() as u8;
                    dst[2] = (color[2] as f32 * a + dst[2] as f32 * inv).round() as u8;
                    dst[3] = dst[3].max((a * 255.0).round() as u8);
                }
            });
        }
        cursor_x += scaled_font.h_advance(glyph_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GenericImageView, ImageBuffer, Rgba};

    #[test]
    fn test_resize_and_rotate() {
        let buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(100, 50, Rgba([255, 0, 0, 255]));
        let img = DynamicImage::ImageRgba8(buf);

        let mut opts = TransformOptions::default();
        opts.rotate_deg = 90;
        opts.resize_enabled = true;
        opts.target_width = 25;
        opts.target_height = 50;

        let out = apply_transforms(&img, &opts);
        assert_eq!(out.width(), 25);
        assert_eq!(out.height(), 50);
    }

    #[test]
    fn test_crop_clamps_to_bounds() {
        let buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(40, 40, Rgba([0, 255, 0, 255]));
        let img = DynamicImage::ImageRgba8(buf);

        let mut opts = TransformOptions::default();
        opts.crop_enabled = true;
        opts.crop_x = 30;
        opts.crop_y = 30;
        opts.crop_w = 100;
        opts.crop_h = 100;

        let out = apply_transforms(&img, &opts);
        assert_eq!(out.width(), 10);
        assert_eq!(out.height(), 10);
    }

    #[test]
    fn test_ai_remove_background() {
        let buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(64, 64, Rgba([255, 100, 50, 255]));
        let img = DynamicImage::ImageRgba8(buf);
        let res = ai_remove_background(&img, None);
        println!("AI cutout result: {:?}", res.is_ok());
        if let Err(e) = &res {
            println!("AI cutout error: {e}");
        }
        assert!(res.is_ok());
    }

    #[test]
    fn test_remove_background_corners() {
        let mut buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(20, 20, Rgba([255, 255, 255, 255]));
        // Draw a red square in the center
        for y in 6..14 {
            for x in 6..14 {
                buf.put_pixel(x, y, Rgba([255, 0, 0, 255]));
            }
        }
        let img = DynamicImage::ImageRgba8(buf);
        let out = remove_background(&img, None, 20.0, 0.0, true);
        assert_eq!(out.get_pixel(0, 0)[3], 0);
        assert_eq!(out.get_pixel(10, 10)[3], 255);
    }
}
