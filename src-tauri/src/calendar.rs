use std::collections::HashMap;
use std::sync::OnceLock;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use tyme4rs::tyme::solar::SolarDay;
use tyme4rs::tyme::Culture;

use crate::settings::WeekStart;

const HOLIDAYS_JSON: &str = include_str!("../data/holidays.json");

pub const MIN_YEAR: i32 = 1901;
pub const MAX_YEAR: i32 = 2099;

const MONTH_NAMES: [&str; 12] = [
    "正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月", "腊月",
];

const DAY_NAMES: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十", "十一", "十二",
    "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "廿一", "廿二", "廿三", "廿四",
    "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Holiday {
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DayCell {
    pub day: u32,
    pub other_month: bool,
    pub today: bool,
    pub weekend: bool,
    pub lunar_text: String,
    pub solar_term: Option<String>,
    pub holiday: Option<Holiday>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MonthView {
    pub title: String,
    pub cells: Vec<DayCell>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TodayInfo {
    pub lunar_text: String,
    pub spring_days: Option<i64>,
}

#[derive(Debug, Deserialize, Default)]
struct HolidayEntry {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize, Default)]
struct YearHolidays {
    #[serde(default)]
    legal: HashMap<String, HolidayEntry>,
    #[serde(default)]
    workday: HashMap<String, HolidayEntry>,
    #[serde(default)]
    festival: HashMap<String, HolidayEntry>,
    #[serde(default)]
    spring_festival: Option<String>,
}

fn holiday_data() -> &'static HashMap<String, YearHolidays> {
    static DATA: OnceLock<HashMap<String, YearHolidays>> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(HOLIDAYS_JSON).unwrap_or_default())
}

fn year_holidays(year: i32) -> Option<&'static YearHolidays> {
    holiday_data().get(&year.to_string())
}

fn date_key(month: u32, day: u32) -> String {
    format!("{month:02}-{day:02}")
}

fn holiday_for(year: i32, month: u32, day: u32) -> Option<Holiday> {
    let data = year_holidays(year)?;
    let key = date_key(month, day);

    // 只按所在分区决定 kind，忽略条目里的 type 字段。
    // 同一日出现在多个分区时：legal > workday > festival。
    let (entry, kind) = if let Some(entry) = data.legal.get(&key) {
        (entry, "legal")
    } else if let Some(entry) = data.workday.get(&key) {
        (entry, "workday")
    } else {
        (data.festival.get(&key)?, "festival")
    };

    Some(Holiday {
        name: entry.name.clone(),
        kind: kind.to_string(),
    })
}

struct LunarParts {
    month_name: String,
    day_name: String,
    zodiac: String,
}

fn lunar_parts(date: NaiveDate) -> Option<LunarParts> {
    if !(MIN_YEAR..=MAX_YEAR).contains(&date.year()) {
        return None;
    }

    let lunar_day = SolarDay::from_ymd(
        date.year() as isize,
        date.month() as usize,
        date.day() as usize,
    )
    .get_lunar_day();
    let lunar_month = lunar_day.get_lunar_month();
    let month = lunar_month.get_month().checked_sub(1)?;
    let base_month = MONTH_NAMES.get(month)?;
    let month_name = if lunar_month.is_leap() {
        format!("闰{base_month}")
    } else {
        (*base_month).to_string()
    };
    let day = lunar_day.get_day().checked_sub(1)?;
    let day_name = (*DAY_NAMES.get(day)?).to_string();
    let zodiac = lunar_month
        .get_lunar_year()
        .get_sixty_cycle()
        .get_earth_branch()
        .get_zodiac()
        .get_name();

    Some(LunarParts {
        month_name,
        day_name,
        zodiac,
    })
}

fn lunar_text_for_cell(date: NaiveDate) -> String {
    lunar_parts(date)
        .map(|parts| {
            if parts.day_name == "初一" {
                parts.month_name
            } else {
                parts.day_name
            }
        })
        .unwrap_or_default()
}

fn solar_term_for(date: NaiveDate) -> Option<String> {
    if !(MIN_YEAR..=MAX_YEAR).contains(&date.year()) {
        return None;
    }

    let term_day = SolarDay::from_ymd(
        date.year() as isize,
        date.month() as usize,
        date.day() as usize,
    )
    .get_term_day();
    (term_day.get_day_index() == 0).then(|| term_day.get_name())
}

fn spring_date(year: i32) -> Option<NaiveDate> {
    let value = year_holidays(year)?.spring_festival.as_deref()?;
    let (month, day) = value.split_once('-')?;
    NaiveDate::from_ymd_opt(year, month.parse().ok()?, day.parse().ok()?)
}

