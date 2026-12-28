//! The rules of the "Filter by" strip: what is asked of a file's name, type, size and dates, and the sizes and dates as people type
//! them ("1.5 GB", "27/12/2026", "2025"). Which rule was chosen and what it is called is the app's; here is only what it keeps.

use std::collections::BTreeSet;

use chrono::{Datelike, Days, Months, NaiveDate};

use crate::entry::{Entry, contains_folded, fold_case};

/// One rule, ready to be asked about every file of a folder. A file is shown when all of them keep it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    Name { test: NameTest, not: bool },
    /// Extensions in lower case; the empty one stands for files without any.
    Ext { exts: BTreeSet<String>, not: bool },
    /// Any of these spans of time (from, up to but without), in Unix milliseconds.
    Time { created: bool, spans: Vec<(i64, i64)> },
    /// The smallest and the largest size.
    Size { least: u64, most: u64, not: bool },
    FilesOnly,
    FoldersOnly,
}

/// The texts are folded (see [`words`]), and any of them is enough.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameTest {
    Has(Vec<String>),
    Is(Vec<String>),
    Starts(Vec<String>),
    Ends(Vec<String>),
    Matches(Pattern),
}

/// A regular expression, compared by its text.
#[derive(Debug, Clone)]
pub struct Pattern(regex::Regex);

impl Pattern {
    /// Without case, like the rest of the filter. `None` while it is not a whole expression yet.
    pub fn new(text: &str) -> Option<Self> {
        regex::RegexBuilder::new(text).case_insensitive(true).build().ok().map(Self)
    }
}

impl PartialEq for Pattern {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_str() == other.0.as_str()
    }
}
impl Eq for Pattern {}

/// The parts of a typed text, folded: "kick; snare" is either of the two.
pub fn words(text: &str) -> Vec<String> {
    text.split(';').map(|w| fold_case(w.trim())).filter(|w| !w.is_empty()).collect()
}

/// The extensions of a typed list: "wav, .MP3 *.ogg".
pub fn ext_list(text: &str) -> BTreeSet<String> {
    let parts = text.split([',', ';', ' ']).map(|e| e.trim_start_matches(['*', '.']).to_lowercase());
    parts.filter(|e| !e.is_empty()).collect()
}

impl NameTest {
    fn finds(&self, name: &str) -> bool {
        match self {
            Self::Has(words) => words.iter().any(|w| contains_folded(name, w)),
            Self::Matches(pattern) => pattern.0.is_match(name),
            Self::Is(words) => either_name(name, |n| words.iter().any(|w| n == w)),
            Self::Starts(words) => {
                let name = fold_case(name);
                words.iter().any(|w| name.starts_with(w.as_str()))
            }
            Self::Ends(words) => either_name(name, |n| words.iter().any(|w| n.ends_with(w.as_str()))),
        }
    }
}

/// Asks about the whole name and about the name without its extension, which the list may not show.
fn either_name(name: &str, test: impl Fn(&str) -> bool) -> bool {
    let name = fold_case(name);
    test(&name) || name.rsplit_once('.').is_some_and(|(stem, _)| !stem.is_empty() && test(stem))
}

impl Rule {
    /// Folders are judged by their name only: hiding one for its type, size or date would put what is in it out of reach.
    pub fn keeps(&self, e: &Entry) -> bool {
        match self {
            Self::Name { test, not } => (test.finds(&e.name) || e.label.as_deref().is_some_and(|l| test.finds(l))) != *not,
            Self::FilesOnly => !e.is_dir(),
            Self::FoldersOnly => e.is_dir(),
            _ if e.is_dir() => true,
            Self::Ext { exts, not } => exts.contains(&*e.ext) != *not,
            Self::Time { created, spans } => {
                let at = if *created { e.created_ms } else { e.modified_ms };
                // (0 is a time that is not known, not 1970)
                at != 0 && spans.iter().any(|(from, to)| (*from..*to).contains(&at))
            }
            Self::Size { least, most, not } => (*least..=*most).contains(&e.size) != *not,
        }
    }
}

