//! Picks the interface language from the display language of the system.
//!
//! Languages are Windows language IDs. Elsewhere the names of locales are translated to them.

use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    TraditionalChinese,
    English,
}

/// Language for platform announcement text, which GPUtw publishes in three languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentLang {
    Chinese,
    Japanese,
    English,
}

/// zh-TW, zh-HK, zh-MO and the neutral zh-Hant.
const TRADITIONAL_CHINESE: [u16; 4] = [0x0404, 0x0C04, 0x1404, 0x7C04];
const PRIMARY_JAPANESE: u16 = 0x11;
const PRIMARY_MASK: u16 = 0x3ff;

pub fn ui_lang_for(langid: u16) -> Lang {
    if TRADITIONAL_CHINESE.contains(&langid) {
        Lang::TraditionalChinese
    } else {
        Lang::English
    }
}

pub fn content_lang_for(langid: u16) -> ContentLang {
    if TRADITIONAL_CHINESE.contains(&langid) {
        ContentLang::Chinese
    } else if langid & PRIMARY_MASK == PRIMARY_JAPANESE {
        ContentLang::Japanese
    } else {
        ContentLang::English
    }
}

/// Forces the interface language for screenshots and tests: `en` or `zh-TW`.
/// It takes effect only inside an isolated test group (`GPUTW_MCP_INSTANCE`), so it is
/// not a setting for everyday use.
pub const OVERRIDE_VARIABLE: &str = "GPUTW_MCP_UI_LANG";

/// The language ID that `GPUTW_MCP_UI_LANG` asks for, when a test group is active.
pub fn override_langid(instance: Option<&str>, value: Option<&str>) -> Option<u16> {
    instance?;
    match value? {
        "en" => Some(0x0409),
        "zh-TW" => Some(0x0404),
        _ => None,
    }
}

fn langid() -> u16 {
    static LANGID: OnceLock<u16> = OnceLock::new();
    *LANGID.get_or_init(|| {
        let instance = crate::instance::current().ok().flatten();
        let value = std::env::var(OVERRIDE_VARIABLE).ok();
        override_langid(instance.as_deref(), value.as_deref()).unwrap_or_else(system_langid)
    })
}

#[cfg(windows)]
fn system_langid() -> u16 {
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }
}

#[cfg(unix)]
fn system_langid() -> u16 {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .filter(|value| names_a_language(value));
    #[cfg(target_os = "macos")]
    let locale = locale.or_else(preferred_language);
    langid_for(locale.as_deref().unwrap_or_default())
}

/// Not `C`, `POSIX` or only an encoding, which say nothing about the user.
#[cfg(unix)]
fn names_a_language(locale: &str) -> bool {
    let name = locale.split(['.', '@']).next().unwrap_or_default();
    !matches!(name, "" | "C" | "POSIX" | "UTF-8")
}

/// The first language in the settings of macOS, such as `zh-Hant-TW`.
#[cfg(target_os = "macos")]
fn preferred_language() -> Option<String> {
    use core_foundation::array::CFArray;
    use core_foundation::base::TCFType;
    use core_foundation::string::CFString;
    use core_foundation_sys::locale::CFLocaleCopyPreferredLanguages;
    let languages = unsafe { CFLocaleCopyPreferredLanguages() };
    if languages.is_null() {
        return None;
    }
    let languages: CFArray<CFString> = unsafe { CFArray::wrap_under_create_rule(languages) };
    languages.get(0).map(|language| language.to_string())
}