/// 距下一个春节的日期差；取今年和明年的数据，返回第一个不小于 0 的结果。
pub fn spring_days(today: NaiveDate) -> Option<i64> {
    for year in [today.year(), today.year() + 1] {
        let Some(spring) = spring_date(year) else {
            continue;
        };
        let days = (spring - today).num_days();
        if days >= 0 {
            return Some(days);
        }
    }
    None
}

pub fn today_info(date: NaiveDate) -> Result<TodayInfo, String> {
    validate_year(date.year())?;
    let parts = lunar_parts(date).ok_or_else(|| "农历转换失败".to_string())?;

    Ok(TodayInfo {
        lunar_text: format!("{}{} {}年", parts.month_name, parts.day_name, parts.zodiac),
        spring_days: spring_days(date),
    })
}

fn validate_year(year: i32) -> Result<(), String> {
    if (MIN_YEAR..=MAX_YEAR).contains(&year) {
        Ok(())
    } else {
        Err(format!("年份超出支持范围 1901-2099: {year}"))
    }
}

fn validate_month(month: u32) -> Result<(), String> {
    if (1..=12).contains(&month) {
        Ok(())
    } else {
        Err(format!("无效月份: {month}"))
    }
}

/// 生成 42 格月历。`month` 与界面命令一致，使用 1–12。
pub fn month_view(
    year: i32,
    month: u32,
    today: NaiveDate,
    week_start: WeekStart,
) -> Result<MonthView, String> {
    validate_year(year)?;
    validate_month(month)?;

    let first = NaiveDate::from_ymd_opt(year, month, 1)
        .ok_or_else(|| format!("无效日期: {year}-{month:02}-01"))?;
    let leading_days = match week_start {
        WeekStart::Monday => first.weekday().num_days_from_monday(),
        WeekStart::Sunday => first.weekday().num_days_from_sunday(),
    };
    let start = first - Duration::days(i64::from(leading_days));

    let mut cells = Vec::with_capacity(42);
    for offset in 0..42 {
        let date = start + Duration::days(offset);
        let other_month = date.month() != month;
        let weekend = matches!(date.weekday(), Weekday::Sat | Weekday::Sun);
        let solar_term = solar_term_for(date);
        let holiday = holiday_for(date.year(), date.month(), date.day());

        cells.push(DayCell {
            day: date.day(),
            other_month,
            today: !other_month && date == today,
            weekend,
            lunar_text: lunar_text_for_cell(date),
            solar_term,
            holiday,
        });
    }

    Ok(MonthView {
        title: format!("{year}年{month}月"),
        cells,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn cell(view: &MonthView, day: u32) -> &DayCell {
        view.cells
            .iter()
            .find(|cell| !cell.other_month && cell.day == day)
            .unwrap()
    }

    fn term_days(view: &MonthView) -> Vec<(u32, String)> {
        view.cells
            .iter()
            .filter(|cell| !cell.other_month)
            .filter_map(|cell| {
                cell.solar_term
                    .as_ref()
                    .map(|term| (cell.day, term.clone()))
            })
            .collect()
    }

    #[test]
    fn lunar_examples_match_known_dates() {
        let new_year = lunar_parts(date(2026, 2, 17)).unwrap();
        assert_eq!(new_year.month_name, "正月");
        assert_eq!(new_year.day_name, "初一");
        assert_eq!(new_year.zodiac, "马");

        let leap = lunar_parts(date(2025, 7, 25)).unwrap();
        assert_eq!(leap.month_name, "闰六月");

        let winter = lunar_parts(date(2026, 1, 7)).unwrap();
        assert_eq!(winter.month_name, "冬月");
        assert_eq!(winter.day_name, "十九");
        assert_eq!(
            today_info(date(2026, 1, 7)).unwrap().lunar_text,
            "冬月十九 蛇年"
        );

        let new_year_eve = lunar_parts(date(2026, 2, 16)).unwrap();
        assert_eq!(new_year_eve.month_name, "腊月");
        assert_eq!(new_year_eve.day_name, "廿九");
    }

    #[test]
    fn lunar_conversion_covers_every_supported_day() {
        let mut cursor = date(1901, 1, 1);
        let end = date(2099, 12, 31);
        let mut saw_thirty = false;

        while cursor <= end {
            let parts = lunar_parts(cursor).unwrap();
            assert!(!parts.month_name.is_empty());
            assert!(!parts.day_name.is_empty());
            assert!(!parts.zodiac.is_empty());
            if parts.day_name == "三十" {
                saw_thirty = true;
            }
            cursor += Duration::days(1);
        }

        assert!(saw_thirty);
    }

    #[test]
    fn solar_term_examples_match_known_dates() {
        assert_eq!(
            solar_term_for(date(2026, 12, 22)),
            Some("冬至".to_string())
        );
        assert_eq!(solar_term_for(date(2026, 12, 23)), None);
        assert_eq!(
            solar_term_for(date(2026, 2, 4)),
            Some("立春".to_string())
        );
        assert_eq!(
            solar_term_for(date(2027, 1, 5)),
            Some("小寒".to_string())
        );
    }

    #[test]
    fn december_solar_terms_only_highlight_their_own_days() {
        let view = month_view(2026, 12, date(2026, 12, 22), WeekStart::Monday).unwrap();
        assert_eq!(
            term_days(&view),
            vec![(7, "大雪".to_string()), (22, "冬至".to_string())]
        );
    }

    #[test]
    fn sampled_years_have_24_distinct_solar_terms() {
        for year in [1901, 1984, 2000, 2026, 2027, 2050, 2099] {
            let mut terms = HashSet::new();
            let mut cursor = date(year, 1, 1);
            let end = date(year, 12, 31);
            while cursor <= end {
                if let Some(term) = solar_term_for(cursor) {
                    terms.insert(term);
                }
                cursor += Duration::days(1);
            }
            assert_eq!(terms.len(), 24, "{year} 年的节气数量应为 24");
        }
    }

    #[test]
    fn spring_countdown_matches_examples() {
        assert_eq!(spring_days(date(2026, 1, 7)), Some(41));
        assert_eq!(spring_days(date(2026, 2, 17)), Some(0));
        assert_eq!(spring_days(date(2026, 12, 22)), Some(46));
        assert_eq!(spring_days(date(2040, 1, 1)), None);
    }

    #[test]
    fn invalid_month_views_are_rejected() {
        let today = date(2026, 1, 7);
        assert!(month_view(2026, 13, today, WeekStart::Monday).is_err());
        assert!(month_view(1800, 1, today, WeekStart::Monday).is_err());
        assert!(month_view(2100, 1, today, WeekStart::Monday).is_err());
        assert_eq!(
            month_view(2026, 13, today, WeekStart::Monday).unwrap_err(),
            "无效月份: 13"
        );
    }

    #[test]
    fn boundary_months_keep_42_cells_and_blank_unsupported_spill_days() {
        let january = month_view(1901, 1, date(2026, 1, 1), WeekStart::Monday).unwrap();
        assert_eq!(january.cells.len(), 42);
        assert!(january.cells[0].other_month);
        assert_eq!(january.cells[0].lunar_text, "");
        assert_eq!(january.cells[0].solar_term, None);

        let december = month_view(2099, 12, date(2026, 1, 1), WeekStart::Monday).unwrap();
        assert_eq!(december.cells.len(), 42);
        assert!(december.cells[41].other_month);
        assert_eq!(december.cells[41].lunar_text, "");
        assert_eq!(december.cells[41].solar_term, None);
    }

    #[test]
    fn monday_started_january_2026_matches_contract() {
        let today = date(2026, 1, 7);
        let view = month_view(2026, 1, today, WeekStart::Monday).unwrap();
        assert_eq!(view.title, "2026年1月");
        assert_eq!(view.cells.len(), 42);
        assert_eq!(view.cells[0].day, 29);
        assert!(view.cells[0].other_month);
        assert_eq!(view.cells[3].day, 1);
        assert_eq!(view.cells.iter().filter(|cell| cell.today).count(), 1);
        assert!(cell(&view, 7).today);
        assert!(view.cells[5].weekend);
        assert!(view.cells[6].weekend);
        assert!(!view.cells[4].weekend);
    }

    #[test]
    fn today_is_never_highlighted_in_spill_cells() {
        let view = month_view(2025, 12, date(2026, 1, 1), WeekStart::Monday).unwrap();
        assert_eq!(view.cells.iter().filter(|cell| cell.today).count(), 0);
    }

    #[test]
    fn sunday_started_january_2026_matches_contract() {
        let view = month_view(2026, 1, date(2026, 1, 7), WeekStart::Sunday).unwrap();
        assert_eq!(view.cells.len(), 42);
        assert_eq!(view.cells[0].day, 28);
        assert!(view.cells[0].other_month);
        assert_eq!(view.cells[4].day, 1);
        for row in view.cells.chunks(7) {
            assert!(row[0].weekend);
            assert!(row[6].weekend);
            assert!(row[1..6].iter().all(|cell| !cell.weekend));
        }
        assert_eq!(view.cells.iter().filter(|cell| cell.today).count(), 1);
    }

    #[test]
    fn february_first_lands_on_the_configured_week_start() {
        let sunday = month_view(2026, 2, date(2026, 2, 1), WeekStart::Sunday).unwrap();
        assert_eq!(sunday.cells[0].day, 1);
        assert!(!sunday.cells[0].other_month);

        let monday = month_view(2026, 2, date(2026, 2, 1), WeekStart::Monday).unwrap();
        assert_eq!(monday.cells[6].day, 1);
        assert!(!monday.cells[6].other_month);
    }

    #[test]
    fn both_week_starts_contain_identical_in_month_dates() {
        for (year, month) in [
            (2026, 1),
            (2026, 2),
            (2026, 3),
            (2027, 1),
            (2024, 9),
            (2025, 6),
        ] {
            let today = date(year, month, 1);
            let monday = month_view(year, month, today, WeekStart::Monday).unwrap();
            let sunday = month_view(year, month, today, WeekStart::Sunday).unwrap();
            assert_eq!(monday.cells.len(), 42);
            assert_eq!(sunday.cells.len(), 42);

            let monday_days: Vec<u32> = monday
                .cells
                .iter()
                .filter(|cell| !cell.other_month)
                .map(|cell| cell.day)
                .collect();
            let sunday_days: Vec<u32> = sunday
                .cells
                .iter()
                .filter(|cell| !cell.other_month)
                .map(|cell| cell.day)
                .collect();
            assert_eq!(monday_days, sunday_days);
        }
    }

    #[test]
    fn holiday_priority_and_names_match_contract() {
        let january = month_view(2026, 1, date(2026, 1, 1), WeekStart::Monday).unwrap();
        let new_year = cell(&january, 1).holiday.as_ref().unwrap();
        assert_eq!(new_year.kind, "legal");
        assert_eq!(new_year.name, "元旦");

        let february = month_view(2026, 2, date(2026, 2, 14), WeekStart::Monday).unwrap();
        let spring_middle = cell(&february, 18).holiday.as_ref().unwrap();
        assert_eq!(spring_middle.kind, "legal");
        assert_eq!(spring_middle.name, "");
        let makeup = cell(&february, 14).holiday.as_ref().unwrap();
        assert_eq!(makeup.kind, "workday");
        assert_eq!(makeup.name, "");

        let june = month_view(2026, 6, date(2026, 6, 21), WeekStart::Monday).unwrap();
        let dragon_boat = cell(&june, 21).holiday.as_ref().unwrap();
        assert_eq!(dragon_boat.kind, "legal");
        assert_eq!(dragon_boat.name, "端午节");

        let february_2027 =
            month_view(2027, 2, date(2027, 2, 14), WeekStart::Monday).unwrap();
        let makeup_2027 = cell(&february_2027, 14).holiday.as_ref().unwrap();
        assert_eq!(makeup_2027.kind, "workday");
        assert_eq!(makeup_2027.name, "春节调休");

        let unsupported = month_view(2030, 1, date(2030, 1, 1), WeekStart::Monday).unwrap();
        assert!(unsupported.cells.iter().all(|cell| cell.holiday.is_none()));
    }

    #[test]
    fn holiday_dataset_has_expected_years_and_counts() {
        let data = holiday_data();
        let year_2026 = data.get("2026").unwrap();
        assert_eq!(year_2026.legal.len(), 33);
        assert_eq!(year_2026.workday.len(), 2);
        assert_eq!(year_2026.festival.len(), 7);
        assert_eq!(year_2026.spring_festival.as_deref(), Some("02-17"));

        let year_2027 = data.get("2027").unwrap();
        assert_eq!(year_2027.legal.len(), 29);
        assert_eq!(year_2027.workday.len(), 5);
        assert_eq!(year_2027.festival.len(), 7);
        assert_eq!(year_2027.spring_festival.as_deref(), Some("02-06"));

        assert_eq!(
            holiday_for(2026, 2, 14).map(|holiday| (holiday.kind, holiday.name)),
            Some(("workday".to_string(), String::new()))
        );
        assert_eq!(
            holiday_for(2027, 2, 14).map(|holiday| (holiday.kind, holiday.name)),
            Some(("workday".to_string(), "春节调休".to_string()))
        );
    }
}
