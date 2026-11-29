use eframe::egui;
use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    Ko,
    En,
    Zh,
    Ja,
    Es,
    Fr,
    De,
    It,
}

impl Language {
    pub const ALL: &'static [Language] = &[
        Language::Ko,
        Language::En,
        Language::Zh,
        Language::Ja,
        Language::Es,
        Language::Fr,
        Language::De,
        Language::It,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Ko => "한국어",
            Self::En => "English",
            Self::Zh => "简体中文",
            Self::Ja => "日本語",
            Self::Es => "Español",
            Self::Fr => "Français",
            Self::De => "Deutsch",
            Self::It => "Italiano",
        }
    }

    pub fn app_title(self) -> &'static str {
        match self {
            Self::Ko => "⚡ Fast Image Studio",
            Self::En => "⚡ Fast Image Studio",
            Self::Zh => "⚡ Fast Image Studio",
            Self::Ja => "⚡ Fast Image Studio",
            Self::Es => "⚡ Fast Image Studio",
            Self::Fr => "⚡ Fast Image Studio",
            Self::De => "⚡ Fast Image Studio",
            Self::It => "⚡ Fast Image Studio",
        }
    }

    // 6 Major Tabs
    pub fn tab_viewer(self) -> &'static str {
        match self {
            Self::Ko => "👁 빠른 뷰어",
            Self::En => "👁 Fast Viewer",
            Self::Zh => "👁 快速查看器",
            Self::Ja => "👁 高速ビューア",
            Self::Es => "👁 Visor Rápido",
            Self::Fr => "👁 Visionneuse",
            Self::De => "👁 Schnellansicht",
            Self::It => "👁 Visualizzatore",
        }
    }

    pub fn tab_paint(self) -> &'static str {
        match self {
            Self::Ko => "🎨 그림판 편집",
            Self::En => "🎨 Paint Editor",
            Self::Zh => "🎨 画图编辑",
            Self::Ja => "🎨 ペイント編集",
            Self::Es => "🎨 Editor Pintura",
            Self::Fr => "🎨 Éditeur Dessin",
            Self::De => "🎨 Mal-Editor",
            Self::It => "🎨 Editor Pittura",
        }
    }

    pub fn tab_resizer(self) -> &'static str {
        match self {
            Self::Ko => "📐 리사이저",
            Self::En => "📐 Resizer",
            Self::Zh => "📐 调整大小",
            Self::Ja => "📐 リサイザー",
            Self::Es => "📐 Redimensionar",
            Self::Fr => "📐 Redimensionner",
            Self::De => "📐 Größe ändern",
            Self::It => "📐 Ridimensiona",
        }
    }

    pub fn tab_compressor(self) -> &'static str {
        match self {
            Self::Ko => "🗜 압축기",
            Self::En => "🗜 Compressor",
            Self::Zh => "🗜 压缩器",
            Self::Ja => "🗜 圧縮ツール",
            Self::Es => "🗜 Compresor",
            Self::Fr => "🗜 Compresseur",
            Self::De => "🗜 Kompressor",
            Self::It => "🗜 Compressore",
        }
    }

    pub fn tab_cutout(self) -> &'static str {
        match self {
            Self::Ko => "✂ AI 누끼",
            Self::En => "✂ AI Cutout",
            Self::Zh => "✂ AI 抠图",
            Self::Ja => "✂ AI 背景切り抜き",
            Self::Es => "✂ Recorte IA",
            Self::Fr => "✂ Détourage IA",
            Self::De => "✂ KI-Freisteller",
            Self::It => "✂ Scontorno IA",
        }
    }

    pub fn tab_favicon(self) -> &'static str {
        match self {
            Self::Ko => "⭐ 아이콘",
            Self::En => "⭐ Icon Maker",
            Self::Zh => "⭐ 图标制作",
            Self::Ja => "⭐ アイコン作成",
            Self::Es => "⭐ Creador Iconos",
            Self::Fr => "⭐ Créateur d'icônes",
            Self::De => "⭐ Icon-Maker",
            Self::It => "⭐ Crea Icone",
        }
    }

    pub fn open(self) -> &'static str {
        match self {
            Self::Ko => "📂 열기",
            Self::En => "📂 Open",
            Self::Zh => "📂 打开",
            Self::Ja => "📂 開く",
            Self::Es => "📂 Abrir",
            Self::Fr => "📂 Ouvrir",
            Self::De => "📂 Öffnen",
            Self::It => "📂 Apri",
        }
    }

    pub fn batch_open(self) -> &'static str {
        match self {
            Self::Ko => "📚 일괄 열기",
            Self::En => "📚 Batch Open",
            Self::Zh => "📚 批量打开",
            Self::Ja => "📚 一括開く",
            Self::Es => "📚 Abrir lote",
            Self::Fr => "📚 Ouvrir lot",
            Self::De => "📚 Stapel öffnen",
            Self::It => "📚 Apri batch",
        }
    }

    pub fn paste(self) -> &'static str {
        match self {
            Self::Ko => "📋 붙여넣기",
            Self::En => "📋 Paste",
            Self::Zh => "📋 粘贴",
            Self::Ja => "📋 貼り付け",
            Self::Es => "📋 Pegar",
            Self::Fr => "📋 Coller",
            Self::De => "📋 Einfügen",
            Self::It => "📋 Incolla",
        }
    }

    pub fn copy(self) -> &'static str {
        match self {
            Self::Ko => "📄 복사",
            Self::En => "📄 Copy",
            Self::Zh => "📄 复制",
            Self::Ja => "📄 コピー",
            Self::Es => "📄 Copiar",
            Self::Fr => "📄 Copier",
            Self::De => "📄 Kopieren",
            Self::It => "📄 Copia",
        }
    }

    pub fn save_as(self) -> &'static str {
        match self {
            Self::Ko => "💾 저장",
            Self::En => "💾 Save As",
            Self::Zh => "💾 另存为",
            Self::Ja => "💾 保存",
            Self::Es => "💾 Guardar como",
            Self::Fr => "💾 Enregistrer sous",
            Self::De => "💾 Speichern unter",
            Self::It => "💾 Salva con nome",
        }
    }

    pub fn batch_export(self, count: usize) -> String {
        match self {
            Self::Ko => format!("🚀 일괄 내보내기 ({count})"),
            Self::En => format!("🚀 Batch Export ({count})"),
            Self::Zh => format!("🚀 批量导出 ({count})"),
            Self::Ja => format!("🚀 一括エクスポート ({count})"),
            Self::Es => format!("🚀 Exportar lote ({count})"),
            Self::Fr => format!("🚀 Exporter le lot ({count})"),
            Self::De => format!("🚀 Stapel exportieren ({count})"),
            Self::It => format!("🚀 Esporta batch ({count})"),
        }
    }

    pub fn lock_aspect(self) -> &'static str {
        match self {
            Self::Ko => "비율 고정",
            Self::En => "Lock aspect ratio",
            Self::Zh => "锁定纵横比",
            Self::Ja => "縦横比を固定",
            Self::Es => "Bloquear proporción",
            Self::Fr => "Conserver le ratio",
            Self::De => "Seitenverhältnis sperren",
            Self::It => "Blocca proporzioni",
        }
    }

    pub fn width_label(self) -> &'static str {
        match self {
            Self::Ko => "가로(W):",
            Self::En => "W:",
            Self::Zh => "宽(W):",
            Self::Ja => "幅(W):",
            Self::Es => "Ancho:",
            Self::Fr => "Largeur:",
            Self::De => "Breite:",
            Self::It => "Larghezza:",
        }
    }

    pub fn height_label(self) -> &'static str {
        match self {
            Self::Ko => "세로(H):",
            Self::En => "H:",
            Self::Zh => "高(H):",
            Self::Ja => "高さ(H):",
            Self::Es => "Alto:",
            Self::Fr => "Hauteur:",
            Self::De => "Höhe:",
            Self::It => "Altezza:",
        }
    }

    pub fn filter_label(self) -> &'static str {
        match self {
            Self::Ko => "알고리즘 필터",
            Self::En => "Filter",
            Self::Zh => "插值算法",
            Self::Ja => "補間フィルター",
            Self::Es => "Filtro",
            Self::Fr => "Filtre",
            Self::De => "Filter",
            Self::It => "Filtro",
        }
    }

    pub fn crop(self) -> &'static str {
        match self {
            Self::Ko => "자르기 (Crop)",
            Self::En => "Crop",
            Self::Zh => "裁剪 (Crop)",
            Self::Ja => "切り抜き (Crop)",
            Self::Es => "Recortar",
            Self::Fr => "Rogner",
            Self::De => "Zuschneiden",
            Self::It => "Ritaglia",
        }
    }

    pub fn flip_h(self) -> &'static str {
        match self {
            Self::Ko => "좌우 반전",
            Self::En => "Flip Horizontal",
            Self::Zh => "水平翻转",
            Self::Ja => "左右反転",
            Self::Es => "Volteo horizontal",
            Self::Fr => "Retournement horizontal",
            Self::De => "Horizontal spiegeln",
            Self::It => "Capovolgi orizzontalmente",
        }
    }

    pub fn flip_v(self) -> &'static str {
        match self {
            Self::Ko => "상하 반전",
            Self::En => "Flip Vertical",
            Self::Zh => "垂直翻转",
            Self::Ja => "上下反転",
            Self::Es => "Volteo vertical",
            Self::Fr => "Retournement vertical",
            Self::De => "Vertikal spiegeln",
            Self::It => "Capovolgi verticalmente",
        }
    }

    pub fn grayscale(self) -> &'static str {
        match self {
            Self::Ko => "흑백 변환",
            Self::En => "Grayscale",
            Self::Zh => "灰度模式",
            Self::Ja => "グレースケール",
            Self::Es => "Escala de grises",
            Self::Fr => "Niveaux de gris",
            Self::De => "Graustufen",
            Self::It => "Scala di grigi",
        }
    }

    pub fn invert(self) -> &'static str {
        match self {
            Self::Ko => "색상 반전",
            Self::En => "Invert Colors",
            Self::Zh => "反转颜色",
            Self::Ja => "色相反転",
            Self::Es => "Invertir colores",
            Self::Fr => "Inverser les couleurs",
            Self::De => "Farben invertieren",
            Self::It => "Inverti colori",
        }
    }

    pub fn format_label(self) -> &'static str {
        match self {
            Self::Ko => "포맷",
            Self::En => "Format",
            Self::Zh => "格式",
            Self::Ja => "フォーマット",
            Self::Es => "Formato",
            Self::Fr => "Format",
            Self::De => "Format",
            Self::It => "Formato",
        }
    }

    pub fn quality_label(self) -> &'static str {
        match self {
            Self::Ko => "품질",
            Self::En => "Quality",
            Self::Zh => "质量",
            Self::Ja => "品質",
            Self::Es => "Calidad",
            Self::Fr => "Qualité",
            Self::De => "Qualität",
            Self::It => "Qualità",
        }
    }

    pub fn default_status(self) -> &'static str {
        match self {
            Self::Ko => "이미지를 드래그하여 놓거나 열기, 또는 클립보드 붙여넣기(Ctrl+V)를 사용하세요.",
            Self::En => "Drop an image, open a file, or paste from clipboard (Ctrl+V)",
            Self::Zh => "拖放图像、打开文件或从剪贴板粘贴 (Ctrl+V)",
            Self::Ja => "画像をドラッグ＆ドロップするか、開くまたはクリップボードから貼り付け (Ctrl+V)",
            Self::Es => "Arrastre una imagen, abra un archivo o pegue desde el portapapeles (Ctrl+V)",
            Self::Fr => "Déposez une image, ouvrez un fichier ou collez depuis le presse-papiers (Ctrl+V)",
            Self::De => "Bild hierher ziehen, Datei öffnen oder aus der Zwischenablage einfügen (Strg+V)",
            Self::It => "Trascina un'immagine, apri un file o incolla dagli appunti (Ctrl+V)",
        }
    }

    pub fn central_prompt(self) -> &'static str {
        match self {
            Self::Ko => "여기에 이미지를 드래그 앤 드롭하거나 열기 / 붙여넣기(Ctrl+V) 하세요",
            Self::En => "Drop an image here, click Open, or press Ctrl+V to paste",
            Self::Zh => "将图像拖放到此处，点击打开或按 Ctrl+V 粘贴",
            Self::Ja => "ここに画像をドラッグ＆ドロップ、開くをクリック、または Ctrl+V で貼り付け",
            Self::Es => "Arrastre una imagen aquí, haga clic en Abrir o presione Ctrl+V para pegar",
            Self::Fr => "Déposez une image ici, cliquez sur Ouvrir ou appuyez sur Ctrl+V pour coller",
            Self::De => "Ziehen Sie ein Bild hierher, klicken Sie auf Öffnen oder drücken Sie Strg+V zum Einfügen",
            Self::It => "Trascina un'immagine qui, fai clic su Apri o premi Ctrl+V per incollare",
        }
    }

    pub fn output_info(self, w: u32, h: u32, ms: u128) -> String {
        match self {
            Self::Ko => format!("출력: {w}x{h} | 처리: {ms} ms"),
            Self::En => format!("Output: {w}x{h} | Process: {ms} ms"),
            Self::Zh => format!("输出: {w}x{h} | 耗时: {ms} ms"),
            Self::Ja => format!("出力: {w}x{h} | 処理: {ms} ms"),
            Self::Es => format!("Salida: {w}x{h} | Tiempo: {ms} ms"),
            Self::Fr => format!("Sortie: {w}x{h} | Durée: {ms} ms"),
            Self::De => format!("Ausgabe: {w}x{h} | Zeit: {ms} ms"),
            Self::It => format!("Output: {w}x{h} | Tempo: {ms} ms"),
        }
    }

    pub fn batch_queue_status(self, count: usize) -> String {
        match self {
            Self::Ko => format!("배치 대기열: {count}개 이미지"),
            Self::En => format!("Batch queue: {count} images"),
            Self::Zh => format!("批量队列: {count} 张图像"),
            Self::Ja => format!("一括処理キュー: {count} 枚の画像"),
            Self::Es => format!("Cola de procesamiento: {count} imágenes"),
            Self::Fr => format!("File d'attente: {count} images"),
            Self::De => format!("Stapel-Warteschlange: {count} Bilder"),
            Self::It => format!("Coda batch: {count} immagini"),
        }
    }

    pub fn batch_done_status(self, succ: usize, fail: usize, ms: u128) -> String {
        match self {
            Self::Ko => format!("일괄 처리 완료: 성공 {succ}건, 실패 {fail}건 ({ms} ms)"),
            Self::En => format!("Batch complete: {succ} succeeded, {fail} failed in {ms} ms"),
            Self::Zh => format!("批量处理完成: 成功 {succ} 项, 失败 {fail} 项 ({ms} ms)"),
            Self::Ja => format!("一括処理完了: 成功 {succ} 件, 失敗 {fail} 件 ({ms} ms)"),
            Self::Es => format!("Lote completado: {succ} éxitos, {fail} fallos en {ms} ms"),
            Self::Fr => format!("Lot terminé: {succ} réussi(s), {fail} échoué(s) en {ms} ms"),
            Self::De => format!("Stapel fertig: {succ} erfolgreich, {fail} fehlgeschlagen in {ms} ms"),
            Self::It => format!("Batch completato: {succ} riusciti, {fail} falliti in {ms} ms"),
        }
    }
}

pub fn configure_cjk_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let font_candidates = [
        ("malgun", "C:\\Windows\\Fonts\\malgun.ttf"),
        ("msyh", "C:\\Windows\\Fonts\\msyh.ttc"),
        ("simsun", "C:\\Windows\\Fonts\\simsun.ttc"),
        ("msgothic", "C:\\Windows\\Fonts\\msgothic.ttc"),
        ("yugoth", "C:\\Windows\\Fonts\\YuGothM.ttc"),
    ];

    let mut loaded_names = Vec::new();
    for (name, path) in font_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert(name.to_string(), egui::FontData::from_owned(bytes).into());
            loaded_names.push(name.to_string());
        }
    }

    for name in loaded_names.into_iter().rev() {
        if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            family.insert(0, name.clone());
        }
        if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            family.push(name);
        }
    }

    ctx.set_fonts(fonts);
}
