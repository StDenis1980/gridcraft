//! Interface translations. Command ids and document text stay stable; only interface chrome is
//! translated. Untranslated labels fall back to English, so coverage can grow incrementally.
//!
//! The interface language is a preference ([`crate::UiState::language`]): on first run it defaults
//! to the system's language ([`Language::system`]), and the View tab switches it by hand.
//!
//! CJK fonts stay system-provided: [`crate::theme`] appends available CJK faces to every family so
//! Japanese, Chinese and Korean labels and workbook text can render without bundling font files.

use serde::{Deserialize, Serialize};

mod ca;
mod cs;
mod de;
mod el;
mod es;
mod es_functions;
mod eu;
mod fr;
mod gl;
mod it;
mod ja;
mod ko;
mod lt;
mod nl;
mod pl;
mod pt;
mod pt_functions;
mod pt_pt;
mod pt_pt_functions;
mod ro;
mod ru;
pub(crate) mod shared;
mod sr;
mod tr;
mod uk;
mod va;
mod vi;
mod zh;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Es,
    Ca,
    /// Tinta Office: Valencian, the Catalan catalog's Valencian entries over it.
    #[serde(rename = "ca-valencia")]
    Va,
    Gl,
    Eu,
    El,
    Zh,
    Ja,
    Ko,
    Ru,
    #[serde(rename = "pt")]
    PtBr,
    /// Tinta Office: European Portuguese, Portugal's entries over the Brazilian catalog.
    #[serde(rename = "pt-pt")]
    PtPt,
    De,
    Cs,
    Fr,
    Sr,
    Tr,
    Pl,
    It,
    Uk,
    Vi,
    Nl,
    Ro,
    Lt,
    Hi,
    Bn,
    Mr,
    Te,
    Ta,
    Gu,
    Kn,
    Ml,
    Or,
    Pa,
}

impl Language {
    pub const ALL: [Self; 35] = [
        Self::En,
        Self::Es,
        Self::Ca,
        Self::Va,
        Self::Gl,
        Self::Eu,
        Self::El,
        Self::Zh,
        Self::Ja,
        Self::Ko,
        Self::Ru,
        Self::PtBr,
        Self::PtPt,
        Self::De,
        Self::Cs,
        Self::Fr,
        Self::Sr,
        Self::Pl,
        Self::It,
        Self::Uk,
        Self::Vi,
        Self::Nl,
        Self::Ro,
        Self::Tr,
        Self::Lt,
        Self::Hi,
        Self::Bn,
        Self::Mr,
        Self::Te,
        Self::Ta,
        Self::Gu,
        Self::Kn,
        Self::Ml,
        Self::Or,
        Self::Pa,
    ];

    /// The languages of India. Their translations are in craft-i18n only (see `shared`).
    pub const INDIAN: [Self; 10] = [Self::Hi, Self::Bn, Self::Mr, Self::Te, Self::Ta, Self::Gu, Self::Kn, Self::Ml, Self::Or, Self::Pa];

    /// The languages this build has translations for: all of them, except that one translated only
    /// in craft-i18n needs its catalog embedded.
    pub fn offered() -> Vec<Self> {
        Self::ALL.into_iter().filter(|l| l.is_offered()).collect()
    }

    fn is_offered(self) -> bool {
        !Self::INDIAN.contains(&self) || shared::has(self)
    }

    /// Every offered language in the order the switcher lists them: English first (the source language),
    /// then the rest by their own name with accents folded, so Čeština sits under C. Names in
    /// other scripts follow the Latin ones in code point order: Cyrillic, the Indian
    /// scripts, then the CJK languages.
    pub fn for_picker() -> Vec<Self> {
        let mut rest: Vec<Self> = Self::offered().into_iter().filter(|l| *l != Self::En).collect();
        rest.sort_by_cached_key(|l| name_sort_key(l.name()));
        std::iter::once(Self::En).chain(rest).collect()
    }

