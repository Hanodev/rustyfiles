//! The rules added with "+ Filter" in the strip: what each one is about, how it compares, and what was typed or ticked for it.
//! `rf_core::rules` does the comparing; a rule that is not filled in yet, or whose text cannot be read, keeps every file.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{DateTime, Datelike, Days, Duration, Local, Months, NaiveDate, TimeZone};
use rf_core::rules::{self, DateOrder, NameTest, Pattern, Rule as Test};
use rf_ui::IconName as L;

use super::{FileType, exts_of};
use crate::t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Field {
    Name,
    Type,
    Size,
    Modified,
    Created,
    Tags,
    Kind,
}

impl Field {
    pub const ALL: [Self; 7] = [Self::Name, Self::Type, Self::Size, Self::Modified, Self::Created, Self::Tags, Self::Kind];

    pub fn look(self) -> (L, &'static str) {
        match self {
            Self::Name => (L::CaseSensitive, t!("Ad")),
            Self::Type => (L::FileType, t!("Tür")),
            Self::Size => (L::HardDrive, t!("Boyut")),
            Self::Modified => (L::CalendarDays, t!("Değiştirme tarihi")),
            Self::Created => (L::CalendarPlus, t!("Oluşturma tarihi")),
            Self::Tags => (L::Tag, t!("Etiketler")),
            Self::Kind => (L::Files, t!("Dosya veya klasör")),
        }
    }

    /// The first one is what a new rule starts with.
    pub fn ops(self) -> &'static [Op] {
        match self {
            Self::Name => &[Op::Has, Op::HasNot, Op::Is, Op::IsNot, Op::Starts, Op::Ends, Op::Matches],
            Self::Type => &[Op::Is, Op::IsNot],
            Self::Size => &[Op::More, Op::Less, Op::Is, Op::IsNot, Op::Between],
            Self::Modified | Self::Created => &[Op::Is, Op::Less, Op::More, Op::Between, Op::Last],
            Self::Tags => &[Op::Has, Op::All, Op::HasNot, Op::Empty, Op::Filled],
            Self::Kind => &[Op::Files, Op::Folders],
        }
    }

    pub fn is_date(self) -> bool {
        matches!(self, Self::Modified | Self::Created)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Op {
    Has,
    HasNot,
    All,
    Is,
    IsNot,
    Starts,
    Ends,
    Matches,
    Less,
    More,
    Between,
    Last,
    Empty,
    Filled,
    Files,
    Folders,
}

impl Op {
    pub fn label(self, field: Field) -> &'static str {
        match self {
            Self::Has if field == Field::Tags => t!("Herhangi biri var"),
            Self::HasNot if field == Field::Tags => t!("Hiçbiri yok"),
            Self::Has => t!("İçerir"),
            Self::HasNot => t!("İçermez"),
            Self::All => t!("Tümü var"),
            Self::Is => t!("Eşittir"),
            Self::IsNot => t!("Eşit değildir"),
            Self::Starts => t!("Şununla başlar"),
            Self::Ends => t!("Şununla biter"),
            Self::Matches => t!("Düzenli ifade"),
            Self::Less if field.is_date() => t!("Şu tarihten önce"),
            Self::More if field.is_date() => t!("Şu tarihten sonra"),
            Self::Less => t!("Daha küçük"),
            Self::More => t!("Daha büyük"),
            Self::Between => t!("Arasında"),
            Self::Last => t!("Son süre içinde"),
            Self::Empty => t!("Etiketi yok"),
            Self::Filled => t!("Etiketi var"),
            Self::Files => t!("Yalnızca dosyalar"),
            Self::Folders => t!("Yalnızca klasörler"),
        }
    }
}

/// The days that are picked with a click instead of typed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Period {
    Today,
    Yesterday,
    ThisWeek,
    LastWeek,
    ThisMonth,
    LastMonth,
    ThisYear,
    LastYear,
}

impl Period {
    pub const ALL: [Self; 8] =
        [Self::Today, Self::Yesterday, Self::ThisWeek, Self::LastWeek, Self::ThisMonth, Self::LastMonth, Self::ThisYear, Self::LastYear];

