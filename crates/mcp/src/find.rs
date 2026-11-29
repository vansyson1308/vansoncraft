//! `find_command` (VC-14, [ADR 0006](../../../docs/adr/0006-find-command.md)): the commands for what
//! an agent wants to do, from plain words in English or Vietnamese.
//!
//! Each command of the live catalogue (`engine.commands`) is indexed by its id, English label, menu
//! path, Vietnamese label and menu names (the desktop app's own, kept in `vi_labels.tsv` by
//! `cargo xtask ui-commands`) and the everyday words of [`SYNONYMS`]. Words are compared folded:
//! lower case, without diacritics (`đ` is `d`), so "lam mo", "làm mờ" and "LÀM MỜ" are one intent.
//! A word matches whole, as the start of a longer word ("rect" → "rectangle"), as a longer form of
//! a word ("corners" → "corner") or, when no command has it and it has five letters or more, with
//! one letter wrong, missing, extra or swapped ("gruop" → "group"). Rare words count more than
//! common ones (each word is weighted by how few commands have it); labels and synonyms count more
//! than ids, and ids more than menus; words found side by side as they are in a label count extra,
//! and so does a label the intent covers. The best come first, equal scores in id order.
//!
//! The index is built once per catalogue (keyed by a hash of its ids, labels and menus) and kept:
//! in a test build a search took about 1.4 ms, and the whole headless tool call, which asks the
//! engine for its catalogue, about 6 ms.

mod synonyms;

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{Map, Value, json};

pub(crate) use synonyms::SYNONYMS;

/// `English<TAB>Vietnamese` labels and menu names, generated from the desktop app's catalogue.
const VI_LABELS: &str = include_str!("vi_labels.tsv");

/// The longest intent taken, in characters: an intent is a few words, not a document.
pub(crate) const MAX_INTENT_CHARS: usize = 300;

/// The most words of an intent that count.
const MAX_QUERY_WORDS: usize = 24;

/// The most results one search returns, and how many it returns by default.
pub(crate) const MAX_LIMIT: u64 = 20;
const DEFAULT_LIMIT: u64 = 5;

/// The most commands indexed and the longest text indexed per field: the catalogue of a desktop
/// app is input like any other.
const MAX_COMMANDS: usize = 20_000;
const MAX_FIELD_CHARS: usize = 400;

/// The longest params text a result carries (the start of it; `command_list` has it all).
const PARAMS_CHARS: usize = 240;

/// A match counts toward phrases and coverage from this quality on (a typo's).
const GOOD_MATCH: f32 = 0.59;

/// Words that say little of an intent, in lower case as written: they count a little
/// ([`STOP_WEIGHT`]), only whole, and a label's coverage leaves them out. An intent of nothing
/// else counts them fully.
///
/// Written without diacritics, these are stop words only in a text that has none: folded, some
/// Vietnamese words that matter look like them ("tô" is fill, "độ" and "đổ" are in "độ mờ" and
/// "đổ bóng", "căn" is align, "ẩn" is hide, "in" is print). So "in tài liệu" keeps "in", while in
/// "lam mo the" without diacritics "the" is taken for the English word.
const STOP_WORDS: &[&str] = &[
    "a", "an", "the", "to", "of", "for", "with", "and", "or", "in", "on", "into", "onto", "from", "by", "as", "at", "it", "its", "this", "that",
    "these", "those", "my", "me", "i", "please", "some", "how", "do", "can", "want", "cho", "cua", "va", "voi", "mot", "cac", "nhung", "nay", "hay",
    "giup", "vao",
];

/// Vietnamese stop words with their diacritics: stop words in any text.
const STOP_WORDS_MARKED: &[&str] = &["của", "và", "với", "một", "các", "những", "này", "hãy", "giúp", "vào"];

/// Marks the stop words of `words`, the words of one text.
fn mark_stops(words: &mut [Word]) {
    let marked = words.iter().any(Word::has_marks);
    for w in words.iter_mut() {
        let p = w.plain.as_str();
        w.stop = STOP_WORDS_MARKED.contains(&p) || (!marked && STOP_WORDS.contains(&p));
    }
}

/// What a stop word's match is worth, against another word's.
const STOP_WEIGHT: f32 = 0.3;

/// The Vietnamese of a command label or menu name, as the desktop app shows it.
pub(crate) fn vietnamese(english: &str) -> Option<&'static str> {
    vi_labels().get(english).copied()
}

fn vi_labels() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        VI_LABELS
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once('\t'))
            .filter(|(en, vi)| !en.is_empty() && !vi.is_empty())
            .collect()
    })
}