    /// The language's own name, shown in the switcher.
    pub fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Es => "Español",
            Self::Ca => "Català",
            Self::Va => "Valencià",
            Self::Gl => "Galego",
            Self::Eu => "Euskara",
            Self::El => "Ελληνικά",
            Self::Zh => "简体中文",
            Self::Ja => "日本語",
            Self::Ko => "한국어",
            Self::Ru => "Русский",
            Self::PtBr => "Português (Brasil)",
            Self::PtPt => "Português (Portugal)",
            Self::De => "Deutsch",
            Self::Cs => "Čeština",
            Self::Fr => "Français",
            Self::Sr => "Srpski",
            Self::Tr => "Türkçe",
            Self::Pl => "Polski",
            Self::It => "Italiano",
            Self::Uk => "Українська",
            Self::Vi => "Tiếng Việt",
            Self::Nl => "Nederlands",
            Self::Ro => "Română",
            Self::Lt => "Lietuvių",
            Self::Hi => "हिन्दी",
            Self::Bn => "বাংলা",
            Self::Mr => "मराठी",
            Self::Te => "తెలుగు",
            Self::Ta => "தமிழ்",
            Self::Gu => "ગુજરાતી",
            Self::Kn => "ಕನ್ನಡ",
            Self::Ml => "മലയാളം",
            Self::Or => "ଓଡ଼ିଆ",
            Self::Pa => "ਪੰਜਾਬੀ",
        }
    }

    /// The language's code, as saved in `ui.json` and taken by `app.language.set`.
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Es => "es",
            Self::Ca => "ca",
            Self::Va => "ca-valencia",
            Self::Gl => "gl",
            Self::Eu => "eu",
            Self::El => "el",
            Self::Zh => "zh",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Ru => "ru",
            Self::PtBr => "pt",
            Self::PtPt => "pt-pt",
            Self::De => "de",
            Self::Cs => "cs",
            Self::Fr => "fr",
            Self::Sr => "sr",
            Self::Tr => "tr",
            Self::Pl => "pl",
            Self::It => "it",
            Self::Uk => "uk",
            Self::Vi => "vi",
            Self::Nl => "nl",
            Self::Ro => "ro",
            Self::Lt => "lt",
            Self::Hi => "hi",
            Self::Bn => "bn",
            Self::Mr => "mr",
            Self::Te => "te",
            Self::Ta => "ta",
            Self::Gu => "gu",
            Self::Kn => "kn",
            Self::Ml => "ml",
            Self::Or => "or",
            Self::Pa => "pa",
        }
    }

    pub fn parse(code: &str) -> Option<Self> {
        Self::from_tag(code)
    }

    /// Every code `app.language.set` takes, quoted and joined (`"en"|"es"|…`), for command docs
    /// and errors.
    pub fn code_list(separator: &str) -> String {
        Self::offered().iter().map(|l| format!("\"{}\"", l.code())).collect::<Vec<_>>().join(separator)
    }

    fn from_tag(tag: &str) -> Option<Self> {
        // Tinta Office: Valencian as glibc (`ca_ES.UTF-8@valencia`), BCP 47 (`ca-ES-valencia`) or
        // the saved code (`ca-valencia`) writes it, and Portuguese of any region but Brazil
        // (`pt-PT`, `pt_AO`). A bare `pt` stays Brazilian: it is that language's saved code.
        let lower = tag.trim().to_ascii_lowercase();
        let mut subtags = lower.split(['-', '_', '.', '@']);
        let primary = subtags.next().unwrap_or("");
        let rest: Vec<&str> = subtags.collect();
        if primary == "ca" && rest.contains(&"valencia") {
            return Some(Self::Va);
        }
        if primary == "pt" && rest.first().is_some_and(|r| r.len() == 2 && *r != "br") {
            return Some(Self::PtPt);
        }
        match tag.trim().split(['-', '_']).next()?.to_ascii_lowercase().as_str() {
            "en" => Some(Self::En),
            "es" => Some(Self::Es),
            "ca" => Some(Self::Ca),
            "gl" => Some(Self::Gl),
            "eu" => Some(Self::Eu),
            "el" => Some(Self::El),
            "zh" => Some(Self::Zh),
            "ja" => Some(Self::Ja),
            "ko" => Some(Self::Ko),
            "ru" => Some(Self::Ru),
            "pt" => Some(Self::PtBr),
            "de" => Some(Self::De),
            "cs" => Some(Self::Cs),
            "fr" => Some(Self::Fr),
            "sr" => Some(Self::Sr),
            "tr" => Some(Self::Tr),
            "pl" => Some(Self::Pl),
            "it" => Some(Self::It),
            "uk" => Some(Self::Uk),
            "vi" => Some(Self::Vi),
            "nl" => Some(Self::Nl),
            "ro" => Some(Self::Ro),
            "lt" => Some(Self::Lt),
            "hi" => Some(Self::Hi),
            "bn" => Some(Self::Bn),
            "mr" => Some(Self::Mr),
            "te" => Some(Self::Te),
            "ta" => Some(Self::Ta),
            "gu" => Some(Self::Gu),
            "kn" => Some(Self::Kn),
            "ml" => Some(Self::Ml),
            "or" => Some(Self::Or),
            _ => is_gurmukhi_punjabi(tag).then_some(Self::Pa),
        }
    }

    /// The system's preferred interface language, best effort; English when it is unknown,
    /// unsupported or not in this build. Used as the first-run default while nothing is saved.
    pub fn system() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            sys_locale::get_locale().and_then(|tag| Self::from_tag(&tag)).filter(|l| l.is_offered()).unwrap_or(Self::En)
        }
        #[cfg(target_arch = "wasm32")]
        {
            web_sys::window()
                .and_then(|window| window.navigator().language())
                .and_then(|tag| Self::from_tag(&tag))
                .filter(|l| l.is_offered())
                .unwrap_or(Self::En)
        }
    }

    /// Decimal separator for numeric UI fields, independent of formula syntax.
    pub const fn ui_decimal_separator(self) -> char {
        match self {
            Self::En
            | Self::Zh
            | Self::Ja
            | Self::Ko
            | Self::Hi
            | Self::Bn
            | Self::Mr
            | Self::Te
            | Self::Ta
            | Self::Gu
            | Self::Kn
            | Self::Ml
            | Self::Or
            | Self::Pa => '.',
            Self::Es
            | Self::El
            | Self::Ru
            | Self::PtBr
            | Self::De
            | Self::Cs
            | Self::Fr
            | Self::Sr
            | Self::Tr
            | Self::Pl
            | Self::It
            | Self::Uk
            | Self::Vi
            | Self::Nl
            | Self::Ro
            | Self::Ca
            | Self::Va
            | Self::Gl
            | Self::Eu
            | Self::PtPt
            | Self::Lt => ',',
        }
    }

    /// The regional formats values show and are typed in (Tinta Office fork): Spain's for the
    /// languages of Spain, Ukraine's for Ukrainian, and Czechia's, Romania's, Lithuania's,
    /// Poland's, Italy's, France's and Germany's for theirs, and Brazil's and Portugal's for the two
    /// Portuguese interfaces, from the region table; en-US for the
    /// other languages, as upstream, whose region is chosen apart from the interface language.
    pub fn region(self) -> &'static gridcraft_engine::core::Region {
        use gridcraft_engine::core::region;
        match self {
            Self::Es
            | Self::Ca
            | Self::Va
            | Self::Gl
            | Self::Eu
            | Self::Uk
            | Self::Cs
            | Self::Ro
            | Self::Lt
            | Self::Pl
            | Self::It
            | Self::Fr
            | Self::De
            | Self::PtBr
            | Self::PtPt => region::lookup(self.code()),
            _ => region::default_region(),
        }
    }

    /// Formula entry: Spanish names for Spanish and for the other languages of Spain (Catalan,
    /// Galician, Basque), which Excel in Spain also writes with the Spanish names; Czech names for
    /// Czech, and so on; English names with `;` and the decimal comma wherever else the region
    /// writes numbers with a comma (Ukrainian, Romanian, Lithuanian), as Excel does there, so a
    /// constant reads the same in a cell and in a formula.
    pub fn formula_locale(self) -> gridcraft_engine::formula::FormulaLocale {
        self.formula_locale_with(false)
    }

    /// [`Self::formula_locale`], or with `english_names` the English function names and booleans
    /// but the separators of this language's region (File ▸ Options ▸ Formulas, "Use English
    /// function names"). Files keep the English names either way.
    pub fn formula_locale_with(self, english_names: bool) -> gridcraft_engine::formula::FormulaLocale {
        use gridcraft_engine::formula::FormulaLocale;
        if english_names {
            return if self.region().decimal == ',' { FormulaLocale::Semicolon } else { FormulaLocale::En };
        }
        if matches!(self, Self::Es | Self::Ca | Self::Va | Self::Gl | Self::Eu) {
            FormulaLocale::Es
        } else if self == Self::Cs {
            FormulaLocale::Cs
        } else if self == Self::Pl {
            FormulaLocale::Pl
        } else if self == Self::It {
            FormulaLocale::It
        } else if self == Self::Fr {
            FormulaLocale::Fr
        } else if self == Self::De {
            FormulaLocale::De
        } else if self == Self::PtBr {
            FormulaLocale::PtBr
        } else if self == Self::PtPt {
            FormulaLocale::PtPt
        } else if self.region().decimal == ',' {
            FormulaLocale::Semicolon
        } else {
            FormulaLocale::En
        }
    }

    /// Translates an interface label: GridCraft's own catalog, then the shared craft-i18n one, then
    /// English.
    ///
    /// A label that needs two translations (Home's text "Orientation" vs Page Layout's print
    /// "Orientation") is keyed `context|label`: English shows only the part after the `|`.
    pub fn tr(self, text: &str) -> &str {
        branded(self.translated(text).unwrap_or_else(|| text.rsplit_once('|').map_or(text, |(_, label)| label)))
    }

    /// A ribbon tab's name. Where a language names the tab differently from a command with the
    /// same English label (Russian: the Insert tab is «Вставка», the Insert button «Вставить»), its
    /// catalog keys the tab `Tab|name`; every other language falls back to the plain label.
    pub fn tr_tab(self, tab: &str) -> &str {
        self.own(&format!("Tab|{tab}")).or_else(|| self.own(tab)).or_else(|| shared::translate(self, "Tab", tab)).unwrap_or(tab)
    }

    /// The translation of `text` in GridCraft's own catalog or else the shared one, if there is one.
    fn translated(self, text: &str) -> Option<&str> {
        // Tinta Office: translated in its own module, not in the catalogues.
        if text == crate::tinta_share::MENU {
            return Some(crate::tinta_share::tr(self.code(), crate::tinta_share::MENU)).filter(|t| *t != text);
        }
        self.own(text).or_else(|| {
            let (context, label) = text.rsplit_once('|').unwrap_or(("", text));
            shared::translate(self, context, label)
        })
    }

    /// Whether `text` may show in English: a catalog kept only in craft-i18n can be partial. Tests
    /// that require a translation skip these; a row that is there gets every check.
    #[cfg(test)]
    pub(crate) fn may_lack(self, text: &str) -> bool {
        Self::INDIAN.contains(&self) && self.translated(text).is_none()
    }

    /// The entry for `text` in GridCraft's own catalog, if this language has one.
    fn own(self, text: &str) -> Option<&'static str> {
        #[cfg(test)]
        if let Some(t) = TEST_CATALOG.with(|c| c.borrow().iter().find(|(k, _)| *k == text).map(|(_, v)| *v)) {
            return Some(t);
        }
        match self {
            Self::En => None,
            Self::Hi | Self::Bn | Self::Mr | Self::Te | Self::Ta | Self::Gu | Self::Kn | Self::Ml | Self::Or | Self::Pa => None,
            Self::Es => es::translate(text),
            Self::Ca => ca::translate(text),
            Self::Va => va::translate(text).or_else(|| ca::translate(text)),
            Self::Gl => gl::translate(text),
            Self::Eu => eu::translate(text),
            Self::El => el::translate(text),
            Self::Ja => ja::translate(text),
            Self::Zh => zh::translate(text),
            Self::Ko => ko::translate(text),
            Self::Ru => ru::translate(text),
            Self::PtBr => pt::translate(text),
            Self::PtPt => pt_pt::translate(text).or_else(|| pt::translate(text)),
            Self::De => de::translate(text),
            Self::Cs => cs::translate(text),
            Self::Fr => fr::translate(text),
            Self::Sr => sr::translate(text),
            Self::Tr => tr::translate(text),
            Self::Pl => pl::translate(text),
            Self::It => it::translate(text),
            Self::Uk => uk::translate(text),
            Self::Vi => vi::translate(text),
            Self::Nl => nl::translate(text),
            Self::Ro => ro::translate(text),
            Self::Lt => lt::translate(text),
        }
    }

    /// Translates `template`, then fills in its `{name}` placeholders (see [`fill`]).
    pub fn tr_fill(self, template: &str, values: &[(&str, &str)]) -> String {
        fill(self.tr(template), values)
    }

    pub(crate) fn tr_error(self, message: &str) -> String {
        let message = if message.starts_with("command `") { crate::clean_error(message) } else { message.to_owned() };

        // The password messages name the file first ("'Old.xls' is password-protected. …"), so the file name
        // stays and the rest, which the engine keeps as constants, is translated.
        for tail in [gridcraft_engine::io::PASSWORD_REQUIRED, gridcraft_engine::io::MODIFY_PASSWORD_REQUIRED] {
            if let Some(head) = message.strip_suffix(tail) {
                return format!("{head}{}", self.tr(tail));
            }
        }
        let translated = self.tr(&message);
        let fallback = message.rsplit_once('|').map_or(message.as_str(), |(_, label)| label);

        if translated == fallback { message } else { translated.to_owned() }
    }

    /// A worksheet function's description in this language, looked up by the English text of the
    /// function catalog; `None` when untranslated, and the help shows the English.
    pub fn function_description(self, english: &str) -> Option<&'static str> {
        if self == Self::PtPt
            && let Some(text) = lookup(pt_pt_functions::DESCRIPTIONS, english)
        {
            return Some(text);
        }
        lookup(self.function_help()?.0, english)
    }

    /// A function argument name in this language, given as the catalog spells it without
    /// brackets or index (`number`, `logical_test`).
    pub fn function_argument(self, english: &str) -> Option<&'static str> {
        if self == Self::PtPt
            && let Some(text) = lookup(pt_pt_functions::ARGUMENTS, english)
        {
            return Some(text);
        }
        lookup(self.function_help()?.1, english)
    }

    /// The function help tables (descriptions, argument names) of the languages that have them.
    fn function_help(self) -> Option<(HelpTable, HelpTable)> {
        match self {
            Self::Es => Some((es_functions::DESCRIPTIONS, es_functions::ARGUMENTS)),
            Self::PtBr | Self::PtPt => Some((pt_functions::DESCRIPTIONS, pt_functions::ARGUMENTS)),
            _ => None,
        }
    }
}

