use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeZone, Weekday};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

pub use contracts::Schedule;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Slot {
    pub utc: i64,
    pub local: String,
    pub brief: bool,
}

pub trait ScheduleRules {
    fn slot_key(&self, slot: &Slot) -> String;
    fn validate(&self) -> Result<(), String>;
}
impl ScheduleRules for Schedule {
    /// This is a per-workspace key, to be stored together with the workspace ID.
    fn slot_key(&self, slot: &Slot) -> String {
        format!("schedule:{}:{}:{}", self.id, self.revision, slot.utc)
    }

    fn validate(&self) -> Result<(), String> {
        Parsed::parse(self).map(|_| ())
    }
}

enum Rule {
    Manual,
    Calendar(Vec<Weekday>),
    Interval { period: i64, anchor: i64 },
}

struct Parsed {
    rule: Rule,
    zone: Tz,
    time: NaiveTime,
    from: NaiveDate,
    to: NaiveDate,
    brief: bool,
}

fn day(value: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .filter(|date| date.to_string() == value && value.len() == 10)
        .ok_or_else(|| "expected YYYY-MM-DD".to_string())
}

impl Parsed {
    fn parse(schedule: &Schedule) -> Result<Self, String> {
        if schedule.rule.len() > 160 || schedule.zone.len() > 100 || schedule.time.len() != 5 {
            return Err("invalid schedule fields".into());
        }
        let zone = schedule
            .zone
            .parse::<Tz>()
            .map_err(|_| "unknown IANA time zone")?;
        let time = NaiveTime::parse_from_str(&schedule.time, "%H:%M")
            .ok()
            .filter(|v| v.format("%H:%M").to_string() == schedule.time)
            .ok_or("expected HH:MM")?;
        let mut sections = schedule.rule.split(';');
        let mut from = None;
        let mut to = None;
        let rule = match sections
            .next()
            .unwrap_or_default()
            .split(':')
            .collect::<Vec<_>>()
            .as_slice()
        {
            ["manual"] => Rule::Manual,
            ["daily"] => Rule::Calendar(vec![]),
            ["weekday" | "weekdays"] => Rule::Calendar(vec![
                Weekday::Mon,
                Weekday::Tue,
                Weekday::Wed,
                Weekday::Thu,
                Weekday::Fri,
            ]),
            ["weekly" | "custom", list] if list.len() <= 80 => {
                if schedule.rule.starts_with("weekly:") && list.contains(',') {
                    return Err("select one weekday for weekly".into());
                }
                Rule::Calendar(
                    list.split(',')
                        .map(|s| s.parse::<Weekday>().map_err(|_| "expected weekday"))
                        .collect::<Result<_, _>>()?,
                )
            }
            ["interval", minutes, anchor] => {
                let minutes = minutes
                    .parse::<i64>()
                    .ok()
                    .filter(|n| (1..=525600).contains(n))
                    .ok_or("interval must be 1..525600 minutes")?;
                let anchor = anchor
                    .parse::<i64>()
                    .ok()
                    .filter(|n| DateTime::from_timestamp(*n, 0).is_some())
                    .ok_or("invalid UTC anchor")?;
                Rule::Interval {
                    period: minutes * 60,
                    anchor,
                }
            }
            _ => return Err("unknown recurrence".into()),
        };
        for part in sections {
            match part.split_once('=') {
                Some(("from", date)) if from.is_none() => from = Some(day(date)?),
                Some(("to", date)) if to.is_none() => to = Some(day(date)?),
                _ => return Err("invalid schedule range".into()),
            }
        }
        let from = from.unwrap_or(NaiveDate::MIN);
        let to = to.unwrap_or(NaiveDate::MAX);
        if from > to {
            return Err("reversed schedule range".into());
        }
        Ok(Self {
            rule,
            zone,
            time,
            from,
            to,
            brief: schedule.agent == "co-ceo" && schedule.time == "09:45",
        })
    }