/// For names such as `zh_TW.UTF-8`, `zh-Hant-HK` or `ja_JP`.
#[cfg(unix)]
fn langid_for(locale: &str) -> u16 {
    let name = locale.split(['.', '@']).next().unwrap_or_default();
    let mut parts = name.split(['_', '-']);
    let language = parts.next().unwrap_or_default().to_ascii_lowercase();
    let parts: Vec<String> = parts.map(str::to_ascii_lowercase).collect();
    let has = |names: &[&str]| parts.iter().any(|part| names.contains(&part.as_str()));
    // A script says more than a region: `zh-Hans-HK` is Simplified Chinese.
    let traditional = has(&["hant"]) || (has(&["tw", "hk", "mo"]) && !has(&["hans"]));
    match language.as_str() {
        "zh" if traditional => 0x0404,
        "ja" => 0x0411,
        _ => 0x0409,
    }
}

pub fn ui_lang() -> Lang {
    ui_lang_for(langid())
}

pub fn content_lang() -> ContentLang {
    content_lang_for(langid())
}

impl ContentLang {
    pub fn status_path(self) -> &'static str {
        match self {
            ContentLang::Chinese => "/zh-TW/status",
            ContentLang::Japanese => "/ja/status",
            ContentLang::English => "/en/status",
        }
    }

    /// GPUtw's documentation for AI assistants, on the same site as the status page.
    pub fn key_help_path(self) -> &'static str {
        match self {
            ContentLang::Chinese => "/zh-TW/docs/ai-assistant",
            ContentLang::Japanese => "/ja/docs/ai-assistant",
            ContentLang::English => "/en/docs/ai-assistant",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traditional_chinese_locales_use_chinese() {
        for langid in [0x0404, 0x0C04, 0x1404, 0x7C04] {
            assert_eq!(
                ui_lang_for(langid),
                Lang::TraditionalChinese,
                "{langid:#06x}"
            );
            assert_eq!(
                content_lang_for(langid),
                ContentLang::Chinese,
                "{langid:#06x}"
            );
        }
    }

    #[test]
    fn other_locales_use_english_interface() {
        for langid in [0x0804, 0x1004, 0x0004, 0x0409, 0x0411, 0x0412] {
            assert_eq!(ui_lang_for(langid), Lang::English, "{langid:#06x}");
        }
    }

    #[test]
    fn override_needs_a_test_group() {
        assert_eq!(override_langid(None, Some("zh-TW")), None);
        assert_eq!(override_langid(Some("shots"), None), None);
        assert_eq!(override_langid(Some("shots"), Some("ja")), None);
        assert_eq!(override_langid(Some("shots"), Some("en")), Some(0x0409));
        assert_eq!(override_langid(Some("shots"), Some("zh-TW")), Some(0x0404));
        assert_eq!(
            ui_lang_for(override_langid(Some("shots"), Some("zh-TW")).unwrap()),
            Lang::TraditionalChinese
        );
    }

    #[test]
    fn announcements_follow_japanese_and_fall_back_to_english() {
        assert_eq!(content_lang_for(0x0411), ContentLang::Japanese);
        assert_eq!(content_lang_for(0x0804), ContentLang::English);
        assert_eq!(content_lang_for(0x0409), ContentLang::English);
        assert_eq!(ContentLang::Japanese.status_path(), "/ja/status");
    }

    #[cfg(unix)]
    #[test]
    fn locale_names_become_languages() {
        for locale in [
            "zh_TW.UTF-8",
            "zh-Hant-TW",
            "zh_HK",
            "zh-Hant",
            "zh_MO.Big5",
        ] {
            assert_eq!(
                ui_lang_for(langid_for(locale)),
                Lang::TraditionalChinese,
                "{locale}"
            );
        }
        for locale in [
            "zh_CN.UTF-8",
            "zh-Hans-TW",
            "zh-Hans-HK",
            "en_US",
            "",
            "ko_KR",
        ] {
            assert_eq!(
                content_lang_for(langid_for(locale)),
                ContentLang::English,
                "{locale}"
            );
        }
        assert_eq!(
            content_lang_for(langid_for("ja_JP.eucJP")),
            ContentLang::Japanese
        );
        for locale in ["C", "C.UTF-8", "POSIX", "UTF-8"] {
            assert!(!names_a_language(locale), "{locale}");
        }
    }
}
