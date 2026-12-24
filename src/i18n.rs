//! Words the pet says and its bubble buttons, in the system language.
//!
//! The language comes from `SCREEN_AGENTS_LANG` (e.g. `pt`) or the OS locale
//! (`sys-locale`: LANG/LC_* on Linux, user settings on macOS/Windows).
//! Unknown languages fall back to English. The control panel stays in English.

use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lang {
    En,
    Pt,
    Es,
    Fr,
    De,
}

pub fn parse(locale: &str) -> Lang {
    match locale.to_ascii_lowercase().get(..2).unwrap_or("") {
        "pt" => Lang::Pt,
        "es" => Lang::Es,
        "fr" => Lang::Fr,
        "de" => Lang::De,
        _ => Lang::En,
    }
}

pub fn lang() -> Lang {
    static LANG: OnceLock<Lang> = OnceLock::new();
    *LANG.get_or_init(|| {
        let loc = std::env::var("SCREEN_AGENTS_LANG")
            .ok()
            .or_else(sys_locale::get_locale)
            .unwrap_or_default();
        parse(&loc)
    })
}

/// Translated text for `key` in the system language.
pub fn t(key: &str) -> &'static str {
    text(lang(), key)
}

pub fn text(l: Lang, key: &str) -> &'static str {
    use Lang::*;
    match (key, l) {
        ("allow", Pt) => "Permitir",
        ("allow", Es) => "Permitir",
        ("allow", Fr) => "Autoriser",
        ("allow", De) => "Erlauben",
        ("allow", _) => "Allow",
        ("deny", Pt) => "Negar",
        ("deny", Es) => "Denegar",
        ("deny", Fr) => "Refuser",
        ("deny", De) => "Ablehnen",
        ("deny", _) => "Deny",
        ("terminal", Fr) => "Terminal",
        ("terminal", _) => "Terminal",
        ("may_i", Pt) => "posso?",
        ("may_i", Es) => "¿puedo?",
        ("may_i", Fr) => "je peux ?",
        ("may_i", De) => "darf ich?",
        ("may_i", _) => "may I?",
        ("hi", Pt) => "oi!",
        ("hi", Es) => "¡hola!",
        ("hi", Fr) => "salut !",
        ("hi", De) => "hallo!",
        ("hi", _) => "hi!",
        ("done", Pt) => "pronto!",
        ("done", Es) => "¡listo!",
        ("done", Fr) => "fini !",
        ("done", De) => "fertig!",
        ("done", _) => "done!",
        ("oops", Pt) => "deu ruim :(",
        ("oops", Es) => "ups :(",
        ("oops", Fr) => "oups :(",
        ("oops", De) => "hoppla :(",
        ("oops", _) => "oops :(",
        ("bye", Pt) => "tchau!",
        ("bye", Es) => "¡chau!",
        ("bye", Fr) => "salut !",
        ("bye", De) => "tschüss!",
        ("bye", _) => "bye!",
        ("stopped", Pt) => "parei.",
        ("stopped", Es) => "paré.",
        ("stopped", Fr) => "j'arrête.",
        ("stopped", De) => "gestoppt.",
        ("stopped", _) => "stopped.",
        ("denied", Pt) => "permissão negada",
        ("denied", Es) => "permiso denegado",
        ("denied", Fr) => "permission refusée",
        ("denied", De) => "Erlaubnis verweigert",
        ("denied", _) => "permission denied",
        ("pinned", Pt) => "fico parado aqui.",
        ("pinned", Es) => "me quedo aquí.",
        ("pinned", Fr) => "je reste ici.",
        ("pinned", De) => "ich bleibe hier.",
        ("pinned", _) => "staying right here.",
        ("unpinned", Pt) => "livre de novo!",
        ("unpinned", Es) => "¡libre otra vez!",
        ("unpinned", Fr) => "libre à nouveau !",
        ("unpinned", De) => "wieder frei!",
        ("unpinned", _) => "free again!",
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_parsing_and_fallback() {
        assert_eq!(parse("pt_BR.UTF-8"), Lang::Pt);
        assert_eq!(parse("pt-PT"), Lang::Pt);
        assert_eq!(parse("es-MX"), Lang::Es);
        assert_eq!(parse("ja_JP"), Lang::En);
        assert_eq!(parse(""), Lang::En);
    }

    #[test]
    fn every_key_is_translated() {
        let keys = [
            "allow", "deny", "terminal", "may_i", "hi", "done", "oops", "bye", "stopped", "denied",
            "pinned", "unpinned",
        ];
        for l in [Lang::En, Lang::Pt, Lang::Es, Lang::Fr, Lang::De] {
            for k in keys {
                assert_ne!(text(l, k), "?", "{k} missing for {l:?}");
            }
        }
        assert_eq!(text(Lang::Pt, "allow"), "Permitir");
        assert_eq!(text(Lang::En, "deny"), "Deny");
    }
}