    fn slots(&self, date: NaiveDate) -> Vec<Slot> {
        let mut slots = vec![];
        if date < self.from || date > self.to {
            return slots;
        }
        let mut push = |dt: DateTime<Tz>, brief| {
            slots.push(Slot {
                local: dt.to_rfc3339(),
                utc: dt.timestamp(),
                brief,
            })
        };
        match &self.rule {
            Rule::Manual => (),
            Rule::Calendar(days) => {
                if (days.is_empty() || days.contains(&date.weekday()))
                    && let Some(local) = self
                        .zone
                        .from_local_datetime(&date.and_time(self.time))
                        .earliest()
                {
                    push(local, self.brief);
                }
            }
            Rule::Interval { period, anchor } => {
                // Both sides of the international date line are inside this UTC envelope.
                let base = date.and_time(NaiveTime::MIN).and_utc().timestamp();
                let mut stamp = anchor + ((base - 86400 - anchor).max(0) / period) * period;
                while stamp < base + 172800 {
                    if let Some(dt) = self.zone.timestamp_opt(stamp, 0).single()
                        && dt.date_naive() == date
                    {
                        push(dt, false);
                    }
                    stamp += period;
                }
            }
        }
        slots
    }
}

/// Includes disabled definitions without enabling them.
pub fn preview(s: &Schedule, date: &str) -> Result<Vec<Slot>, String> {
    Ok(Parsed::parse(s)?.slots(day(date)?))
}

/// Next three strictly future instants, or fewer for an expiring rule.
pub fn next(s: &Schedule, now: i64) -> Result<Vec<Slot>, String> {
    let p = Parsed::parse(s)?;
    let local = p
        .zone
        .timestamp_opt(now, 0)
        .single()
        .ok_or("invalid current time")?;
    let mut date = local.date_naive().max(p.from);
    let mut result = vec![];
    if let Rule::Interval { period, anchor } = p.rule {
        let lower = now.max(date.and_time(NaiveTime::MIN).and_utc().timestamp() - 86401);
        let mut stamp = if lower < anchor {
            anchor
        } else {
            anchor + ((lower - anchor) / period + 1) * period
        };
        while result.len() < 3 {
            let Some(dt) = p.zone.timestamp_opt(stamp, 0).single() else {
                break;
            };
            if dt.date_naive() > p.to {
                break;
            }
            if dt.date_naive() >= p.from {
                result.push(Slot {
                    utc: stamp,
                    local: dt.to_rfc3339(),
                    brief: false,
                });
            }
            stamp += period;
        }
    } else if matches!(p.rule, Rule::Calendar(_)) {
        for _ in 0..35 {
            if date > p.to || result.len() == 3 {
                break;
            }
            result.extend(p.slots(date).into_iter().filter(|slot| slot.utc > now));
            date = date.succ_opt().ok_or("date out of range")?;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template;
    #[test]
    fn berlin_fixture_and_transitions() {
        let schedules = template("solo").unwrap().schedules;
        assert_eq!(schedules.len(), 22);
        for date in ["2026-03-29", "2026-10-25", "2026-12-01"] {
            let slots = schedules
                .iter()
                .flat_map(|s| preview(s, date).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(slots.len(), 22);
            assert_eq!(slots.iter().filter(|s| s.brief).count(), 1);
        }
        let mut s = schedules[0].clone();
        s.time = "02:15".into();
        assert!(preview(&s, "2026-03-29").unwrap().is_empty());
        let overlap = preview(&s, "2026-10-25").unwrap();
        assert_eq!(overlap.len(), 1);
        assert!(overlap[0].local.ends_with("+02:00"));
        assert!(
            next(&s, overlap[0].utc).unwrap()[0]
                .local
                .starts_with("2026-10-26")
        );
        let key = s.slot_key(&overlap[0]);
        s.revision += 1;
        assert_ne!(s.slot_key(&overlap[0]), key);
    }

    #[test]
    fn calendar_and_elapsed_have_separate_semantics() {
        let mut s = template("solo").unwrap().schedules.remove(0);
        s.rule = "interval:60:0".into();
        assert_eq!(preview(&s, "2026-03-29").unwrap().len(), 23);
        assert_eq!(preview(&s, "2026-10-25").unwrap().len(), 25);
        assert_eq!(next(&s, 3600).unwrap()[0].utc, 7200);
        s.rule = "custom:Mon,Fri;from=2026-03-29;to=2026-04-04".into();
        assert_eq!(next(&s, 0).unwrap().len(), 2);
        s.rule = "weekly:Fri,Mon".into();
        assert!(s.validate().is_err());
        s.rule = "manual".into();
        assert!(next(&s, 0).unwrap().is_empty());
    }
}