/// Whether `tag` asks for Punjabi in Gurmukhi, the script of craft-i18n's `pa` catalog. Punjabi in Pakistan
/// (`PK`, `586`) is written in Shahmukhi (Arabic script) unless the tag names Gurmukhi
/// (`pa-Guru-PK`), and a tag naming any other script (`pa-Arab`, `pa-Latn-IN`) is not the catalog's.
/// A POSIX locale's encoding is dropped and its modifier names a script too (`@arab`, ICU's
/// `@script=arab`), except `@euro`, a currency. Subtags after a singleton (`-x-`, `-u-`) are
/// extensions or private use.
fn is_gurmukhi_punjabi(tag: &str) -> bool {
    let tag = tag.trim().to_ascii_lowercase();
    let (locale, modifier) = tag.split_once('@').unwrap_or((&tag, ""));
    let locale = locale.split_once('.').map_or(locale, |(locale, _)| locale);
    let mut subtags = locale.split(['-', '_']).take_while(|part| part.len() != 1);
    if subtags.next() != Some("pa") {
        return false;
    }
    let (mut scripts, others): (Vec<&str>, Vec<&str>) = subtags.partition(|part| part.len() == 4 && part.bytes().all(|b| b.is_ascii_alphabetic()));
    if modifier.contains('=') {
        scripts.extend(modifier.split(';').filter_map(|keyword| keyword.strip_prefix("script=")));
    } else if !matches!(modifier, "" | "euro") {
        scripts.push(modifier);
    }
    if scripts.is_empty() {
        !others.iter().any(|part| matches!(*part, "pk" | "586"))
    } else {
        scripts.iter().all(|s| matches!(*s, "guru" | "gurmukhi"))
    }
}

/// Fills in the `{name}` placeholders of a translated template in one pass, so a value that itself
/// holds `{…}` (a macro or sheet name) is shown as it is and never filled again. A placeholder
/// without a value stays as written.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let value = after.split_once('}').and_then(|(name, tail)| values.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value, tail)));
        match value {
            Some((value, tail)) => {
                out.push_str(value);
                rest = tail;
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The values that [`fill`] puts into `template` to give `text`, or `None` when `text` has
/// another shape. A `{name}` of lowercase letters and `_` is a placeholder; any other `{` is
/// text. Each placeholder takes the text up to the first copy of the literal after it (the last
/// one takes the rest), and a match counts only when filling the values back in gives `text`.
pub fn unfill<'a>(template: &'a str, text: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
    enum Part<'a> {
        Text(String),
        Value(&'a str),
    }
    let mut parts = Vec::new();
    let mut literal = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        literal.push_str(before);
        match after.split_once('}').filter(|(name, _)| !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')) {
            Some((name, tail)) => {
                parts.push(Part::Text(std::mem::take(&mut literal)));
                parts.push(Part::Value(name));
                rest = tail;
            }
            None => {
                literal.push('{');
                rest = after;
            }
        }
    }
    literal.push_str(rest);
    parts.push(Part::Text(literal));

    // `parts` alternates text and placeholder, starting and ending with (maybe empty) text.
    let mut values = Vec::new();
    let mut rest = text;
    for (i, part) in parts.iter().enumerate() {
        match part {
            Part::Text(literal) => rest = rest.strip_prefix(literal.as_str())?,
            Part::Value(name) => {
                let Some(Part::Text(next)) = parts.get(i + 1) else { return None };
                let len = if i + 2 == parts.len() { rest.strip_suffix(next.as_str())?.len() } else { rest.find(next.as_str())? };
                values.push((*name, &rest[..len]));
                rest = &rest[len..];
            }
        }
    }
    (rest.is_empty() && fill(template, &values) == text).then_some(values)
}