/// A size as it was typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub bytes: u64,
    /// The sizes that are written like this one: "10 MB" is said of a file of 10.2 MB too.
    pub least: u64,
    pub most: u64,
}

/// "10", "1.5 GB", "1,5gb", "500k". `unit` is the power of the base meant by a number alone (1 = KB, 2 = MB).
pub fn parse_size(text: &str, unit: u32, decimal: bool) -> Option<Size> {
    let text = text.trim().to_lowercase();
    let split = text.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ','))).unwrap_or(text.len());
    let (number, name) = text.split_at(split);
    let power = match name.trim() {
        "" => unit,
        "b" | "byte" | "bytes" | "bayt" => 0,
        "k" | "kb" | "kib" => 1,
        "m" | "mb" | "mib" => 2,
        "g" | "gb" | "gib" => 3,
        "t" | "tb" | "tib" => 4,
        _ => return None,
    };
    let number = plain_number(number);
    let value: f64 = number.parse().ok()?;
    let step = if decimal { 1000f64 } else { 1024f64 }.powi(power as i32);
    let decimals = number.split_once('.').map_or(0, |(_, d)| d.len()) as i32;
    let half = 0.5 * 10f64.powi(-decimals) * step;
    let bytes = (value * step).round();
    let (least, most) = if power == 0 { (bytes, bytes) } else { ((value * step - half).max(0.).ceil(), (value * step + half).ceil() - 1.) };
    Some(Size { bytes: bytes as u64, least: least as u64, most: most as u64 })
}

/// A comma is a decimal mark ("1,5") unless three digits follow it ("1,500").
fn plain_number(text: &str) -> String {
    let thousands = text.contains('.') || text.split(',').skip(1).all(|part| part.len() == 3);
    if thousands { text.replace(',', "") } else { text.replace(',', ".") }
}

/// Which part of a date comes first where the user lives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DateOrder {
    #[default]
    DayFirst,
    MonthFirst,
    YearFirst,
}

impl DateOrder {
    /// The date [`Self::sample`] as the system writes it.
    pub fn of_sample(written: &str) -> Self {
        let at = |part: &str| written.find(part).unwrap_or(usize::MAX);
        let (day, year) = (at("22"), at("33"));
        // (the month may be a name)
        let first = written.find(|c: char| c.is_alphanumeric()).unwrap_or(0);
        if year <= first + 2 {
            Self::YearFirst
        } else if day == first {
            Self::DayFirst
        } else {
            Self::MonthFirst
        }
    }