    pub fn label(self) -> &'static str {
        match self {
            Self::Today => t!("Bugün"),
            Self::Yesterday => t!("Dün"),
            Self::ThisWeek => t!("Bu hafta"),
            Self::LastWeek => t!("Geçen hafta"),
            Self::ThisMonth => t!("Bu ay"),
            Self::LastMonth => t!("Geçen ay"),
            Self::ThisYear => t!("Bu yıl"),
            Self::LastYear => t!("Geçen yıl"),
        }
    }

    /// The first day and the one after the last. Weeks begin on Monday.
    fn days(self, today: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
        let week = today - Days::new(today.weekday().num_days_from_monday().into());
        let month = today.with_day(1)?;
        let year = month.with_month(1)?;
        Some(match self {
            Self::Today => (today, today + Days::new(1)),
            Self::Yesterday => (today - Days::new(1), today),
            Self::ThisWeek => (week, week + Days::new(7)),
            Self::LastWeek => (week - Days::new(7), week),
            Self::ThisMonth => (month, month + Months::new(1)),
            Self::LastMonth => (month - Months::new(1), month),
            Self::ThisYear => (year, year + Months::new(12)),
            Self::LastYear => (year - Months::new(12), year),
        })
    }
}

/// What a typed date is read with.
#[derive(Clone, Copy)]
pub(super) struct Clock {
    pub now: DateTime<Local>,
    pub order: DateOrder,
}

impl Clock {
    pub fn read() -> Self {
        let sample = midnight(DateOrder::sample()).unwrap_or_default();
        Self { now: Local::now(), order: DateOrder::of_sample(&rf_core::format::local_date(&sample)) }
    }
}

fn midnight(day: NaiveDate) -> Option<DateTime<Local>> {
    // (a clock put forward at midnight skips it: that day begins an hour later)
    let hours = (0..3).filter_map(|h| day.and_hms_opt(h, 0, 0));
    hours.filter_map(|at| Local.from_local_datetime(&at).earliest()).next()
}

