pub const MIN_QUERY_LEN: usize = 3;
pub const MAX_QUERY_LEN: usize = 64;
pub const DEFAULT_LIMIT: usize = 20;
pub const MAX_LIMIT: usize = 50;
pub const MAX_OFFSET: usize = 500;

const BARE_ALEF: char = 'ا';
const YA: char = 'ي';
const HA: char = 'ه';

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NormalizedMap {
    pub normalized: String,
    pub starts: Vec<u32>,
    pub ends: Vec<u32>,
}

impl NormalizedMap {
    pub fn chars(&self) -> Vec<char> {
        self.normalized.chars().collect()
    }
}

fn is_removed(c: char) -> bool {
    matches!(
        c,
        '\u{064B}'..='\u{0658}' | '\u{0640}' | '\u{0670}' | '\u{06DD}'
    )
}

pub(crate) fn finish(mut values: Vec<(char, u32, u32)>) -> NormalizedMap {
    if values.last().is_some_and(|v| v.0 == ' ') {
        values.pop();
    }
    let mut out = NormalizedMap {
        normalized: String::with_capacity(values.len() * 2),
        starts: Vec::with_capacity(values.len()),
        ends: Vec::with_capacity(values.len()),
    };
    for (value, start, end) in values {
        out.normalized.push(value);
        out.starts.push(start);
        out.ends.push(end);
    }
    out
}

pub(crate) fn push_unit(values: &mut Vec<(char, u32, u32)>, value: char, start: u32, end: u32) {
    if value.is_whitespace() {
        let Some(last) = values.last_mut() else {
            return;
        };
        if last.0 == ' ' {
            last.2 = end;
            return;
        }
        values.push((' ', start, end));
        return;
    }
    values.push((value, start, end));
}

fn fold_arabic(c: char) -> char {
    match c {
        'آ' | 'أ' | 'إ' | 'ٱ' => BARE_ALEF,
        'ى' => YA,
        'ة' => HA,
        other => other,
    }
}

pub fn normalize_arabic_with_map(input: &str) -> NormalizedMap {
    let mut values: Vec<(char, u32, u32)> = Vec::with_capacity(input.len() / 2);
    for (at, c) in input.char_indices() {
        let start = at as u32;
        let end = (at + c.len_utf8()) as u32;
        if is_removed(c) {
            if let Some(last) = values.last_mut() {
                last.2 = end;
            }
            continue;
        }
        push_unit(&mut values, fold_arabic(c), start, end);
    }
    finish(values)
}

pub fn normalize_arabic(input: &str) -> String {
    normalize_arabic_with_map(input).normalized
}

pub fn scalar_len(s: &str) -> usize {
    s.chars().count()
}

fn is_ornament(c: char) -> bool {
    matches!(c, '\u{06D6}'..='\u{06DC}' | '\u{06DE}'..='\u{06ED}')
}

pub fn is_eligible_query(norm: &str) -> bool {
    let len = scalar_len(norm);
    if !(1..=MAX_QUERY_LEN).contains(&len) {
        return false;
    }
    len >= MIN_QUERY_LEN || norm.chars().any(is_ornament)
}

pub(crate) fn char_occurrences(hay: &str, needle: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if needle.is_empty() {
        return out;
    }
    let needle_chars = needle.chars().count();
    let mut chars_before = 0usize;
    let mut byte_cursor = 0usize;
    for (byte, _) in hay.match_indices(needle) {
        chars_before += hay[byte_cursor..byte].chars().count();
        byte_cursor = byte;
        out.push((chars_before, chars_before + needle_chars - 1));
    }
    out
}

pub fn clamp_page(limit: usize, offset: usize) -> (usize, usize) {
    (limit.min(MAX_LIMIT), offset.min(MAX_OFFSET))
}
