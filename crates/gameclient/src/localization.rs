//! YAML localization loader (`languages/index.yaml` and `languages/*.yaml`).

use std::cell::RefCell;

use renet_engine::storage::{IOFLAG_READ, Storage, TYPE_ALL};
use renet_engine::strutil::quickhash;

use crate::yaml::{self, YamlValue};

mod languages_embed {
    include!(concat!(env!("OUT_DIR"), "/languages_embed.rs"));
}

/// `CLanguage`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    pub name: String,
    pub filename: String,
    /// Country code in ISO 3166-1 numeric.
    pub country_code: i32,
    pub language_codes: Vec<String>,
}

/// `CLocalizationDatabase::CString`.
#[derive(Clone, Debug)]
struct LString {
    hash: u32,
    context_hash: u32,
    replacement: String,
}

/// `CLocalizationDatabase`.
#[derive(Default)]
pub struct LocalizationDatabase {
    languages: Vec<Language>,
    strings: Vec<LString>,
}

/// `CountryCode::MINIMUM`/`MAXIMUM` (`engine/shared/protocol.h`... the
/// ISO 3166-1 numeric range DDNet accepts).
const COUNTRY_CODE_MINIMUM: i32 = -1;
const COUNTRY_CODE_MAXIMUM: i32 = 999;

fn log_error(line: &str) {
    renet_client::logger::error("localization", line);
}

/// `os_locale_str` on Linux and other Unix systems.
pub fn os_locale_str() -> String {
    let mut locale = String::new();
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            locale = renet_console::cstr::copy_trunc_str(&v, 128);
            break;
        }
    }
    // Ensure RFC 3066 format:
    // - use hyphens instead of underscores
    // - truncate locale string after first non-standard letter
    let mut out = String::new();
    for c in locale.chars() {
        if c == '_' {
            out.push('-');
        } else if c != '-' && !c.is_ascii_alphanumeric() {
            break;
        } else {
            out.push(c);
        }
    }
    // Use default if we could not determine the locale,
    // i.e. if only the C or POSIX locale is available.
    if out.is_empty() || out == "C" || out == "POSIX" {
        out = "en-US".to_string();
    }
    out
}

/// Maps legacy `languages/<name>.txt` config values to `languages/<name>.yaml`.
pub fn normalize_language_filename(filename: &str) -> String {
    if let Some(stem) = filename.strip_suffix(".txt") {
        format!("{stem}.yaml")
    } else {
        filename.to_owned()
    }
}

fn read_language_yaml(storage: &Storage, filename: &str) -> Option<String> {
    if let Some((mut file, _)) = storage.open_file(filename, IOFLAG_READ, TYPE_ALL) {
        let mut data = Vec::new();
        use std::io::Read;
        if file.read_to_end(&mut data).is_ok() {
            return String::from_utf8(data).ok();
        }
    }
    languages_embed::lookup_language(filename)
        .and_then(|bytes| std::str::from_utf8(bytes).ok().map(str::to_owned))
}