fn day_ms(day: NaiveDate) -> Option<i64> {
    midnight(day).map(|at| at.timestamp_millis())
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Rule {
    pub(super) id: u64,
    pub(super) field: Field,
    pub(super) op: Op,
    pub(super) text: String,
    /// The end of "Between".
    pub(super) until: String,
    /// The unit button chosen, for a number typed without one: [`SIZE_UNITS`] or the hours, days, weeks and months of "In the last".
    pub(super) unit: usize,
    pub(super) periods: Vec<Period>,
    pub(super) types: Vec<FileType>,
    pub(super) exts: BTreeSet<String>,
    pub(super) tags: Vec<u32>,
}

pub(super) const SIZE_UNITS: [&str; 3] = ["KB", "MB", "GB"];

pub(super) fn time_units() -> [&'static str; 4] {
    [t!("saat"), t!("gün"), t!("hafta"), t!("ay")]
}

impl Rule {
    pub fn new(field: Field) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            field,
            op: field.ops()[0],
            text: String::new(),
            until: String::new(),
            unit: 1,
            periods: Vec::new(),
            types: Vec::new(),
            exts: BTreeSet::new(),
            tags: Vec::new(),
        }
    }

    pub fn has_text(&self) -> bool {
        !matches!(self.field, Field::Tags | Field::Kind)
    }

    /// Whether files are left out by it now.
    pub fn works(&self, clock: &Clock) -> bool {
        match self.field {
            Field::Tags => self.about_tags(),
            _ => self.test(clock).is_some(),
        }
    }

    /// What the list compares; `None` while there is nothing to compare, and for tags, which an entry does not know (see
    /// [`Self::wants_tags`]).
    pub fn test(&self, clock: &Clock) -> Option<Test> {
        let not = matches!(self.op, Op::HasNot | Op::IsNot);
        match self.field {
            Field::Name => self.name_test().map(|test| Test::Name { test, not }),
            Field::Type => {
                let mut exts = exts_of(&self.types);
                exts.extend(self.exts.iter().cloned());
                exts.extend(rules::ext_list(&self.text));
                (!exts.is_empty()).then_some(Test::Ext { exts, not })
            }
            Field::Size => self.size_test(not),
            Field::Modified | Field::Created => self.spans(clock).map(|spans| Test::Time { created: self.field == Field::Created, spans }),
            Field::Kind => Some(if self.op == Op::Folders { Test::FoldersOnly } else { Test::FilesOnly }),
            Field::Tags => None,
        }
    }

    fn name_test(&self) -> Option<NameTest> {
        if self.op == Op::Matches {
            return (!self.text.is_empty()).then(|| Pattern::new(&self.text)).flatten().map(NameTest::Matches);
        }
        let words = rules::words(&self.text);
        (!words.is_empty()).then_some(match self.op {
            Op::Is | Op::IsNot => NameTest::Is(words),
            Op::Starts => NameTest::Starts(words),
            Op::Ends => NameTest::Ends(words),
            _ => NameTest::Has(words),
        })
    }

    fn size_test(&self, not: bool) -> Option<Test> {
        let read = |text: &str| rules::parse_size(text, self.unit as u32 + 1, rf_core::format::decimal_sizes());
        let size = read(&self.text)?;
        let (least, most) = match self.op {
            Op::Less => (0, size.bytes.checked_sub(1)?),
            Op::More => (size.bytes.saturating_add(1), u64::MAX),
            Op::Between => {
                let end = read(&self.until)?;
                (size.bytes.min(end.bytes), size.bytes.max(end.bytes))
            }
            _ => (size.least, size.most),
        };
        Some(Test::Size { least, most, not })
    }

    fn spans(&self, clock: &Clock) -> Option<Vec<(i64, i64)>> {
        let today = clock.now.date_naive();
        let ms = |(from, to): (NaiveDate, NaiveDate)| Some((day_ms(from)?, day_ms(to)?));
        if !self.periods.is_empty() {
            return self.periods.iter().map(|period| period.days(today).and_then(ms)).collect();
        }
        if self.op == Op::Last {
            return self.last_from(clock).map(|from| vec![(from.timestamp_millis(), i64::MAX)]);
        }
        let read = |text: &str| rules::parse_days(text, clock.order, today).and_then(ms);
        let (from, to) = read(&self.text)?;
        Some(vec![match self.op {
            Op::Less => (i64::MIN, from),
            Op::More => (to, i64::MAX),
            Op::Between => {
                let end = read(&self.until)?;
                (from.min(end.0), to.max(end.1))
            }
            _ => (from, to),
        }])
    }

    fn last_from(&self, clock: &Clock) -> Option<DateTime<Local>> {
        let count: u32 = self.text.trim().parse().ok().filter(|n| *n > 0)?;
        match self.unit {
            0 => clock.now.checked_sub_signed(Duration::hours(count.into())),
            1 => clock.now.checked_sub_signed(Duration::days(count.into())),
            2 => clock.now.checked_sub_signed(Duration::weeks(count.into())),
            _ => clock.now.checked_sub_months(Months::new(count)),
        }
    }

    /// Whether the rule asks about tags and is filled in.
    pub fn about_tags(&self) -> bool {
        self.field == Field::Tags && (matches!(self.op, Op::Empty | Op::Filled) || !self.tags.is_empty())
    }

    /// Whether a file with these tags is one to show.
    pub fn wants_tags(&self, has: &[u32]) -> bool {
        let any = || self.tags.iter().any(|id| has.contains(id));
        match self.op {
            Op::Empty => has.is_empty(),
            Op::Filled => !has.is_empty(),
            Op::All => self.tags.iter().all(|id| has.contains(id)),
            Op::HasNot => !any(),
            _ => any(),
        }
    }

    /// The other way of comparing. A text that means something else there does not stay.
    pub fn set_op(&mut self, op: Op) {
        if (self.op == Op::Last) != (op == Op::Last) {
            self.text.clear();
            self.unit = 1;
        }
        if self.field.is_date() {
            self.periods.clear();
        }
        self.op = op;
    }

    /// What the chip says after the field's name.
    pub fn value(&self, tag_name: impl Fn(u32) -> Option<String>) -> String {
        let text = self.text.trim();
        let with_unit = |text: &str| {
            let alone = text.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ','));
            if self.field == Field::Size && alone && !text.is_empty() { format!("{text} {}", SIZE_UNITS[self.unit]) } else { text.to_string() }
        };
        let listed = match self.field {
            Field::Kind => return self.op.label(self.field).to_string(),
            Field::Tags if matches!(self.op, Op::Empty | Op::Filled) => return self.op.label(self.field).to_string(),
            Field::Tags => self.tags.iter().filter_map(|id| tag_name(*id)).collect::<Vec<_>>().join(if self.op == Op::All { " + " } else { ", " }),
            Field::Type => {
                let types = self.types.iter().map(|kind| kind.look().1.to_string());
                let typed = rules::ext_list(&self.text);
                types.chain(self.exts.union(&typed).cloned()).collect::<Vec<_>>().join(", ")
            }
            _ if !self.periods.is_empty() => self.periods.iter().map(|period| period.label()).collect::<Vec<_>>().join(", "),
            _ => with_unit(text),
        };
        if listed.is_empty() || !self.periods.is_empty() {
            return listed;
        }
        match self.op {
            Op::HasNot | Op::IsNot => format!("≠ {listed}"),
            Op::Is if self.field == Field::Name => format!("= {listed}"),
            Op::Starts => format!("{listed}…"),
            Op::Ends => format!("…{listed}"),
            Op::Less => format!("< {listed}"),
            Op::More => format!("> {listed}"),
            Op::Between => format!("{listed} – {}", with_unit(self.until.trim())),
            Op::Last => format!("{} {listed} {}", t!("son"), time_units()[self.unit]),
            _ => listed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rf_core::{Entry, EntryKind};

    fn clock() -> Clock {
        // a Sunday
        Clock { now: Local.with_ymd_and_hms(2026, 12, 27, 15, 0, 0).unwrap(), order: DateOrder::DayFirst }
    }

    fn at(y: i32, m: u32, d: u32, h: u32) -> i64 {
        // (some hours come twice, as in a time zone that puts its clocks back at midnight)
        Local.with_ymd_and_hms(y, m, d, h, 0, 0).earliest().unwrap().timestamp_millis()
    }

    fn keeps(rule: &Rule, size: u64, modified: i64, created: i64) -> bool {
        let entry = Entry::new("kick.wav", EntryKind::File, size, modified, created, 0);
        rule.test(&clock()).is_none_or(|test| test.keeps(&entry))
    }

    fn dated(op: Op, text: &str, until: &str) -> Rule {
        Rule { op, text: text.into(), until: until.into(), ..Rule::new(Field::Modified) }
    }

    #[test]
    fn an_unfinished_rule_leaves_nothing_out() {
        for field in Field::ALL.into_iter().filter(|f| *f != Field::Kind) {
            assert!(!Rule::new(field).works(&clock()), "{field:?}");
        }
        for text in ["2", "27/", "soon"] {
            assert!(!dated(Op::Is, text, "").works(&clock()), "{text}");
        }
        assert!(!dated(Op::Between, "1/12/2026", "").works(&clock()));
        assert!(!Rule { op: Op::Matches, text: "(".into(), ..Rule::new(Field::Name) }.works(&clock()));
    }

    #[test]
    fn typed_dates_hold_whole_days() {
        let (before, first, last, after) = (at(2026, 12, 23, 23), at(2026, 12, 24, 0), at(2026, 12, 24, 23), at(2026, 12, 25, 0));
        let kept = |rule: Rule| [before, first, last, after].map(|time| keeps(&rule, 1, time, 0));
        assert_eq!(kept(dated(Op::Is, "24/12/2026", "")), [false, true, true, false]);
        assert_eq!(kept(dated(Op::Less, "24/12/2026", "")), [true, false, false, false]);
        assert_eq!(kept(dated(Op::More, "24/12/2026", "")), [false, false, false, true]);
        assert_eq!(kept(dated(Op::Between, "25/12", "24/12")), [false, true, true, true], "either way round");
        assert_eq!(kept(dated(Op::Last, "3", "")), [false, false, true, true], "three days back from 15:00");
    }

    #[test]
    fn periods_add_up_and_end_where_the_next_begins() {
        let rule = |periods: &[Period]| Rule { periods: periods.to_vec(), ..Rule::new(Field::Modified) };
        assert!(keeps(&rule(&[Period::ThisWeek]), 1, at(2026, 12, 21, 0), 0) && !keeps(&rule(&[Period::ThisWeek]), 1, at(2026, 12, 20, 23), 0));
        assert!(keeps(&rule(&[Period::LastWeek]), 1, at(2026, 12, 20, 23), 0));
        assert!(keeps(&rule(&[Period::LastMonth, Period::Today]), 1, at(2026, 11, 30, 23), 0));
        assert!(keeps(&rule(&[Period::LastMonth, Period::Today]), 1, at(2026, 12, 27, 1), 0));
        assert!(!keeps(&rule(&[Period::LastMonth, Period::Today]), 1, at(2026, 12, 1, 0), 0));
        assert!(keeps(&rule(&[Period::LastYear]), 1, at(2025, 1, 1, 0), 0) && !keeps(&rule(&[Period::LastYear]), 1, at(2026, 1, 1, 0), 0));
    }

    #[test]
    fn the_created_date_is_its_own_rule() {
        let rule = Rule { periods: vec![Period::Today], ..Rule::new(Field::Created) };
        assert!(keeps(&rule, 1, 1, at(2026, 12, 27, 9)) && !keeps(&rule, 1, at(2026, 12, 27, 9), 1));
    }

    #[test]
    fn sizes_use_the_unit_beside_the_field() {
        let sized = |op, text: &str, until: &str, unit| Rule { op, text: text.into(), until: until.into(), unit, ..Rule::new(Field::Size) };
        assert!(keeps(&sized(Op::More, "10", "", 1), 11 << 20, 0, 0) && !keeps(&sized(Op::More, "10", "", 1), 10 << 20, 0, 0));
        assert!(keeps(&sized(Op::Less, "10", "", 0), 9 << 10, 0, 0) && !keeps(&sized(Op::Less, "10", "", 0), 11 << 10, 0, 0));
        assert!(keeps(&sized(Op::More, "500 kb", "", 2), 1 << 20, 0, 0), "a typed unit wins");
        assert!(keeps(&sized(Op::Between, "20", "10", 1), 15 << 20, 0, 0) && !keeps(&sized(Op::Between, "20", "10", 1), 21 << 20, 0, 0));
        assert!(!keeps(&sized(Op::IsNot, "10", "", 1), 10 << 20, 0, 0));
    }

    #[test]
    fn the_chip_says_what_was_set() {
        let none = |_: u32| None;
        let named = |op, text: &str| Rule { op, text: text.into(), ..Rule::new(Field::Name) }.value(none);
        assert_eq!([named(Op::Has, "kick"), named(Op::HasNot, "kick"), named(Op::Starts, "a"), named(Op::Ends, "b")], ["kick", "≠ kick", "a…", "…b"]);
        let size = Rule { op: Op::Between, text: "1".into(), until: "2 GB".into(), ..Rule::new(Field::Size) };
        assert_eq!(size.value(none), "1 MB – 2 GB");
        assert_eq!(Rule::new(Field::Size).value(none), "", "nothing typed, nothing said");
        let tags = Rule { op: Op::All, tags: vec![1, 2], ..Rule::new(Field::Tags) };
        assert_eq!(tags.value(|id| Some(format!("t{id}"))), "t1 + t2");
    }

    #[test]
    fn a_number_of_days_does_not_become_a_date() {
        let mut rule = dated(Op::Last, "7", "");
        rule.set_op(Op::Less);
        assert_eq!(rule.text, "");
        rule.text = "2025".into();
        rule.set_op(Op::More);
        assert_eq!(rule.text, "2025");
    }
}
