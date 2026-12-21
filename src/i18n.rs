//! Turkish / English interface text. Every user-facing string is written in
//! both languages at its call site: `l("Kaydet", "Save")` for fixed text and
//! `t!("{n} dosya", "{n} files")` for formatted text. The active language is a
//! process-wide flag, so worker threads write their notes in it too.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub enum Language {
    /// Follow the operating system: Turkish for a Turkish locale, else English.
    #[default]
    System,
    Turkish,
    English,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::System, Language::Turkish, Language::English];

    pub fn label(self) -> &'static str {
        match self {
            Language::System => l("Sistem", "System"),
            Language::Turkish => "Türkçe",
            Language::English => "English",
        }
    }

    fn is_english(self) -> bool {
        match self {
            Language::Turkish => false,
            Language::English => true,
            Language::System => !sys_locale::get_locale()
                .is_some_and(|locale| locale.to_ascii_lowercase().starts_with("tr")),
        }
    }
}

pub fn set_language(language: Language) {
    ENGLISH.store(language.is_english(), Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Picks the text for the active language.
pub fn l(tr: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { tr }
}

/// `format!` with a Turkish and an English template that take the same arguments.
#[macro_export]
macro_rules! t {
    ($tr:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::english() { format!($en $(, $arg)*) } else { format!($tr $(, $arg)*) }
    };
}
