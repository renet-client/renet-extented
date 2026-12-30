//! Font discovery helpers for custom fonts stored in `data/fonts/`.

use renet_engine::storage::{Storage, TYPE_ALL};

const DEFAULT_INDEX_FONTS: [&str; 4] = [
    "DejaVuSans.ttf",
    "Font_Awesome_6_Free-Solid-900.otf",
    "GlowSansJ-Compressed-Book.otf",
    "SourceHanSans.ttc",
];

/// Lists extra font files in `fonts/` outside the base `fonts/index.json`
/// set, sorted by filename.
pub fn discover_extra_font_files(storage: &Storage) -> Vec<String> {
    let mut files = Vec::new();
    storage.list_directory(TYPE_ALL, "fonts", &mut |name, is_dir, _| {
        if is_dir || DEFAULT_INDEX_FONTS.contains(&name) {
            return false;
        }
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".ttf") || lower.ends_with(".otf") || lower.ends_with(".ttc") {
            files.push(name.to_owned());
        }
        false
    });
    files.sort();
    files
}

/// Returns a compact character/word sample for font previewing in `code`.
pub fn font_preview_sample(lang_code: &str, localized_fallback: &str) -> String {
    let base = lang_code.split('-').next().unwrap_or(lang_code);
    let sample = match lang_code {
        "zh-Hans" => "天地玄黄 宇宙洪荒 简体中文 0123",
        "zh-Hant" => "天地玄黃 宇宙洪荒 繁體中文 0123",
        "pt-BR" | "pt" => "ÁáÂâÃãÀàÇçÉéÊêÓóÕõ 0123",
        "sr-Cyrl" => "АаБбВвГг ЂђЈјЉљЊњЋћЏџ 0123",
        _ => match base {
            "ru" => "АаБбВвГг ДдЕеЁё ЖжЗз ИиЙй 0123",
            "uk" => "АаБбВвГгҐґ ЄєІіЇї ЮюЯя 0123",
            "be" => "АаБбВвГг ДдЕеЁё ІіЎў 0123",
            "bg" => "АаБбВвГг ДдЕеЖж ЗзИиЙй 0123",
            "ky" => "АаБбВвГг ӨөҮүҢң 0123",
            "de" => "ÄäÖöÜüß Franz jagt 0123",
            "fr" => "ÀàÂâÉéÈèÊêÇçŒœ 0123",
            "es" | "gl" | "ca" => "ÁáÉéÍíÓóÚúÑñÇç ¿¡ 0123",
            "pl" => "ĄąĆćĘęŁłŃńÓóŚśŹźŻż 0123",
            "cs" | "sk" => "ÁáČčĎďÉéĚěÍíŇňÓóŘřŠšŤťŽž",
            "tr" | "az" => "ÇçĞğİıÖöŞşÜüƏə 0123",
            "el" => "ΑαΒβΓγΔδ ΕεΖζΗηΘθ Ωω 0123",
            "ja" => "あいうえお カタカナ 日本語 0123",
            "ko" => "가나다라마바사 한국어 0123",
            "ar" | "fa" => "أبجد هوز حطي 0123",
            "en" => "The quick brown fox jumps over the lazy dog",
            _ => return localized_fallback.to_owned(),
        },
    };
    sample.to_owned()
}