#[cfg(test)]
thread_local! {
    static TEST_CATALOG: std::cell::RefCell<Vec<(&'static str, &'static str)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(crate) fn set_test_catalog(rows: &[(&'static str, &'static str)]) {
    TEST_CATALOG.with(|c| *c.borrow_mut() = rows.to_vec());
}

/// English text and its translation, sorted by the English.
type HelpTable = &'static [(&'static str, &'static str)];

/// The translation of `english` in a help table (binary search, so the table must stay sorted).
fn lookup(table: HelpTable, english: &str) -> Option<&'static str> {
    let i = table.binary_search_by(|(key, _)| (*key).cmp(english)).ok()?;
    table.get(i).map(|(_, translated)| *translated)
}

/// `s` with the product name of this build ([`gridcraft_engine::brand`]): unchanged in the release,
/// a cached copy with the new name in a rebranded build (the interface's strings are a fixed set).
fn branded(s: &str) -> &str {
    use gridcraft_engine::brand;
    if !brand::REBRANDED || !s.contains(brand::UPSTREAM_NAME) {
        return s;
    }
    static SEEN: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, &'static str>>> = std::sync::OnceLock::new();
    let mut seen = SEEN.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    seen.entry(s.to_owned()).or_insert_with(|| Box::leak(brand::rebrand(s).into_owned().into_boxed_str()))
}

/// Deserializes a saved language leniently: an unknown or malformed value (a language removed in a
/// later version, a hand-edited `ui.json`) reads as English instead of failing the whole `UiState`,
/// which would reset every other preference with it.
pub fn lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Language, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Code(String),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(d)? {
        Raw::Code(code) => Language::parse(&code).unwrap_or_default(),
        Raw::Other(_) => Language::default(),
    })
}

/// The language a saved `ui.json` asks for, if it names a supported one. The desktop app uses it
/// to tell "saved English" from "nothing usable saved" (first run, an older file, an unknown
/// value), which starts from [`Language::system`] instead.
pub fn saved_language(ui_json: &serde_json::Value) -> Option<Language> {
    ui_json.get("language").and_then(serde_json::Value::as_str).and_then(Language::parse)
}

/// egui context-data key holding the language of the frame being drawn. Widgets that only get a
/// `Ui` (not the app) read it to translate their labels; [`set_current`] writes it once per frame.
fn lang_key() -> egui::Id {
    egui::Id::unique("gridcraft.language")
}

/// The language the current frame is drawing in. `En` when unset.
pub fn current(ctx: &egui::Context) -> Language {
    ctx.data(|d| d.get_temp(lang_key())).unwrap_or_default()
}

/// Sets the language for the current frame; call once per frame before anything is drawn.
pub fn set_current(ctx: &egui::Context, language: Language) {
    ctx.data_mut(|d| d.insert_temp(lang_key(), language));
}

fn formula_locale_key() -> egui::Id {
    egui::Id::unique("gridcraft.formula_locale")
}

/// The formula locale of the frame being drawn ([`crate::UiState::formula_locale`]), for widgets
/// that only get a `Ui`. English when unset.
pub fn current_formula_locale(ctx: &egui::Context) -> gridcraft_engine::formula::FormulaLocale {
    ctx.data(|d| d.get_temp(formula_locale_key())).unwrap_or_default()
}

/// Sets the formula locale for the current frame, next to [`set_current`].
pub fn set_current_formula_locale(ctx: &egui::Context, locale: gridcraft_engine::formula::FormulaLocale) {
    ctx.data_mut(|d| d.insert_temp(formula_locale_key(), locale));
}