/// The arguments of `find_command`: `(intent, limit, enabled_only)`.
pub(crate) fn arguments(a: &Map<String, Value>) -> Result<(String, usize, bool), String> {
    let intent = match a.get("intent") {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("`intent` must be a string: what you want to do, in a few words".into()),
    };
    let limit = match a.get("limit") {
        None | Some(Value::Null) => DEFAULT_LIMIT,
        Some(v) => {
            v.as_u64().filter(|n| (1..=MAX_LIMIT).contains(n)).ok_or_else(|| format!("`limit` must be a whole number from 1 to {MAX_LIMIT}"))?
        }
    };
    let enabled_only = match a.get("enabled_only") {
        None | Some(Value::Null) => false,
        Some(v) => v.as_bool().ok_or("`enabled_only` must be a boolean")?,
    };
    // At most MAX_LIMIT, so the conversion always fits.
    Ok((intent, usize::try_from(limit).unwrap_or(DEFAULT_LIMIT as usize), enabled_only))
}

/// `{intent, results}`: the `limit` commands of `catalogue` (`engine.commands`) that best match
/// `intent`, best first.
pub(crate) fn search(catalogue: &Value, intent: &str, limit: usize, enabled_only: bool) -> Result<Value, String> {
    if intent.chars().count() > MAX_INTENT_CHARS {
        return Err(format!("`intent` is longer than {MAX_INTENT_CHARS} characters: say what you want to do in a few words"));
    }
    let words = query_words(intent);
    if words.is_empty() {
        return Err("`intent` has no words: say what you want to do, e.g. \"round corners\" or \"làm mờ\"".into());
    }
    let list = catalogue.as_array().ok_or("the command catalogue is not a list")?;
    let index = index_for(list);
    let matches: Vec<Vec<Match>> = words.iter().map(|w| word_matches(w, &index.terms)).collect();
    let mut scored: Vec<(i64, &Doc, Option<&'static str>)> = index
        .docs
        .iter()
        .filter(|d| !enabled_only || enabled(list, d.pos))
        .filter_map(|d| {
            let (score, effect) = score(d, &words, &matches);
            // Rounded as shown, so that the order of equal scores is the id order the reply shows.
            let shown = (f64::from(score) * 1000.0).round() as i64;
            (shown > 0).then_some((shown, d, effect))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    let results: Vec<Value> = scored.into_iter().take(limit).map(|(score, d, effect)| result(list, d, score, effect)).collect();
    let mut reply = json!({"intent": intent, "results": results});
    if reply["results"].as_array().is_some_and(Vec::is_empty) {
        reply["hint"] = json!("No command matched these words. Try other words, or command_list with a filter.");
    }
    Ok(reply)
}

fn enabled(list: &[Value], pos: usize) -> bool {
    list.get(pos).and_then(|c| c.get("enabled")).and_then(Value::as_bool) != Some(false)
}

/// One result: what the catalogue says of the command now (`enabled`, `params`) with its labels.
fn result(list: &[Value], d: &Doc, score: i64, effect: Option<&str>) -> Value {
    let mut r = json!({
        "id": d.id,
        "label": d.label,
        "menu": d.menu,
        "score": score as f64 / 1000.0,
        "enabled": enabled(list, d.pos),
    });
    if let Some(vi) = d.label_vi {
        r["labelVi"] = json!(vi);
    }
    if let Some(params) = list.get(d.pos).and_then(|c| c.get("params")).and_then(Value::as_str).filter(|p| !p.is_empty()) {
        r["params"] = json!(short(params));
    }
    if d.ui {
        r["ui"] = json!(true);
    }
    if let Some(effect) = effect {
        r["effect"] = json!(effect);
    }
    r
}

/// The start of `text`, at most [`PARAMS_CHARS`] characters, ending in `…` when cut.
fn short(text: &str) -> String {
    if text.chars().count() <= PARAMS_CHARS {
        return text.to_string();
    }
    let mut out: String = text.chars().take(PARAMS_CHARS - 1).collect();
    out.truncate(out.trim_end().len());
    out.push('…');
    out
}

// ---------- words ----------

/// A word as written (lower case, diacritics kept) and folded (without them).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Word {
    pub plain: String,
    pub folded: String,
    /// The letters of `folded`.
    chars: Vec<char>,
    /// A stop word in its text ([`mark_stops`]).
    stop: bool,
}

impl Word {
    fn new(text: &str) -> Word {
        let lower: String = text.chars().flat_map(char::to_lowercase).collect();
        let plain = compose(&lower);
        let folded = fold(&plain);
        Word { chars: folded.chars().collect(), folded, plain, stop: false }
    }

    fn has_marks(&self) -> bool {
        self.plain != self.folded
    }
}

/// `text` in lower case without diacritics: `đ` and `ð` become `d`, combining marks (an intent
/// written decomposed) are dropped.
pub(crate) fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        if is_combining(c) {
            continue;
        }
        out.push(base_letter(c));
    }
    out
}

/// A character that shows nothing and isn't a letter: a zero-width space, joiner or non-joiner, a
/// left-to-right or right-to-left mark, a word joiner, a byte-order mark or a soft hyphen. Text
/// copied from a web page or a chat can carry them inside a word; [`words`] skips them, so the
/// word stays whole ("gr\u{200b}oup" is "group").
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{00ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}')
}