impl LocalizationDatabase {
    /// Loads `languages/index.yaml`.
    pub fn load_index_file(&mut self, storage: &Storage) {
        self.languages.clear();

        self.languages.push(Language {
            name: "English".into(),
            filename: String::new(),
            country_code: 826,
            language_codes: vec!["en".into()],
        });

        let filename = "languages/index.yaml";
        let Some(text) = read_language_yaml(storage, filename) else {
            log_error(&format!("Couldn't open index file '{filename}'"));
            return;
        };
        let doc = match yaml::parse(&text) {
            Ok(v) => v,
            Err(e) => {
                log_error(&format!("Failed to parse '{filename}': {e}"));
                return;
            }
        };
        let Some(entries) = doc.get("languages").and_then(YamlValue::as_seq) else {
            log_error(&format!("Missing 'languages' sequence in '{filename}'"));
            return;
        };

        for (idx, entry) in entries.iter().enumerate() {
            let Some(id_raw) = entry.get("id").and_then(YamlValue::as_str) else {
                log_error(&format!("Missing 'id' for language entry #{idx}"));
                continue;
            };
            let english_name = renet_console::cstr::copy_trunc_str(id_raw, 128);

            let Some(native_raw) = entry.get("name").and_then(YamlValue::as_str) else {
                log_error(&format!(
                    "Missing native name for language '{english_name}'"
                ));
                continue;
            };
            let native_name = renet_console::cstr::copy_trunc_str(native_raw, 128);

            let Some(cc_i64) = entry.get("country_code").and_then(YamlValue::as_i64) else {
                log_error(&format!(
                    "Invalid 'country_code' for language '{english_name}'"
                ));
                continue;
            };
            let country_code = cc_i64.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
            if !(COUNTRY_CODE_MINIMUM..=COUNTRY_CODE_MAXIMUM).contains(&country_code) {
                log_error(&format!(
                    "Country code '{country_code}' for language '{english_name}' is not within valid code range [{COUNTRY_CODE_MINIMUM}..{COUNTRY_CODE_MAXIMUM}]"
                ));
                continue;
            }

            let Some(codes_seq) = entry.get("codes").and_then(YamlValue::as_seq) else {
                log_error(&format!(
                    "Missing language codes for language '{english_name}'"
                ));
                continue;
            };
            let language_codes: Vec<String> = codes_seq
                .iter()
                .filter_map(YamlValue::as_str)
                .map(|c| renet_console::cstr::copy_trunc_str(c, 256))
                .filter(|c| !c.is_empty())
                .collect();
            if language_codes.is_empty() {
                log_error(&format!(
                    "At least one language code required for language '{english_name}'"
                ));
                continue;
            }

            self.languages.push(Language {
                name: native_name,
                filename: format!("languages/{english_name}.yaml"),
                country_code,
                language_codes,
            });
        }

        // std::sort by m_Name (bytewise std::string comparison)
        self.languages
            .sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    }

    /// `Languages()`.
    pub fn languages(&self) -> &[Language] {
        &self.languages
    }

    /// `SelectDefaultLanguage`: the language file for the user's locale.
    pub fn select_default_language(&self) -> Option<String> {
        if self.languages.is_empty() {
            return None;
        }
        if self.languages.len() == 1 {
            return Some(self.languages[0].filename.clone());
        }

        let mut locale = os_locale_str();

        renet_client::logger::info(
            "localization",
            &format!("Choosing default language based on user locale '{locale}'"),
        );

        loop {
            let mut prefix_match: Option<&Language> = None;
            for language in &self.languages {
                for code in &language.language_codes {
                    if *code == locale {
                        // Exact match found, use it immediately
                        return Some(language.filename.clone());
                    } else if code.starts_with(&locale) {
                        // Locale is prefix of language code, e.g. locale is "en" and current language is "en-US"
                        prefix_match = Some(language);
                    }
                }
            }
            // Use prefix match if no exact match was found
            if let Some(l) = prefix_match {
                return Some(l.filename.clone());
            }

            // Remove last segment of locale string and try again with more generic locale, e.g. "en-US" -> "en"
            match locale.rfind('-') {
                Some(i) if i > 0 => locale.truncate(i),
                _ => break,
            }
        }
        None
    }

    /// `Load`: an empty filename unloads (English).
    pub fn load(&mut self, filename: &str, storage: &Storage) -> bool {
        let normalized = normalize_language_filename(filename);
        if normalized.is_empty() {
            self.strings.clear();
            return true;
        }

        let Some(text) = read_language_yaml(storage, &normalized) else {
            return false;
        };
        let doc = match yaml::parse(&text) {
            Ok(v) => v,
            Err(e) => {
                log_error(&format!("failed to parse '{normalized}': {e}"));
                return false;
            }
        };

        renet_client::logger::info("localization", &format!("loaded '{normalized}'"));
        self.strings.clear();

        if let Some(entries) = doc.get("translations").and_then(YamlValue::as_map) {
            for (origin, rep_val) in entries {
                let rep = rep_val.as_str().unwrap_or("");
                self.add_string(origin, rep, "");
            }
        }
        if let Some(contexts) = doc.get("contexts").and_then(YamlValue::as_map) {
            for (context, ctx_val) in contexts {
                if let Some(entries) = ctx_val.as_map() {
                    for (origin, rep_val) in entries {
                        let rep = rep_val.as_str().unwrap_or("");
                        self.add_string(origin, rep, context);
                    }
                }
            }
        }
        self.strings.sort_by_key(|s| (s.hash, s.context_hash));
        true
    }