/// `name` lowercased with the Latin accents that occur in language names folded away, so a
/// byte-wise sort reads alphabetically. Other scripts are left as they are.
fn name_sort_key(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è'..='ë' | 'ē' | 'ě' | 'ę' | 'ế' | 'ệ' => 'e',
            'ì'..='ï' | 'ī' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ø' | 'ő' => 'o',
            'ś' | 'š' => 's',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decimal separator for numeric UI fields matches each supported language's locale.
    #[test]
    fn ui_decimal_separator_matches_supported_languages() {
        for language in [Language::En, Language::Zh, Language::Ja, Language::Ko].into_iter().chain(Language::INDIAN) {
            assert_eq!(language.ui_decimal_separator(), '.');
        }

        let comma_languages = [
            Language::Es,
            Language::El,
            Language::Ru,
            Language::PtBr,
            Language::De,
            Language::Cs,
            Language::Fr,
            Language::Sr,
            Language::Tr,
            Language::Pl,
            Language::It,
            Language::Uk,
            Language::Vi,
            Language::Nl,
            Language::Ro,
        ];

        for language in comma_languages {
            assert_eq!(language.ui_decimal_separator(), ',');
        }
    }

    #[test]
    fn file_exit_is_translated_in_every_catalog() {
        assert_eq!(Language::En.tr("Exit"), "Exit");
        for language in Language::offered().into_iter().filter(|l| *l != Language::En && !l.may_lack("Exit")) {
            let label = language.tr("Exit");
            assert_ne!(label, "Exit", "{} falls back to English for Exit", language.code());
            assert_ne!(label, language.tr("Close"), "{} uses the workbook Close label for Exit", language.code());
        }
    }

    /// Every shipped catalog names GridCraft's own Diagram and Decorative Text features, and
    /// Diagram never repeats that catalog's chart word (both sit on the Insert tab).
    #[test]
    fn every_catalog_has_distinct_diagram_and_decorative_text() {
        for language in Language::offered().into_iter().filter(|l| *l != Language::En) {
            let code = language.code();
            let diagram = language.translated("Diagram");
            assert!(diagram.is_some() || language.may_lack("Diagram"), "{code}: Diagram");
            assert!(language.translated("Decorative Text").is_some() || language.may_lack("Decorative Text"), "{code}: Decorative Text");
            for chart in ["Chart", "Charts"] {
                if let (Some(_), Some(chart_text)) = (diagram, language.translated(chart)) {
                    assert_ne!(diagram, Some(chart_text), "{code}: Diagram equals {chart}");
                }
            }
        }
    }

    /// Ukrainian Chart uses the shared craft-i18n term, which is not the Diagram word.
    #[test]
    fn ukrainian_chart_uses_the_shared_term() {
        assert_eq!(Language::Uk.translated("Chart"), Some("Діаграма"));
        // Tinta Office fork: dialog titles are nouns, as in Ukrainian Office ("Вставлення діаграми").
        assert_eq!(Language::Uk.translated("Insert Chart"), Some("Вставлення діаграми"));
        assert_eq!(Language::Uk.translated("Diagram"), Some("Схема"));
    }

    /// Help tables are sorted and unique: lookups binary-search them.
    #[test]
    fn function_help_tables_are_sorted_and_unique() {
        for language in Language::offered() {
            let Some((description_table, argument_table)) = language.function_help() else { continue };
            for table in [description_table, argument_table] {
                assert!(table.windows(2).all(|pair| pair[0].0 < pair[1].0), "{language:?} function help is not sorted and unique");
                for (english, translated) in table {
                    assert!(!translated.is_empty(), "{language:?}: empty translation of {english:?}");
                }
            }
        }
    }

    #[test]
    fn untranslated_text_falls_back_to_english() {
        let label = |key: &'static str| key.rsplit_once('|').map_or(key, |(_, label)| label);
        for (english, _) in ja::CORE {
            assert_eq!(Language::En.tr(english), gridcraft_engine::brand::rebrand(label(english)));
        }
        for language in Language::offered() {
            assert_eq!(language.tr("Sheet1!A1"), "Sheet1!A1");
            assert_eq!(language.tr("Not in any catalog|Untranslated"), "Untranslated");
        }
        assert_eq!(Language::Ca.tr("Data"), "Dades");
        assert_eq!(Language::Gl.tr("Data"), "Datos");
        assert_eq!(Language::Eu.tr("Data"), "Datuak");
        assert_eq!(Language::Eu.tr("Page {page} of {pages}"), "{page}/{pages} orrialdea");
        assert_eq!(Language::Ca.tr("Freeze Panes"), "Immobilitza les subfinestres");
        assert_eq!(Language::Ca.tr("Page {page} of {pages}"), "Pàgina {page} de {pages}");
        assert_eq!(Language::Lt.tr("Freeze Panes"), "Fiksuoti sritis");
        assert_eq!(Language::Cs.tr("Freeze Panes"), "Ukotvit příčky");
        assert_eq!(Language::Ro.tr("Page {page} of {pages}"), "Pagina {page} din {pages}");
        // The Insert tab and the Insert command have different Russian names; elsewhere the tab
        // name is the plain label.
        assert_eq!(Language::Ru.tr_tab("Insert"), "Вставка");
        assert_eq!(Language::Ru.tr("Insert"), "Вставить");
        assert_eq!(Language::Ru.tr_tab("Data"), "Данные");
        assert_eq!(Language::Es.tr_tab("Insert"), Language::Es.tr("Insert"));
        assert_eq!(Language::En.tr_tab("Insert"), "Insert");
        // A `context|label` key shows only its label in English.
        assert_eq!(Language::En.tr("Page Layout|Orientation"), "Orientation");
        // Errors drop the `command `id`:` prefix before translating; an untranslated one stays whole.
        assert_eq!(Language::PtBr.tr_error("command `chart`: Select a chart first."), Language::PtBr.tr("Select a chart first."));
        assert_eq!(Language::PtBr.tr_error("Sheet|Unknown failure"), "Sheet|Unknown failure");
        // A password message keeps the file name and translates the rest.
        let asked = Language::Es.tr_error(&format!("'Old.xls' {}", gridcraft_engine::io::PASSWORD_REQUIRED));
        assert!(asked.starts_with("'Old.xls' ") && !asked.contains(gridcraft_engine::io::PASSWORD_REQUIRED), "{asked}");
        assert_eq!(Language::PtBr.tr_error("Printer Office: permission denied"), "Printer Office: permission denied");
        assert_eq!(Language::parse("xx"), None);
    }

    /// A catalog whose translations slip onto their neighbours' keys still covers every key, so
    /// check the shape of each translation against its English: placeholders survive, and a
    /// one-line label (a menu item, a tooltip) doesn't turn into a two-line ribbon label.
    #[test]
    fn translations_keep_the_shape_of_their_english() {
        let placeholders =
            |s: &str| s.split('{').skip(1).filter_map(|rest| rest.split_once('}').map(|(name, _)| name.to_string())).collect::<Vec<_>>();
        for language in Language::offered() {
            for (english, _) in ja::CORE {
                let label = english.rsplit_once('|').map_or(*english, |(_, label)| label);
                let text = language.tr(english);
                assert_eq!(placeholders(text), placeholders(label), "{language:?}: {english:?} => {text:?}");
                // Big ribbon buttons whose English fits on one line may still need two.
                if !label.contains('\n') && !["AutoSum", "PivotTable"].contains(english) {
                    assert!(!text.contains('\n'), "{language:?}: one-line {english:?} => {text:?}");
                }
            }
        }
    }

    /// The ribbon buttons whose screen-reader names are set apart from their tooltips (Paste,
    /// Format Painter, Undo, Redo) are named in the interface language, not English.
    #[test]
    fn ribbon_button_names_are_translated() {
        for language in [
            Language::Es,
            Language::Ca,
            Language::Gl,
            Language::Eu,
            Language::Uk,
            Language::It,
            Language::Fr,
            Language::De,
            Language::Pl,
            Language::Ro,
            Language::Cs,
            Language::Lt,
        ] {
            for key in ["Paste", "Format Painter", "Undo", "Redo"] {
                assert_ne!(language.tr(key), key, "{} falls back to English for {key:?}", language.code());
            }
        }
    }

    /// The screen-reader names for the formula-bar controls must be translated in every catalog
    /// (no silent English fallback) and stay single-line labels.
    #[test]
    fn accessible_control_names_are_translated_in_every_catalog() {
        for key in ["Name Box", "Cell Editor", "Font Size", "Sheet Name", "Text Box"] {
            for language in Language::offered() {
                let shown = language.tr(key);
                assert!(!shown.contains('\n'), "{}: {key:?} is not a single-line label: {shown:?}", language.code());
                if language != Language::En && !language.may_lack(key) {
                    assert_ne!(shown, key, "{} falls back to English for {key:?}", language.code());
                }
            }
        }
    }

    /// The right-drag fill menu's Linear Trend and Growth Trend have a row in every catalog, with
    /// no English fallback.
    #[test]
    fn trend_fill_labels_are_translated_in_every_catalog() {
        for key in ["Linear Trend", "Growth Trend"] {
            assert_eq!(Language::En.tr(key), key);
            for language in Language::offered().into_iter().filter(|l| *l != Language::En && !l.may_lack(key)) {
                let code = language.code();
                let shown = language.translated(key).unwrap_or_else(|| panic!("{code}: no row for {key:?}"));
                assert!(!shown.trim().is_empty() && !shown.contains('\n'), "{code}: bad translation of {key:?}: {shown:?}");
                assert_ne!(shown, key, "{code}: the row for {key:?} is still English");
            }
        }
    }

    /// The note under a validation list that was cut short is a sentence, not a feature name: a
    /// catalog without it shows the English sentence in the middle of a translated interface.
    #[test]
    fn the_cut_short_list_note_is_translated_in_every_catalog() {
        let key = crate::grid::editor::LIST_MORE_NOTE;
        for language in Language::offered() {
            let shown = language.tr(key);
            assert!(!shown.contains('\n'), "{}: {key:?} is not a single line: {shown:?}", language.code());
            if language != Language::En && !language.may_lack(key) {
                assert_ne!(shown, key, "{} falls back to English for {key:?}", language.code());
            }
        }
    }

    /// The Custom Sort dialog's own strings have a row in every catalog (no silent English
    /// fallback), keep the `{letters}` placeholder, and read as plain English in English.
    #[test]
    fn custom_sort_strings_are_translated_in_every_catalog() {
        let keys = [
            "Sort by",
            "Then by",
            "My list has headers",
            "Cell Values",
            "Cell Color",
            "Font Color",
            "A to Z",
            "Z to A",
            "Add Level",
            "Delete Level",
            "Copy Level",
            "Move Up",
            "Move Down",
            "Order",
            "Sort On",
            "Sort|Column",
            "Column {letters}",
            "Smallest to Largest",
            "Largest to Smallest",
            "Close the Sort dialog before switching or changing worksheets.",
            "Return to the original worksheet to sort, or cancel.",
        ];
        for key in keys {
            let english = key.rsplit_once('|').map_or(key, |(_, label)| label);
            assert_eq!(Language::En.tr(key), english);
            for language in Language::offered().into_iter().filter(|l| *l != Language::En && !l.may_lack(key)) {
                let code = language.code();
                let shown = language.translated(key).unwrap_or_else(|| panic!("{code}: no row for {key:?}"));
                assert!(!shown.trim().is_empty() && !shown.contains('|'), "{code}: bad translation of {key:?}: {shown:?}");
                assert_eq!(shown.contains("{letters}"), key.contains("{letters}"), "{code}: placeholder of {key:?}: {shown:?}");
            }
        }
    }

    /// The fill-handle menus (the right-drag menu and the Auto Fill Options button) and the
    /// Home › Fill menu have a row in every catalog, with no silent English fallback (#4458).
    #[test]
    fn fill_menu_labels_are_translated_in_every_catalog() {
        let keys = [
            "Copy Cells",
            "Fill Series",
            "Fill Formatting Only",
            "Fill Without Formatting",
            "Fill Days",
            "Fill Weekdays",
            "Fill Months",
            "Fill Years",
            "Auto Fill Options",
            "Series…",
            "Down",
            "Up",
        ];
        for key in keys {
            assert_eq!(Language::En.tr(key), key);
            for language in Language::offered().into_iter().filter(|l| *l != Language::En && !l.may_lack(key)) {
                let code = language.code();
                let shown = language.translated(key).unwrap_or_else(|| panic!("{code}: no row for {key:?}"));
                assert!(!shown.trim().is_empty() && !shown.contains('\n'), "{code}: bad translation of {key:?}: {shown:?}");
                assert_ne!(shown, key, "{code}: the row for {key:?} is still English");
            }
        }
    }

    /// The native macOS menu bar (`apps/gridcraft/src/native_menu.rs`) is built from these labels in
    /// the interface language: every catalog has a row for each, and the two templates keep `{name}`.
    #[test]
    fn native_menu_labels_are_translated_in_every_catalog() {
        let keys = [
            "Agent Control (MCP)…",
            "Cells…",
            "Check for Updates…",
            "Collapse Ribbon",
            "Command Palette…",
            "Conditional Formatting…",
            "Contributors…",
            "Display Theme",
            "Error Checking…",
            "Evaluate Formula…",
            "Export as CSV…",
            "Export as PDF…",
            "Fill Down",
            "Fill Right",
            "Function…",
            "Get help and support…",
            "Help",
            "Name…",
            "New Window",
            "New Workbook",
            "New from Sample…",
            "Next Sheet",
            "Page Break Preview",
            "Picture…",
            "Previous Sheet",
            "Print…",
            "Properties…",
            "Quit {name}",
            "About {name}",
            "Record Actions",
            "Remove Duplicates…",
            "Rename Sheet…",
            "Save As…",
            "Save as Web Page…",
            "Sheet",
            "Sort…",
            "Sparklines…",
            "Spelling…",
            "Subtotal…",
            "Text to Columns…",
            "Tools",
            "Website",
            "Window",
        ];
        for key in keys {
            // The ten Indian languages are translated in craft-i18n only, which has no rows for the
            // fork's menu labels (a missing row shows in English), so this covers the catalogs here.
            for language in Language::ALL.into_iter().filter(|l| *l != Language::En && !Language::INDIAN.contains(l)) {
                let code = language.code();
                let shown = language.translated(key).unwrap_or_else(|| panic!("{code}: no row for {key:?}"));
                assert!(!shown.trim().is_empty() && !shown.contains('\n'), "{code}: bad translation of {key:?}: {shown:?}");
                assert_eq!(shown.contains("{name}"), key.contains("{name}"), "{code}: placeholder of {key:?}: {shown:?}");
            }
        }
    }

    /// The Page Setup test covers GridCraft's own catalogs; a craft-i18n one may lack these labels,
    /// but a row that is there is not English.
    #[test]
    fn indian_page_order_rows_are_translated() {
        for label in ["Page order", "Down, then over", "Over, then down"] {
            for language in Language::INDIAN.into_iter().filter(|l| !l.may_lack(label)) {
                assert_ne!(language.tr(label), label, "{} leaves {label:?} in English", language.code());
            }
        }
    }

    #[test]
    fn fill_puts_each_value_in_once() {
        // A value holding a placeholder (a macro named `{steps}`) is shown as it is.
        assert_eq!(fill("Ran macro “{name}” ({steps} steps)", &[("name", "{steps}"), ("steps", "3")]), "Ran macro “{steps}” (3 steps)");
        assert_eq!(fill("{a} and {b}, {a}", &[("a", "1")]), "1 and {b}, 1", "a placeholder without a value stays");
        assert_eq!(fill("{ unclosed", &[("unclosed", "x")]), "{ unclosed");
        assert_eq!(fill("50% {}", &[]), "50% {}");
        assert_eq!(Language::En.tr_fill("Sheets: {sheets}", &[("sheets", "Sheet1, Sheet2")]), "Sheets: Sheet1, Sheet2");
    }

    #[test]
    fn unfill_reads_back_what_fill_put_in() {
        assert_eq!(unfill("Expected '{expected}', got '{got}'", "Expected '}', got 'EOF'"), Some(vec![("expected", "}"), ("got", "EOF")]));
        assert_eq!(
            unfill("Mismatch: \\begin{{begin}} matched by \\end{{end}}", "Mismatch: \\begin{a} matched by \\end{b}"),
            Some(vec![("begin", "a"), ("end", "b")])
        );
        assert_eq!(unfill("{command} valid only here", "\\hline valid only here"), Some(vec![("command", "\\hline")]));
        assert_eq!(unfill("Undefined control sequence: {name}", "Undefined control sequence: \\foo"), Some(vec![("name", "\\foo")]));
        assert_eq!(unfill("Double superscript", "Double superscript"), Some(vec![]));
        // The last placeholder runs to the closing literal, so a longer message is read whole.
        assert_eq!(unfill("Invalid type '{type}'", "Invalid type 'a' after 'b'"), Some(vec![("type", "a' after 'b")]));
        assert_eq!(unfill("Expected '{expected}', got '{got}'", "Expected } here"), None);
        assert_eq!(unfill("Expected '{expected}'", "Expected 'x' later"), None);
        assert_eq!(unfill("Mismatched {command}", "Mismatch: x"), None);
    }

    /// The templates the UI translates first and fills in after (status bar, toasts, dialog
    /// notes and titles) keep their placeholders in every catalog, so no value goes missing.
    #[test]
    fn filled_in_templates_keep_their_placeholders() {
        let placeholders = |s: &str| {
            let mut names = s.split('{').skip(1).filter_map(|rest| rest.split_once('}').map(|(name, _)| name.to_string())).collect::<Vec<_>>();
            names.sort();
            names
        };
        for template in [
            "Circular References: {cell}",
            "Goal Seeking found a solution: {value}",
            "Width: {chars} ({pixels} pixels)",
            "Height: {points} ({pixels} pixels)",
            "Picture: {alt}",
            "Sheets: {sheets}",
            "Hidden: {sheets}",
            "Format Control: {name}",
            "Error at character {position}: {message}",
            "Saved macro “{name}” ({steps} step)",
            "Saved macro “{name}” ({steps} steps)",
            "without {key}: another macro took it while recording",
            "Macro “{name}” stopped: {message}",
            "Ran macro “{name}” ({steps} step)",
            "Ran macro “{name}” ({steps} steps)",
        ] {
            for language in Language::offered() {
                let text = language.tr(template);
                assert_eq!(placeholders(text), placeholders(template), "{}: {template:?} => {text:?}", language.code());
                assert!(!text.contains('\n'), "{}: {template:?} => {text:?}", language.code());
            }
        }
    }

    #[test]
    fn paste_special_add_and_text_to_columns_comma_have_their_own_keys() {
        // "Add" is also the Solver button and "Comma" also the cell style (Spanish Excel: Sumar
        // vs Agregar, Coma vs Millares), so the two dialog options are keyed by context. English
        // shows the plain label, and a catalog that translates the plain label translates the
        // keyed one too, so the dialog option doesn't fall back to English.
        for (keyed, plain) in [("Paste Special|Add", "Add"), ("Text to Columns|Comma", "Comma")] {
            assert_eq!(Language::En.tr(keyed), plain);
            for language in Language::offered() {
                let shown = language.tr(keyed);
                assert!(!shown.contains('|'), "{} shows a context prefix for {keyed}: {shown}", language.code());
                if language.tr(plain) != plain {
                    assert_ne!(shown, plain, "{} translates {plain:?} but not {keyed:?}", language.code());
                }
            }
        }
    }

    #[test]
    fn translations_never_show_the_context_prefix() {
        // `tr` returns a found translation as it is, so a catalog that keeps `context|` in its
        // value shows it on screen (File › Options read "Options|Général" in French).
        let keys = ja::CORE.iter().map(|(english, _)| *english).chain(["Options|General", "Options|Save", "Sheet Options|View"]);
        for english in keys {
            for language in Language::offered() {
                let shown = language.tr(english);
                assert!(!shown.contains('|'), "{} shows a context prefix for {english}: {shown}", language.code());
            }
        }
    }

    #[test]
    fn unknown_saved_language_keeps_the_other_preferences() {
        let ui: crate::UiState = serde_json::from_str(r#"{"dark": true, "language": "xx"}"#).unwrap();
        assert!(ui.dark);
        assert_eq!(ui.language, Language::En);
        let ui: crate::UiState = serde_json::from_str(r#"{"dark": true, "language": 7}"#).unwrap();
        assert!(ui.dark);
        let ui: crate::UiState = serde_json::from_str(r#"{"language": "ja"}"#).unwrap();
        assert_eq!(ui.language, Language::Ja);
        assert_eq!(crate::UiState::default().language, Language::En, "the default never reads the host locale");
        assert_eq!(saved_language(&serde_json::json!({"language": "ja"})), Some(Language::Ja));
        assert_eq!(saved_language(&serde_json::json!({"language": "xx"})), None);
        assert_eq!(saved_language(&serde_json::json!({})), None);
    }

    #[test]
    fn tags_reduce_to_supported_languages() {
        assert_eq!(Language::from_tag("ja-JP"), Some(Language::Ja));
        assert_eq!(Language::from_tag("en_US"), Some(Language::En));
        assert_eq!(Language::from_tag("es_MX"), Some(Language::Es));
        assert_eq!(Language::from_tag("el-GR"), Some(Language::El));
        assert_eq!(Language::from_tag("el_GR.UTF-8"), Some(Language::El));
        assert_eq!(Language::parse("el"), Some(Language::El));
        assert_eq!(Language::from_tag("zh-Hans-CN"), Some(Language::Zh));
        assert_eq!(Language::from_tag("ko-KR"), Some(Language::Ko));
        assert_eq!(Language::from_tag("RU_ru"), Some(Language::Ru));
        assert_eq!(Language::from_tag("de-DE"), Some(Language::De));
        assert_eq!(Language::from_tag("de_AT"), Some(Language::De));
    }

    #[test]
    fn czech_romanian_and_lithuanian_use_their_regions_and_semicolons() {
        use gridcraft_engine::formula::FormulaLocale;
        for (lang, region, locale) in [
            (Language::Cs, "cs-CZ", FormulaLocale::Cs),
            (Language::Ro, "ro-RO", FormulaLocale::Semicolon),
            (Language::Lt, "lt-LT", FormulaLocale::Semicolon),
            (Language::PtBr, "pt-BR", FormulaLocale::PtBr),
            (Language::PtPt, "pt-PT", FormulaLocale::PtPt),
        ] {
            assert_eq!(lang.region().tag, region);
            assert_eq!(lang.formula_locale(), locale);
            assert_eq!(locale.list_separator(), ';');
        }
    }

    #[test]
    fn tags_reduce_to_supported_languages_with_locale_suffixes() {
        assert_eq!(Language::from_tag("de-CH"), Some(Language::De));
        assert_eq!(Language::from_tag("pt-BR"), Some(Language::PtBr));
        assert_eq!(Language::parse("pt"), Some(Language::PtBr));
        assert_eq!(Language::parse("pt-br"), Some(Language::PtBr));
        assert_eq!(Language::from_tag("cs-CZ"), Some(Language::Cs));
        assert_eq!(Language::from_tag("cs_CZ.UTF-8"), Some(Language::Cs));
        assert_eq!(Language::parse("cs"), Some(Language::Cs));
        assert_eq!(Language::from_tag("fr-FR"), Some(Language::Fr));
        assert_eq!(Language::from_tag("fr_CA"), Some(Language::Fr));
        assert_eq!(Language::parse("fr"), Some(Language::Fr));
        assert_eq!(Language::from_tag("sr-Latn-RS"), Some(Language::Sr));
    }

    #[test]
    fn tags_reduce_to_other_supported_languages() {
        assert_eq!(Language::from_tag("sr-RS"), Some(Language::Sr));
        assert_eq!(Language::parse("sr"), Some(Language::Sr));
        assert_eq!(Language::from_tag("tr-TR"), Some(Language::Tr));
        assert_eq!(Language::from_tag("tr_TR.UTF-8"), Some(Language::Tr));
        assert_eq!(Language::parse("tr"), Some(Language::Tr));
        assert_eq!(Language::from_tag("pl-PL"), Some(Language::Pl));
        assert_eq!(Language::from_tag("pl_PL.UTF-8"), Some(Language::Pl));
        assert_eq!(Language::parse("pl"), Some(Language::Pl));
        assert_eq!(Language::from_tag("it-IT"), Some(Language::It));
        assert_eq!(Language::from_tag("it_CH.UTF-8"), Some(Language::It));
        assert_eq!(Language::parse("it"), Some(Language::It));
    }

    #[test]
    fn tags_reduce_to_remaining_supported_languages() {
        assert_eq!(Language::from_tag("uk-XX"), Some(Language::Uk));
        assert_eq!(Language::parse("uk"), Some(Language::Uk));
        assert_eq!(Language::from_tag("vi-VN"), Some(Language::Vi));
        assert_eq!(Language::parse("vi"), Some(Language::Vi));
        assert_eq!(Language::from_tag("nl-NL"), Some(Language::Nl));
        assert_eq!(Language::from_tag("nl_BE"), Some(Language::Nl));
        assert_eq!(Language::parse("nl"), Some(Language::Nl));
        assert_eq!(Language::from_tag("ro-RO"), Some(Language::Ro));
        assert_eq!(Language::from_tag("ro_MD.UTF-8"), Some(Language::Ro));
        assert_eq!(Language::parse("ro"), Some(Language::Ro));
        assert_eq!(Language::from_tag("lt_LT.UTF-8"), Some(Language::Lt));
        assert_eq!(Language::parse("lt"), Some(Language::Lt));
        assert_eq!(Language::from_tag("cs_CZ.UTF-8"), Some(Language::Cs));
        assert_eq!(Language::from_tag("ca-ES"), Some(Language::Ca));
        for tag in ["ca-ES-valencia", "ca_ES.UTF-8@valencia", "ca-valencia"] {
            assert_eq!(Language::from_tag(tag), Some(Language::Va), "{tag}");
        }
        for tag in ["pt-PT", "pt_PT.UTF-8", "pt-pt", "pt_AO"] {
            assert_eq!(Language::from_tag(tag), Some(Language::PtPt), "{tag}");
        }
        for tag in ["pt", "pt-BR", "pt_BR.UTF-8"] {
            assert_eq!(Language::from_tag(tag), Some(Language::PtBr), "{tag}");
        }
        assert_eq!(Language::parse("ca"), Some(Language::Ca));
        assert_eq!(Language::from_tag("gl_ES.UTF-8"), Some(Language::Gl));
        assert_eq!(Language::from_tag("eu-ES"), Some(Language::Eu));
    }

    #[test]
    fn tags_reduce_to_indian_languages() {
        assert_eq!(Language::from_tag("hi-IN"), Some(Language::Hi));
        assert_eq!(Language::from_tag("bn_BD.UTF-8"), Some(Language::Bn));
        assert_eq!(Language::from_tag("mr-IN"), Some(Language::Mr));
        assert_eq!(Language::from_tag("te_IN.UTF-8"), Some(Language::Te));
        assert_eq!(Language::from_tag("ta-LK"), Some(Language::Ta));
        assert_eq!(Language::from_tag("gu-IN"), Some(Language::Gu));
        assert_eq!(Language::from_tag("kn_IN.UTF-8"), Some(Language::Kn));
        assert_eq!(Language::from_tag("ml-IN"), Some(Language::Ml));
        assert_eq!(Language::from_tag("or-IN"), Some(Language::Or));
    }

    #[test]
    fn punjabi_tags_select_gurmukhi_only() {
        for tag in [
            "pa",
            "PA-in",
            "pa-IN",
            "pa-Guru",
            "pa-Guru-IN",
            "pa-Guru-PK",
            "pa.UTF-8",
            "pa_IN.UTF-8",
            "pa_IN.UTF-8@euro",
            "pa_PK@guru",
            "pa_PK@gurmukhi",
            "pa_PK@script=guru;calendar=gregorian",
            "pa_IN@calendar=gregorian",
            "pa-IN-x-arab",
        ] {
            assert_eq!(Language::from_tag(tag), Some(Language::Pa), "{tag}");
        }
        for tag in [
            "pa-Arab",
            "pa-Arab-PK",
            "pa-Aran-IN",
            "pa-Latn-IN",
            "pa-Guru-Arab-PK",
            "pa-PK",
            "pa_PK.UTF-8@euro",
            "pa-586",
            "pa-PK-x-guru",
            "pa_IN@arab",
            "pa_IN.UTF-8@arab",
            "pa_IN@latin",
            "pa_IN@shahmukhi",
            "pa-Guru-IN@arab",
            "pa@script=arab",
            "pa_IN@calendar=gregorian;script=arab",
        ] {
            assert_eq!(Language::from_tag(tag), None, "{tag}");
        }
        assert_eq!(Language::from_tag("pap-CW"), None, "Papiamento is another language");
    }

    /// These labels quote text the user can type, and what reads it knows only the English words.
    #[test]
    fn indian_catalogs_keep_the_words_the_user_types() {
        for (label, typed) in [
            ("Scope (Workbook or sheet name):", "Workbook"),
            ("Seasonality (auto, 0 for none, or a season length):", "auto"),
            ("e.g. lookup, average, date", "lookup, average, date"),
            ("Type a command, e.g. freeze, chart, bold…", "freeze, chart, bold"),
        ] {
            for language in Language::INDIAN {
                let Some(shown) = language.translated(label) else { continue };
                assert!(shown.contains(typed), "{language:?}: {shown:?} does not name {typed:?}");
            }
        }
    }

    #[test]
    fn an_unset_language_preference_is_english_until_the_app_applies_the_system_one() {
        // Deserializing never reads the host locale (tests stay deterministic); the desktop app
        // applies `Language::system()` itself when `ui.json` names no usable language.
        let restored: crate::UiState = serde_json::from_str("{}").unwrap();
        assert_eq!(restored.language, Language::En);
        assert_eq!(saved_language(&serde_json::json!({"language": "zh"})), Some(Language::Zh));
    }

    #[test]
    fn language_commands_switch_and_persist() {
        let mut app = crate::SheetApp::new(gridcraft_engine::Session::default(), Default::default());
        for language in Language::offered() {
            app.run("app.language.set", serde_json::json!({"language": language.code()})).unwrap();
            assert_eq!(app.ui.language, language);
            let restored: crate::UiState = serde_json::from_str(&serde_json::to_string(&app.ui).unwrap()).unwrap();
            assert_eq!(restored.language, language);
        }
        app.run("app.language.set", serde_json::json!({"code": "ja"})).unwrap();
        assert_eq!(app.ui.language, Language::Ja, "`code` is an alias for `language`");
        assert!(app.run("app.language.set", serde_json::json!({})).is_err(), "no language is an error, not a dialog");
        let unknown = app.run("app.language.set", serde_json::json!({"language": "xx"})).unwrap_err().to_string();
        for l in Language::offered() {
            assert!(unknown.contains(&format!("\"{}\"", l.code())), "the error lists {:?}: {unknown}", l.code());
        }
        app.run("app.language.english", serde_json::json!({})).unwrap();
        assert_eq!(app.ui.language, Language::En);
        for l in Language::ALL {
            assert_eq!(Language::parse(l.code()), Some(l));
        }
    }

    #[test]
    fn picker_lists_english_first_then_names_alphabetically() {
        let order = Language::for_picker();
        assert_eq!(order.first(), Some(&Language::En));
        assert_eq!(order.len(), Language::offered().len());
        let keys: Vec<String> = order[1..].iter().map(|l| name_sort_key(l.name())).collect();
        assert!(keys.windows(2).all(|w| w[0] <= w[1]), "{keys:?}");
        assert_eq!(name_sort_key("Čeština"), "cestina");
    }
}