/// The tone marks of Vietnamese as combining characters, in the order of the toned letters of
/// [`VIETNAMESE_ROWS`]: grave, acute, hook above, tilde, dot below.
const TONES: [char; 5] = ['\u{0300}', '\u{0301}', '\u{0309}', '\u{0303}', '\u{0323}'];

/// The marks that make a Vietnamese letter of a Latin one: breve (ă), circumflex (â, ê, ô) and
/// horn (ơ, ư).
const BREVE: char = '\u{0306}';
const CIRCUMFLEX: char = '\u{0302}';
const HORN: char = '\u{031b}';

/// Each Vietnamese vowel: its Latin letter, the mark that makes it of that letter, the vowel, and
/// the vowel with each tone of [`TONES`].
const VIETNAMESE_ROWS: &[(char, Option<char>, char, &str)] = &[
    ('a', None, 'a', "àáảãạ"),
    ('a', Some(BREVE), 'ă', "ằắẳẵặ"),
    ('a', Some(CIRCUMFLEX), 'â', "ầấẩẫậ"),
    ('e', None, 'e', "èéẻẽẹ"),
    ('e', Some(CIRCUMFLEX), 'ê', "ềếểễệ"),
    ('i', None, 'i', "ìíỉĩị"),
    ('o', None, 'o', "òóỏõọ"),
    ('o', Some(CIRCUMFLEX), 'ô', "ồốổỗộ"),
    ('o', Some(HORN), 'ơ', "ờớởỡợ"),
    ('u', None, 'u', "ùúủũụ"),
    ('u', Some(HORN), 'ư', "ừứửữự"),
    ('y', None, 'y', "ỳýỷỹỵ"),
];

/// `text` (lower case) with each Vietnamese vowel written as one character. Some keyboards and
/// systems write a vowel as its letter followed by combining marks (decomposed, in any order),
/// which [`fold`] reads but which, compared as written, would be a word with other diacritics:
/// "mờ" typed decomposed would no longer be told from "mở". A letter with marks that make no
/// Vietnamese vowel is left as written.
fn compose(text: &str) -> String {
    if !text.chars().any(is_combining) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let mut marks = vec![];
        while let Some(&m) = chars.peek().filter(|m| is_combining(**m)) {
            marks.push(m);
            chars.next();
        }
        match compose_vowel(c, &marks) {
            Some(vowel) => out.push(vowel),
            None => {
                out.push(c);
                out.extend(marks);
            }
        }
    }
    out
}

/// The Vietnamese vowel that `c` (itself a vowel, toned or not) with `marks` writes, if it writes
/// one: at most one mark of [`BREVE`], [`CIRCUMFLEX`] or [`HORN`] and one tone in all.
fn compose_vowel(c: char, marks: &[char]) -> Option<char> {
    if marks.is_empty() {
        return Some(c);
    }
    // The letter, the mark and the tone `c` already has.
    let (letter, mut mark, mut tone) = VIETNAMESE_ROWS.iter().find_map(|&(letter, mark, vowel, toned)| {
        if c == vowel {
            return Some((letter, mark, None));
        }
        toned.chars().position(|t| t == c).map(|tone| (letter, mark, Some(tone)))
    })?;
    for &m in marks {
        if let Some(t) = TONES.iter().position(|&t| t == m) {
            if tone.replace(t).is_some() {
                return None;
            }
        } else if matches!(m, BREVE | CIRCUMFLEX | HORN) {
            if mark.replace(m).is_some() {
                return None;
            }
        } else {
            return None;
        }
    }
    let &(_, _, vowel, toned) = VIETNAMESE_ROWS.iter().find(|&&(l, m, ..)| l == letter && m == mark)?;
    match tone {
        None => Some(vowel),
        Some(t) => toned.chars().nth(t),
    }
}

/// A combining diacritical mark (the blocks a decomposed Latin letter uses).
fn is_combining(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}')
}

/// The letter under the diacritics of a lower-case Latin letter: every Vietnamese vowel with its
/// tone, and the accented letters of the other Latin-script languages.
fn base_letter(c: char) -> char {
    if c.is_ascii() {
        return c;
    }
    static TABLE: OnceLock<HashMap<char, char>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        const LETTERS: &[(char, &str)] = &[
            ('a', "àáảãạăằắẳẵặâầấẩẫậäåāąǎȁȃ"),
            ('e', "èéẻẽẹêềếểễệëēĕėęěȅȇ"),
            ('i', "ìíỉĩịîïīĭįıǐȉȋ"),
            ('o', "òóỏõọôồốổỗộơờớởỡợöøōŏőǒȍȏ"),
            ('u', "ùúủũụưừứửữựûüūŭůűųǔȕȗ"),
            ('y', "ỳýỷỹỵÿŷ"),
            ('d', "đðď"),
            ('c', "çćĉċč"),
            ('g', "ĝğġģ"),
            ('h', "ĥħ"),
            ('j', "ĵ"),
            ('k', "ķ"),
            ('l', "ĺļľŀł"),
            ('n', "ñńņňŉ"),
            ('r', "ŕŗř"),
            ('s', "śŝşšș"),
            ('t', "ţťŧț"),
            ('w', "ŵ"),
            ('z', "źżž"),
        ];
        LETTERS.iter().flat_map(|(base, marked)| marked.chars().map(move |m| (m, *base))).collect()
    });
    table.get(&c).copied().unwrap_or(c)
}