    /// A date whose day, month and year cannot be taken for each other.
    pub fn sample() -> NaiveDate {
        NaiveDate::from_ymd_opt(2033, 11, 22).unwrap_or_default()
    }
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/// The days a typed date stands for, the first one and the one after the last: a day ("27/12/2026", "2026-12-27", "27 dec"), a month
/// ("12/2026", "dec 2026") or a year ("2026"). `today` gives the year when none was typed.
pub fn parse_days(text: &str, order: DateOrder, today: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let mut month = None;
    let mut numbers: Vec<&str> = Vec::new();
    for part in text.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()) {
        if part.chars().all(|c| c.is_ascii_digit()) {
            numbers.push(part);
        } else {
            let name = part.to_lowercase();
            let found = MONTHS.iter().position(|m| name.starts_with(m))? as u32 + 1;
            if month.replace(found).is_some() {
                return None;
            }
        }
    }
    let year = |s: &str| match s.len() {
        4 => s.parse().ok().filter(|y| *y >= 1601),
        2 => s.parse::<i32>().ok().map(|y| 2000 + y),
        _ => None,
    };
    let small = |s: &str| (s.len() <= 2).then(|| s.parse::<u32>().ok()).flatten();
    let one_day = |y: i32, m: u32, d: u32| NaiveDate::from_ymd_opt(y, m, d).and_then(|from| Some((from, from.checked_add_days(Days::new(1))?)));
    let whole_month = |y: i32, m: u32| NaiveDate::from_ymd_opt(y, m, 1).and_then(|from| Some((from, from.checked_add_months(Months::new(1))?)));
    // (a day that can only be the month, or the other way round, is taken as what it can be: "27/12" where the month comes first)
    let day_month = |y: i32, a: u32, b: u32| {
        let (d, m) = if order == DateOrder::DayFirst { (a, b) } else { (b, a) };
        one_day(y, m, d).or_else(|| one_day(y, d, m))
    };
    match (month, numbers.as_slice()) {
        (None, [y]) if y.len() == 4 => {
            let y = year(y)?;
            Some((NaiveDate::from_ymd_opt(y, 1, 1)?, NaiveDate::from_ymd_opt(y + 1, 1, 1)?))
        }
        (None, [y, m]) | (None, [m, y]) if y.len() == 4 => whole_month(year(y)?, small(m)?),
        (None, [a, b]) => day_month(today.year(), small(a)?, small(b)?),
        (None, [y, m, d]) if y.len() == 4 || order == DateOrder::YearFirst => one_day(year(y)?, small(m)?, small(d)?),
        (None, [a, b, y]) => day_month(year(y)?, small(a)?, small(b)?),
        (Some(m), []) => whole_month(today.year(), m),
        (Some(m), [y]) if y.len() == 4 => whole_month(year(y)?, m),
        (Some(m), [d]) => one_day(today.year(), m, small(d)?),
        (Some(m), [y, d]) if y.len() == 4 => one_day(year(y)?, m, small(d)?),
        (Some(m), [d, y]) => one_day(year(y)?, m, small(d)?),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::EntryKind;

    fn file(name: &str, size: u64, modified: i64) -> Entry {
        Entry::new(name, EntryKind::File, size, modified, 0, 0)
    }

    fn name_keeps(test: NameTest, name: &str) -> bool {
        Rule::Name { test, not: false }.keeps(&file(name, 0, 0))
    }

    #[test]
    fn a_name_is_compared_with_and_without_its_extension() {
        assert!(name_keeps(NameTest::Has(words("KICK; snare")), "808 Snare.wav"));
        assert!(!name_keeps(NameTest::Has(words("kick; snare")), "hat.wav"));
        assert!(name_keeps(NameTest::Is(words("Kick")), "kick.wav") && name_keeps(NameTest::Is(words("kick.wav")), "kick.wav"));
        assert!(!name_keeps(NameTest::Is(words("kick")), "kick 2.wav"));
        assert!(name_keeps(NameTest::Starts(words("below")), "below_zero.mp3") && !name_keeps(NameTest::Starts(words("zero")), "below_zero.mp3"));
        assert!(name_keeps(NameTest::Ends(words("_v2")), "mix_v2.mp3") && name_keeps(NameTest::Ends(words(".mp3")), "mix_v2.mp3"));
        assert!(name_keeps(NameTest::Matches(Pattern::new(r"_v\d+\.").unwrap()), "MIX_V12.mp3"));
        assert!(Pattern::new("(").is_none(), "half an expression is not one yet");
    }

    #[test]
    fn a_folder_is_judged_by_its_name_alone() {
        let folder = Entry::new("samples", EntryKind::Dir, 0, 0, 0, 0);
        assert!(!Rule::Name { test: NameTest::Has(words("kick")), not: false }.keeps(&folder));
        assert!(Rule::Name { test: NameTest::Has(words("kick")), not: true }.keeps(&folder));
        assert!(Rule::Size { least: 10, most: 20, not: false }.keeps(&folder));
        assert!(Rule::Ext { exts: ext_list("wav"), not: false }.keeps(&folder));
        assert!(!Rule::FilesOnly.keeps(&folder) && Rule::FoldersOnly.keeps(&folder));
    }

    #[test]
    fn extensions_are_typed_in_any_way() {
        assert_eq!(ext_list("wav, .MP3;*.ogg  flac"), ["flac", "mp3", "ogg", "wav"].map(String::from).into());
        assert!(!Rule::Ext { exts: ext_list("wav"), not: true }.keeps(&file("a.WAV", 0, 0)));
    }

    #[test]
    fn a_time_that_is_not_known_is_in_no_span() {
        let rule = Rule::Time { created: false, spans: vec![(i64::MIN, 100), (200, 300)] };
        assert!(rule.keeps(&file("a", 0, 99)) && rule.keeps(&file("a", 0, 200)));
        assert!(!rule.keeps(&file("a", 0, 100)) && !rule.keeps(&file("a", 0, 300)) && !rule.keeps(&file("a", 0, 0)));
    }

    #[test]
    fn sizes_are_read_as_they_are_typed() {
        let bytes = |text: &str| parse_size(text, 2, false).map(|s| s.bytes);
        assert_eq!(bytes("10"), Some(10 << 20));
        assert_eq!(bytes("1.5 GB"), Some(3 << 29));
        assert_eq!(bytes("1,5gb"), bytes("1.5 GB"));
        assert_eq!(bytes("1,500 KB"), Some(1500 << 10));
        assert_eq!(bytes("500k"), Some(500 << 10));
        assert_eq!(bytes("0"), Some(0));
        assert_eq!(parse_size("10 mb", 1, true).map(|s| s.bytes), Some(10_000_000));
        for wrong in ["", "mb", "10 apples", "1.2.3", "-5"] {
            assert_eq!(bytes(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn a_size_is_also_what_rounds_to_it() {
        let size = parse_size("10 MB", 2, false).unwrap();
        let span = size.least..=size.most;
        assert!(span.contains(&(10 << 20)) && span.contains(&(10 * (1 << 20) + 400_000)) && !span.contains(&(11 << 20)));
        let exact = parse_size("512 b", 2, false).unwrap();
        assert_eq!((exact.least, exact.most), (512, 512));
        let zero = parse_size("0", 2, false).unwrap();
        assert_eq!(zero.least, 0);
    }

    #[test]
    fn dates_are_read_as_they_are_typed() {
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let today = day(2026, 12, 27);
        let read = |text: &str, order| parse_days(text, order, today);
        let christmas = Some((day(2025, 12, 24), day(2025, 12, 25)));
        for text in ["24/12/2025", "24.12.25", "2025-12-24", "24 Dec 2025", "December 24, 2025"] {
            assert_eq!(read(text, DateOrder::DayFirst), christmas, "{text}");
        }
        assert_eq!(read("12/24/2025", DateOrder::MonthFirst), christmas);
        assert_eq!(read("24/12/2025", DateOrder::MonthFirst), christmas, "24 is no month");
        assert_eq!(read("3/4", DateOrder::MonthFirst), Some((day(2026, 3, 4), day(2026, 3, 5))));
        assert_eq!(read("3/4", DateOrder::DayFirst), Some((day(2026, 4, 3), day(2026, 4, 4))));
        assert_eq!(read("2025", DateOrder::DayFirst), Some((day(2025, 1, 1), day(2026, 1, 1))));
        assert_eq!(read("12/2025", DateOrder::DayFirst), Some((day(2025, 12, 1), day(2026, 1, 1))));
        assert_eq!(read("feb 2024", DateOrder::DayFirst), Some((day(2024, 2, 1), day(2024, 3, 1))));
        for wrong in ["", "2", "202", "31/2/2025", "soon", "1/2/3/4", "0001"] {
            assert_eq!(read(wrong, DateOrder::DayFirst), None, "{wrong:?}");
        }
    }

    #[test]
    fn the_order_is_taken_from_a_written_date() {
        for (written, order) in [
            ("22/11/2033", DateOrder::DayFirst),
            ("22-Nov-33", DateOrder::DayFirst),
            ("11/22/2033", DateOrder::MonthFirst),
            ("Nov 22, 2033", DateOrder::MonthFirst),
            ("2033-11-22", DateOrder::YearFirst),
            ("33.11.22", DateOrder::YearFirst),
        ] {
            assert_eq!(DateOrder::of_sample(written), order, "{written}");
        }
    }
}