    /// `AddString`.
    fn add_string(&mut self, org: &str, new: &str, context: &str) {
        self.strings.push(LString {
            hash: quickhash(org.as_bytes()),
            context_hash: quickhash(context.as_bytes()),
            replacement: if new.is_empty() {
                org.to_string()
            } else {
                new.to_string()
            },
        });
    }

    /// `std::equal_range` + "exactly one match".
    fn find_exact(&self, hash: u32, context_hash: u32) -> Option<&str> {
        let key = (hash, context_hash);
        let lo = self
            .strings
            .partition_point(|s| (s.hash, s.context_hash) < key);
        let hi = self
            .strings
            .partition_point(|s| (s.hash, s.context_hash) <= key);
        if hi - lo == 1 {
            Some(&self.strings[lo].replacement)
        } else {
            None
        }
    }

    /// `FindString`.
    pub fn find_string(&self, hash: u32, context_hash: u32) -> Option<&str> {
        if let Some(s) = self.find_exact(hash, context_hash) {
            return Some(s);
        }
        let default_hash = quickhash(b"");
        if context_hash != default_hash {
            // Do another lookup with the default context hash
            return self.find_exact(hash, default_hash);
        }
        None
    }
}

thread_local! {
    /// `g_Localization`.
    static LOCALIZATION: RefCell<LocalizationDatabase> = RefCell::new(LocalizationDatabase::default());
}

/// Runs `f` with `g_Localization`.
pub fn with_localization<R>(f: impl FnOnce(&mut LocalizationDatabase) -> R) -> R {
    LOCALIZATION.with(|l| f(&mut l.borrow_mut()))
}

/// `Localize(pStr)`.
pub fn localize(s: &str) -> String {
    localize_ctx(s, "")
}