/// The words of `text`: runs of letters and digits, a camel-case word split in its parts
/// (`addAnchorPoints` → add, anchor, points). Each entry is one word of the sequence and, for a
/// split word, the whole word too.
fn words(text: &str) -> Vec<(Vec<Word>, Option<Word>)> {
    let mut out = vec![];
    let mut run = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if is_invisible(c) {
            continue;
        }
        if c.is_alphanumeric() || is_combining(c) {
            run.push(c);
        } else if !run.is_empty() {
            let parts = camel_parts(&run);
            if parts.len() > 1 {
                out.push((parts.iter().map(|p| Word::new(p)).collect(), Some(Word::new(&run))));
            } else {
                out.push((vec![Word::new(&run)], None));
            }
            run.clear();
        }
    }
    out
}

/// `addAnchorPoints` → add, Anchor, Points; `SVGFilter` → SVG, Filter; other words whole.
fn camel_parts(word: &str) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    let mut parts = vec![];
    let mut start = 0;
    for i in 1..chars.len() {
        let (prev, cur, next) = (chars[i - 1], chars[i], chars.get(i + 1).copied());
        let lower_to_upper = prev.is_lowercase() && cur.is_uppercase();
        let acronym_end = prev.is_uppercase() && cur.is_uppercase() && next.is_some_and(char::is_lowercase);
        if lower_to_upper || acronym_end {
            parts.push(chars[start..i].iter().collect());
            start = i;
        }
    }
    parts.push(chars[start..].iter().collect());
    parts
}

/// The words of an intent, at most [`MAX_QUERY_WORDS`]; an intent of stop words only counts them
/// as words.
fn query_words(intent: &str) -> Vec<Word> {
    let mut all: Vec<Word> = words(intent).into_iter().flat_map(|(seq, _)| seq).collect();
    all.truncate(MAX_QUERY_WORDS);
    mark_stops(&mut all);
    if all.iter().all(|w| w.stop) {
        for w in &mut all {
            w.stop = false;
        }
    }
    all
}

/// How well a word of the intent matches a word of the index (`quality`, 0 to 1), and what the
/// match is worth (`weight`: the quality times the rarity of the word).
#[derive(Clone, Copy, Default)]
struct Match {
    quality: f32,
    weight: f32,
}

/// How well `q` matches each term:
/// - the same word: 1 (0.8 when `q` has diacritics and the term has others: "mờ" is not "mở");
/// - the start of a longer word ("rect" → rectangle) or a longer form of it ("corners" →
///   corner): 0.7;
/// - a word the index doesn't have, of five letters or more, one edit from the term: 0.6.
///
/// The match is worth its quality times the rarity of the word, as written: a word written with
/// diacritics is as rare as it is with them ("phóng" is rarer than "phong", which "phông" makes
/// common). A longer word matched by its start is worth no more than the word of the intent
/// itself (a rare compound like "selectinstances" doesn't make "select" weigh more). A stop
/// word matches only whole, and counts [`STOP_WEIGHT`] as much.
fn word_matches(q: &Word, terms: &[Term]) -> Vec<Match> {
    let own = terms.iter().filter(|t| t.folded == q.folded).map(|t| t.idf).reduce(f32::max);
    let ql = q.chars.len();
    let factor = if q.stop { STOP_WEIGHT } else { 1.0 };
    terms
        .iter()
        .map(|t| {
            let tl = t.chars.len();
            let (quality, rarity) = if t.folded == q.folded {
                let accents = q.has_marks() && q.plain != t.plain;
                (if accents { 0.8 } else { 1.0 }, if q.has_marks() && !accents { t.idf_plain } else { t.idf })
            } else if q.stop {
                (0.0, 0.0)
            } else if (ql >= 3 && t.folded.starts_with(q.folded.as_str())) || (tl >= 4 && ql <= tl + 3 && q.folded.starts_with(t.folded.as_str())) {
                (0.7, own.map_or(t.idf, |own| own.min(t.idf)))
            } else if own.is_none() && ql >= 5 && tl >= 4 && one_edit_apart(&q.chars, &t.chars) {
                (0.6, t.idf)
            } else {
                (0.0, 0.0)
            };
            Match { quality, weight: quality * rarity * factor }
        })
        .collect()
}

/// Are `a` and `b` (different) one letter changed, added, removed, or two neighbours swapped apart?
fn one_edit_apart(a: &[char], b: &[char]) -> bool {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    match long.len() - short.len() {
        0 => {
            let diff: Vec<usize> = (0..long.len()).filter(|&i| long[i] != short[i]).collect();
            match diff[..] {
                [_] => true,
                [i, j] => j == i + 1 && long[i] == short[j] && long[j] == short[i],
                _ => false,
            }
        }
        1 => {
            let first = (0..short.len()).find(|&i| long[i] != short[i]).unwrap_or(short.len());
            long[first + 1..] == short[first..]
        }
        _ => false,
    }
}

