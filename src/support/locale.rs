//! The interface language (B1.12): English or Arabic, chosen per session, with Arabic laid out
//! right to left. Dictionaries ship inside the binary so a relay needs no extra files.

use std::sync::OnceLock;

use serde_json::{Map, Value};

pub const SESSION_KEY: &str = "locale";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    Ar,
}

impl Locale {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "en" => Some(Self::En),
            "ar" => Some(Self::Ar),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ar => "ar",
        }
    }

    pub fn dir(self) -> &'static str {
        match self {
            Self::En => "ltr",
            Self::Ar => "rtl",
        }
    }

    /// This locale's strings; a key Arabic lacks falls back to English.
    pub fn dictionary(self) -> &'static Map<String, Value> {
        static EN: OnceLock<Map<String, Value>> = OnceLock::new();
        static AR: OnceLock<Map<String, Value>> = OnceLock::new();

        let english = EN.get_or_init(|| parse(include_str!("../../resources/lang/en.json")));
        match self {
            Self::En => english,
            Self::Ar => AR.get_or_init(|| {
                let mut arabic = english.clone();
                merge(&mut arabic, parse(include_str!("../../resources/lang/ar.json")));
                arabic
            }),
        }
    }
}

/// Lays `over` onto `base` group by group, so a missing Arabic key keeps its English string.
fn merge(base: &mut Map<String, Value>, over: Map<String, Value>) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(Value::Object(base)), Value::Object(over)) => merge(base, over),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

fn parse(json: &str) -> Map<String, Value> {
    serde_json::from_str(json).expect("resources/lang dictionaries are JSON objects")
}

/// The session's locale, English by default.
pub fn current(request: &laravel::prelude::Request) -> Locale {
    request
        .session()
        .ok()
        .and_then(|session| session.get::<String>(SESSION_KEY))
        .and_then(|code| Locale::parse(&code))
        .unwrap_or(Locale::En)
}