/// `Localize(pStr, pContext)`.
pub fn localize_ctx(s: &str, context: &str) -> String {
    LOCALIZATION.with(|l| {
        l.borrow()
            .find_string(quickhash(s.as_bytes()), quickhash(context.as_bytes()))
            .map_or_else(|| s.to_owned(), str::to_owned)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const JUMP_HEIGHT_TRANSLATIONS: [(&str, &str); 4] = [
        ("Jump height", "Высота прыжка"),
        ("Enable", "Включить"),
        ("OK", "Спасибо, хорошо"),
        (
            "This feature may be prohibited by the rules of some servers or communities. Only use it if you are sure it is allowed.",
            "Эта функция может быть запрещена правилами некоторых серверов или сообществ. Используйте её только в том случае, если уверены, что это разрешено.",
        ),
    ];

    const GORES_TRANSLATIONS: [(&str, &str); 5] = [
        ("Gores mode", "Режим Gores"),
        ("Return delay", "Задержка возврата"),
        ("Show hammer in HUD", "Отображать молот в HUD"),
        ("Buffer next hit", "Буфер следующего удара"),
        (
            "Gores mode keeps the gun equipped between hammer hits: when the hammer is selected, pressing fire automatically switches to it for one hit, then returns to the gun after reloading.",
            "Режим Gores держит пистолет между ударами молота: при выбранном молоте нажатие атаки автоматически переключает на него для одного удара, а после перезарядки возвращает пистолет.",
        ),
    ];

    fn embedded_yaml(filename: &str) -> YamlValue {
        let bytes = languages_embed::lookup_language(filename)
            .unwrap_or_else(|| panic!("missing embedded {filename}"));
        let text = std::str::from_utf8(bytes)
            .unwrap_or_else(|error| panic!("invalid UTF-8 in {filename}: {error}"));
        yaml::parse(text).unwrap_or_else(|error| panic!("invalid YAML in {filename}: {error}"))
    }

    #[test]
    fn jump_height_keys_exist_once_in_every_embedded_locale() {
        let index = embedded_yaml("languages/index.yaml");
        let languages = index
            .get("languages")
            .and_then(YamlValue::as_seq)
            .expect("language index entries");
        assert_eq!(languages.len(), 38);

        for i in languages {
            let id = i.get("id").and_then(YamlValue::as_str).expect("locale id");
            let filename = format!("languages/{id}.yaml");
            let doc = embedded_yaml(&filename);
            let translations = doc
                .get("translations")
                .and_then(YamlValue::as_map)
                .expect("translation map");
            for (key, _) in JUMP_HEIGHT_TRANSLATIONS {
                let count = translations
                    .iter()
                    .filter(|(origin, _)| origin == key)
                    .count();
                assert_eq!(count, 1, "expected exactly one {key:?} in {filename}");
            }
        }
    }

    #[test]
    fn jump_height_russian_translations_match_exactly() {
        let doc = embedded_yaml("languages/russian.yaml");
        let translations = doc.get("translations").expect("translation map");
        for (key, expected) in JUMP_HEIGHT_TRANSLATIONS {
            assert_eq!(
                translations.get(key).and_then(YamlValue::as_str),
                Some(expected),
                "unexpected Russian translation for {key:?}"
            );
        }
        assert_eq!(
            translations.get("Ok").and_then(YamlValue::as_str),
            Some("Ок")
        );
    }

    #[test]
    fn jump_height_empty_translations_fall_back_to_english() {
        let mut db = LocalizationDatabase::default();
        for (key, _) in JUMP_HEIGHT_TRANSLATIONS {
            db.add_string(key, "", "");
        }
        db.strings.sort_by_key(|s| (s.hash, s.context_hash));

        for (key, _) in JUMP_HEIGHT_TRANSLATIONS {
            assert_eq!(
                db.find_string(quickhash(key.as_bytes()), quickhash(b"")),
                Some(key)
            );
        }
    }

    #[test]
    fn gores_keys_exist_once_in_every_embedded_locale() {
        let index = embedded_yaml("languages/index.yaml");
        let languages = index
            .get("languages")
            .and_then(YamlValue::as_seq)
            .expect("language index entries");
        assert_eq!(languages.len(), 38);

        for i in languages {
            let id = i.get("id").and_then(YamlValue::as_str).expect("locale id");
            let filename = format!("languages/{id}.yaml");
            let doc = embedded_yaml(&filename);
            let translations = doc
                .get("translations")
                .and_then(YamlValue::as_map)
                .expect("translation map");
            for (key, _) in GORES_TRANSLATIONS {
                let count = translations
                    .iter()
                    .filter(|(origin, _)| origin == key)
                    .count();
                assert_eq!(count, 1, "expected exactly one {key:?} in {filename}");
            }
        }
    }

    #[test]
    fn gores_russian_translations_match_exactly() {
        let doc = embedded_yaml("languages/russian.yaml");
        let translations = doc.get("translations").expect("translation map");
        for (key, expected) in GORES_TRANSLATIONS {
            assert_eq!(
                translations.get(key).and_then(YamlValue::as_str),
                Some(expected),
                "unexpected Russian translation for {key:?}"
            );
        }
    }

    #[test]
    fn gores_empty_translations_fall_back_to_english() {
        let mut db = LocalizationDatabase::default();
        for (key, _) in GORES_TRANSLATIONS {
            db.add_string(key, "", "");
        }
        db.strings.sort_by_key(|s| (s.hash, s.context_hash));

        for (key, _) in GORES_TRANSLATIONS {
            assert_eq!(
                db.find_string(quickhash(key.as_bytes()), quickhash(b"")),
                Some(key)
            );
        }
    }

    #[test]
    fn all_embedded_yaml_languages_load_cleanly() {
        let storage = Storage::create_local().expect("local storage");
        let mut db = LocalizationDatabase::default();
        db.load_index_file(&storage);
        assert_eq!(db.languages().len(), 39);

        let langs: Vec<String> = db
            .languages()
            .iter()
            .filter(|l| !l.filename.is_empty())
            .map(|l| l.filename.clone())
            .collect();
        for filename in langs {
            assert!(db.load(&filename, &storage), "failed to load {filename}");
            assert!(!db.strings.is_empty(), "{filename} loaded 0 entries");
        }

        assert!(db.load("languages/russian.txt", &storage));
        let abort = db.find_string(quickhash(b"Abort"), quickhash(b""));
        assert_eq!(abort, Some("Отмена"));
        let start_play = db.find_string(quickhash(b"Play"), quickhash(b"Start menu"));
        assert_eq!(start_play, Some("Играть"));
    }
}