// ---------- index ----------

/// A word of the index, with its weight: rarer words weigh more (`ln(1 + N / commands with the
/// word)`), without diacritics (`idf`) and with them (`idf_plain`).
struct Term {
    plain: String,
    folded: String,
    chars: Vec<char>,
    idf: f32,
    idf_plain: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Label,
    Synonym,
    Id,
    Menu,
}

impl Kind {
    fn weight(self) -> f32 {
        match self {
            Kind::Label | Kind::Synonym => 3.0,
            Kind::Id => 2.0,
            Kind::Menu => 1.5,
        }
    }
}

/// Some text of a command: its words in order and, for camel-case words split up, the whole words.
struct Field {
    kind: Kind,
    seq: Vec<usize>,
    whole: Vec<usize>,
    /// The stop words of `seq`, and how many words of it aren't (what a label's coverage counts).
    stop: Vec<usize>,
    content: usize,
    effect: Option<&'static str>,
}

struct Doc {
    /// Index in the catalogue.
    pos: usize,
    id: String,
    label: String,
    label_vi: Option<&'static str>,
    menu: Vec<String>,
    ui: bool,
    fields: Vec<Field>,
}

struct Index {
    key: u64,
    terms: Vec<Term>,
    docs: Vec<Doc>,
}

/// The index of `list`, built once and kept while the catalogue stays the same.
fn index_for(list: &[Value]) -> Arc<Index> {
    static CACHE: Mutex<Option<Arc<Index>>> = Mutex::new(None);
    let key = catalogue_key(list);
    // A poisoned lock only means another search panicked; the cached index is still whole.
    let mut cache = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(index) = cache.as_ref().filter(|i| i.key == key) {
        return index.clone();
    }
    let index = Arc::new(build(list, key));
    *cache = Some(index.clone());
    index
}

fn text_of<'a>(c: &'a Value, key: &str) -> &'a str {
    c.get(key).and_then(Value::as_str).unwrap_or("")
}

fn menu_of(c: &Value) -> Vec<String> {
    c.get("menu").and_then(Value::as_array).map(|m| m.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

fn catalogue_key(list: &[Value]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    list.len().hash(&mut h);
    for c in list.iter().take(MAX_COMMANDS) {
        text_of(c, "id").hash(&mut h);
        text_of(c, "label").hash(&mut h);
        menu_of(c).hash(&mut h);
        c.get("ui").and_then(Value::as_bool).hash(&mut h);
    }
    h.finish()
}

/// The synonyms of each command id.
fn synonyms_of(id: &str) -> impl Iterator<Item = &'static synonyms::Synonym> + '_ {
    static BY_ID: OnceLock<HashMap<&'static str, Vec<&'static synonyms::Synonym>>> = OnceLock::new();
    let by_id = BY_ID.get_or_init(|| {
        let mut m: HashMap<&'static str, Vec<&'static synonyms::Synonym>> = HashMap::new();
        for s in SYNONYMS {
            m.entry(s.id).or_default().push(s);
        }
        m
    });
    by_id.get(id).into_iter().flatten().copied()
}

/// Builds the terms and documents of the index.
struct Builder {
    terms: Vec<Term>,
    by_plain: HashMap<String, usize>,
}

impl Builder {
    fn term(&mut self, w: Word) -> usize {
        if let Some(&i) = self.by_plain.get(&w.plain) {
            return i;
        }
        let i = self.terms.len();
        self.by_plain.insert(w.plain.clone(), i);
        self.terms.push(Term { chars: w.chars, plain: w.plain, folded: w.folded, idf: 0.0, idf_plain: 0.0 });
        i
    }

    fn field(&mut self, kind: Kind, text: &str, effect: Option<&'static str>) -> Option<Field> {
        let text: String = text.chars().take(MAX_FIELD_CHARS).collect();
        let (mut seq, mut whole, mut stop) = (vec![], vec![], vec![]);
        let runs = words(&text);
        let mut parts: Vec<Word> = runs.iter().flat_map(|(parts, _)| parts.iter().cloned()).collect();
        mark_stops(&mut parts);
        for p in parts {
            let is_stop = p.stop;
            let t = self.term(p);
            if is_stop {
                stop.push(t);
            }
            seq.push(t);
        }
        for (_, joined) in runs {
            whole.extend(joined.map(|w| self.term(w)));
        }
        let content = seq.iter().filter(|t| !stop.contains(t)).count();
        (!seq.is_empty()).then_some(Field { kind, seq, whole, stop, content, effect })
    }
}

fn build(list: &[Value], key: u64) -> Index {
    let mut b = Builder { terms: vec![], by_plain: HashMap::new() };
    let mut docs = vec![];
    // An id listed twice is one command, so a search never returns it twice. The listing kept is
    // the one that runs: the desktop app's menu command (`ui: true`, listed after the engine's), as
    // the app runs its menu handler for an id before the engine's; otherwise the first.
    let mut kept: HashMap<&str, (usize, bool)> = HashMap::new();
    for (pos, c) in list.iter().enumerate().take(MAX_COMMANDS) {
        let ui = c.get("ui").and_then(Value::as_bool) == Some(true);
        let entry = kept.entry(text_of(c, "id")).or_insert((pos, ui));
        if ui && !entry.1 {
            *entry = (pos, true);
        }
    }
    for (pos, c) in list.iter().enumerate().take(MAX_COMMANDS) {
        let id = text_of(c, "id");
        if id.is_empty() || kept.get(id).map(|k| k.0) != Some(pos) {
            continue;
        }
        let label = text_of(c, "label");
        let menu = menu_of(c);
        let label_vi = vietnamese(label);
        let menu_vi: Vec<&str> = menu.iter().map(|m| vietnamese(m).unwrap_or(m.as_str())).collect();
        let mut fields = vec![];
        fields.extend(b.field(Kind::Label, label, None));
        fields.extend(label_vi.and_then(|vi| b.field(Kind::Label, vi, None)));
        for s in synonyms_of(id) {
            for w in s.words {
                fields.extend(b.field(Kind::Synonym, w, s.effect));
            }
        }
        fields.extend(b.field(Kind::Id, id, None));
        fields.extend(b.field(Kind::Menu, &menu.join(" "), None));
        fields.extend(b.field(Kind::Menu, &menu_vi.join(" "), None));
        let ui = c.get("ui").and_then(Value::as_bool) == Some(true);
        docs.push(Doc { pos, id: id.to_string(), label: label.to_string(), label_vi, menu, ui, fields });
    }
    // How many commands have each word, without diacritics and with them.
    let (mut df, mut df_plain): (HashMap<&str, usize>, HashMap<&str, usize>) = (HashMap::new(), HashMap::new());
    for d in &docs {
        let mut seen: Vec<usize> = d.fields.iter().flat_map(|f| f.seq.iter().chain(&f.whole)).copied().collect();
        seen.sort_unstable();
        seen.dedup();
        let mut folded: Vec<&str> = seen.iter().filter_map(|&t| b.terms.get(t)).map(|t| t.folded.as_str()).collect();
        folded.sort_unstable();
        folded.dedup();
        for w in folded {
            *df.entry(w).or_default() += 1;
        }
        for t in seen.iter().filter_map(|&t| b.terms.get(t)) {
            *df_plain.entry(t.plain.as_str()).or_default() += 1;
        }
    }
    let n = docs.len().max(1) as f32;
    let rarity = |count: Option<&usize>| (1.0 + n / count.copied().unwrap_or(1).max(1) as f32).ln();
    let weights: Vec<(f32, f32)> = b.terms.iter().map(|t| (rarity(df.get(t.folded.as_str())), rarity(df_plain.get(t.plain.as_str())))).collect();
    for (t, (idf, idf_plain)) in b.terms.iter_mut().zip(weights) {
        t.idf = idf;
        t.idf_plain = idf_plain;
    }
    Index { key, terms: b.terms, docs }
}

// ---------- scoring ----------

/// The score of `d` for the intent whose words match the terms as `matches` says, and the effect
/// of the synonym that matched it best.
fn score(d: &Doc, words: &[Word], matches: &[Vec<Match>]) -> (f32, Option<&'static str>) {
    let at = |i: usize, t: usize| matches.get(i).and_then(|row| row.get(t)).copied().unwrap_or_default();
    let good = |i: usize, t: usize| at(i, t).quality >= GOOD_MATCH;
    let n = matches.len();
    let stop = |i: usize| words.get(i).is_some_and(|w| w.stop);
    let content = (0..n).filter(|&i| !stop(i)).count();
    let mut best_word = vec![0.0f32; n];
    let (mut phrase, mut cover) = (0.0f32, 0.0f32);
    let (mut best_field, mut effect) = (0.0f32, None);
    for f in &d.fields {
        let w = f.kind.weight();
        let mut field_score = 0.0;
        let mut found = 0;
        for (i, best) in best_word.iter_mut().enumerate() {
            let m = f.seq.iter().chain(&f.whole).map(|&t| at(i, t).weight).fold(0.0f32, f32::max);
            *best = best.max(w * m);
            field_score += w * m;
            found += usize::from(m > 0.0 && !stop(i));
        }
        // Words of the intent side by side in the field.
        let mut pairs = 0.0;
        for i in 1..n {
            let side_by_side = f.seq.windows(2).filter(|p| good(i - 1, p[0]) && good(i, p[1]));
            pairs += side_by_side.map(|p| 0.5 * w * (at(i - 1, p[0]).weight + at(i, p[1]).weight) / 2.0).fold(0.0f32, f32::max);
        }
        phrase = phrase.max(pairs);
        field_score += pairs;
        // How much of a label (or synonym) the intent covers, and how much of the intent it holds.
        if matches!(f.kind, Kind::Label | Kind::Synonym) && f.content > 0 && content > 0 {
            let covered = f.seq.iter().filter(|&&t| !f.stop.contains(&t) && (0..n).any(|i| !stop(i) && good(i, t))).count();
            let part = (covered as f32 / f.content as f32).min(1.0) * (found as f32 / content as f32);
            cover = cover.max(w * part);
        }
        if field_score > best_field {
            best_field = field_score;
            effect = if f.kind == Kind::Synonym { f.effect } else { None };
        }
    }
    (best_word.iter().sum::<f32>() + phrase + cover, effect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_drops_diacritics_and_case() {
        assert_eq!(fold("Làm mờ"), "lam mo");
        assert_eq!(fold("ĐƯỜNG DẪN"), "duong dan");
        assert_eq!(fold("chuyển sắc"), "chuyen sac");
        // Decomposed: a, then its marks.
        assert_eq!(fold("a\u{0302}\u{0300}m"), "am");
        assert_eq!(fold("Crème brûlée"), "creme brulee");
        assert_eq!(fold("tỷ lệ ỹ ỵ"), "ty le y y");
    }

    #[test]
    fn every_vietnamese_letter_folds_to_its_base() {
        let vowels = [
            ('a', "aàáảãạăằắẳẵặâầấẩẫậ"),
            ('e', "eèéẻẽẹêềếểễệ"),
            ('i', "iìíỉĩị"),
            ('o', "oòóỏõọôồốổỗộơờớởỡợ"),
            ('u', "uùúủũụưừứửữự"),
            ('y', "yỳýỷỹỵ"),
            ('d', "dđ"),
        ];
        for (base, letters) in vowels {
            for c in letters.chars() {
                assert_eq!(fold(&c.to_string()), base.to_string(), "{c}");
                assert_eq!(fold(&c.to_uppercase().to_string()), base.to_string(), "{c} upper");
            }
        }
    }

    /// Every Vietnamese vowel decomposed, as a keyboard or system that writes letters and marks
    /// apart writes it (canonical order: horn, then dot below, then the other marks).
    const DECOMPOSED_VOWELS: &str = "a\u{0300}a\u{0301}a\u{0309}a\u{0303}a\u{0323}a\u{0306}a\u{0306}\u{0300}a\u{0306}\u{0301}a\u{0306}\u{0309}a\u{0306}\u{0303}a\u{0323}\u{0306}a\u{0302}a\u{0302}\u{0300}a\u{0302}\u{0301}a\u{0302}\u{0309}a\u{0302}\u{0303}a\u{0323}\u{0302}e\u{0300}e\u{0301}e\u{0309}e\u{0303}e\u{0323}e\u{0302}e\u{0302}\u{0300}e\u{0302}\u{0301}e\u{0302}\u{0309}e\u{0302}\u{0303}e\u{0323}\u{0302}i\u{0300}i\u{0301}i\u{0309}i\u{0303}i\u{0323}o\u{0300}o\u{0301}o\u{0309}o\u{0303}o\u{0323}o\u{0302}o\u{0302}\u{0300}o\u{0302}\u{0301}o\u{0302}\u{0309}o\u{0302}\u{0303}o\u{0323}\u{0302}o\u{031b}o\u{031b}\u{0300}o\u{031b}\u{0301}o\u{031b}\u{0309}o\u{031b}\u{0303}o\u{031b}\u{0323}u\u{0300}u\u{0301}u\u{0309}u\u{0303}u\u{0323}u\u{031b}u\u{031b}\u{0300}u\u{031b}\u{0301}u\u{031b}\u{0309}u\u{031b}\u{0303}u\u{031b}\u{0323}y\u{0300}y\u{0301}y\u{0309}y\u{0303}y\u{0323}";

    #[test]
    fn a_decomposed_vowel_is_the_vowel() {
        let composed = "àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵ";
        assert_eq!(compose(DECOMPOSED_VOWELS), composed);
        assert_eq!(compose(composed), composed);
        // Marks in another order, and a vowel written half composed.
        assert_eq!(compose("a\u{0302}\u{0323} o\u{0300}\u{031b} \u{01a1}\u{0300} \u{1ea1}\u{0302}"), "ậ ờ ờ ậ");
        // "mờ" (blur) and "mở" (open) stay apart, written either way.
        assert_eq!(Word::new("mo\u{031b}\u{0300}").plain, "mờ");
        assert_eq!(Word::new("MO\u{031b}\u{0309}").plain, "mở");
        // Marks that make no Vietnamese vowel are kept as written; folding drops them.
        assert_eq!(compose("u\u{0308}"), "u\u{0308}");
        assert_eq!(compose("a\u{0300}\u{0301}"), "a\u{0300}\u{0301}");
        assert_eq!(compose("n\u{0303}"), "n\u{0303}");
        assert_eq!(fold(&compose("u\u{0308}")), "u");
    }

    #[test]
    fn an_invisible_character_leaves_a_word_whole() {
        for intent in ["gr\u{200b}oup", "gro\u{200d}up", "g\u{feff}roup", "gro\u{00ad}u\u{2060}p", "gr\u{200c}oup", "gr\u{200e}ou\u{200f}p"] {
            let got: Vec<String> = query_words(intent).into_iter().map(|w| w.plain).collect();
            assert_eq!(got, ["group"], "{intent:?}");
        }
        let got: Vec<String> = query_words("làm\u{200b} mờ").into_iter().map(|w| w.plain).collect();
        assert_eq!(got, ["làm", "mờ"]);
    }

    #[test]
    fn an_id_listed_twice_is_found_once() {
        let catalogue = json!([
            {"id": "object.group", "label": "Group", "menu": ["Object", "Group"]},
            {"id": "object.ungroup", "label": "Ungroup", "menu": ["Object", "Ungroup"]},
            {"id": "object.group", "label": "Group", "ui": true},
        ]);
        let found = search(&catalogue, "group", 5, false).unwrap();
        let ids: Vec<&str> = found["results"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
        assert_eq!(ids.iter().filter(|id| **id == "object.group").count(), 1, "{found}");
        // The menu's listing is kept, as the app runs its menu handler first.
        let group = found["results"].as_array().unwrap().iter().find(|r| r["id"] == "object.group").unwrap();
        assert_eq!(group["ui"], true, "{group}");
        // Two engine listings: the first.
        let catalogue = json!([
            {"id": "object.group", "label": "Group", "params": "{first}"},
            {"id": "object.group", "label": "Group", "params": "{second}"},
        ]);
        let found = search(&catalogue, "group", 5, false).unwrap();
        assert_eq!(found["results"].as_array().unwrap().len(), 1, "{found}");
        assert_eq!(found["results"][0]["params"], "{first}", "{found}");
    }

    #[test]
    fn words_split_ids_and_camel_case() {
        let got: Vec<Vec<String>> =
            words("object.path.addAnchorPoints SVGFilter 3D").into_iter().map(|(seq, _)| seq.into_iter().map(|w| w.plain).collect()).collect();
        assert_eq!(got, [vec!["object"], vec!["path"], vec!["add", "anchor", "points"], vec!["svg", "filter"], vec!["3d"]]);
        let (_, whole) = &words("addAnchorPoints")[0];
        assert_eq!(whole.as_ref().map(|w| w.plain.as_str()), Some("addanchorpoints"));
    }

    #[test]
    fn one_edit_apart_takes_one_change() {
        for (a, b) in
            [("gruop", "group"), ("rectangel", "rectangle"), ("dupliate", "duplicate"), ("transparancy", "transparency"), ("allign", "align")]
        {
            let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
            assert!(one_edit_apart(&a, &b), "{a:?} {b:?}");
            assert!(one_edit_apart(&b, &a), "{b:?} {a:?}");
        }
        for (a, b) in [("group", "group"), ("group", "grape"), ("align", "alignment"), ("abcde", "badce"), ("", "ab")] {
            let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
            assert!(!one_edit_apart(&a, &b), "{a:?} {b:?}");
        }
    }

    #[test]
    fn stop_words_are_compared_as_written() {
        let stops = |intent: &str| query_words(intent).into_iter().map(|w| (w.plain, w.stop)).collect::<Vec<_>>();
        let owned = |v: &[(&str, bool)]| v.iter().map(|(w, s)| (w.to_string(), *s)).collect::<Vec<_>>();
        assert_eq!(stops("group the objects"), owned(&[("group", false), ("the", true), ("objects", false)]));
        // Vietnamese words that fold to English stop words are words.
        assert_eq!(stops("màu tô"), owned(&[("màu", false), ("tô", false)]));
        assert_eq!(stops("đổ bóng căn ẩn"), owned(&[("đổ", false), ("bóng", false), ("căn", false), ("ẩn", false)]));
        assert_eq!(stops("cửa của"), owned(&[("cửa", false), ("của", true)]));
        // In a text with diacritics, a word without them is a word: "in" is print.
        assert_eq!(stops("in tài liệu"), owned(&[("in", false), ("tài", false), ("liệu", false)]));
        assert_eq!(stops("print to file"), owned(&[("print", false), ("to", true), ("file", false)]));
        // An intent of stop words only.
        assert_eq!(stops("the"), owned(&[("the", false)]));
        for w in STOP_WORDS {
            assert_eq!(fold(w), *w, "written without diacritics");
        }
        for w in STOP_WORDS_MARKED {
            assert_ne!(fold(w), *w, "written with diacritics");
        }
    }

    #[test]
    fn params_are_cut_at_a_character() {
        let long = "é".repeat(500);
        let s = short(&long);
        assert_eq!(s.chars().count(), PARAMS_CHARS);
        assert!(s.ends_with('…'));
        assert_eq!(short("{}"), "{}");
    }

    #[test]
    fn the_vietnamese_labels_parse() {
        assert!(vi_labels().len() > 1000, "{}", vi_labels().len());
        assert_eq!(vietnamese("Group"), Some("Nhóm"));
        assert_eq!(vietnamese("Object"), Some("Đối tượng"));
    }
}
