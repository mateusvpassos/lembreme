//! Datas locais no formato "YYYY-MM-DDTHH:mm" (sem fuso) e regras de repetição.
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};

const FMT: &str = "%Y-%m-%dT%H:%M";

pub fn to_local(d: NaiveDateTime) -> String {
    d.format(FMT).to_string()
}

pub fn from_local(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s.get(..16)?, FMT).ok()
}

fn days_in(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    NaiveDate::from_ymd_opt(ny, nm, 1).unwrap().pred_opt().unwrap().day()
}

fn clamp(y: i32, m: u32, day: u32, base: NaiveDateTime) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(y, m, day.min(days_in(y, m)))
        .unwrap()
        .and_hms_opt(base.hour(), base.minute(), 0)
        .unwrap()
}

/// Próxima ocorrência; `anchor_day` mantém o "dia 31" mesmo depois de um mês curto.
pub fn next_occurrence(due: &str, recurrence: &str, anchor_day: Option<u32>) -> Option<String> {
    let d = from_local(due)?;
    let day = anchor_day.filter(|&a| a > 0).unwrap_or(d.day());
    let n = match recurrence {
        "diaria" => d + Duration::days(1),
        "semanal" => d + Duration::days(7),
        "mensal" => {
            let (y, m) = if d.month() == 12 { (d.year() + 1, 1) } else { (d.year(), d.month() + 1) };
            clamp(y, m, day, d)
        }
        "anual" => clamp(d.year() + 1, d.month(), day, d),
        _ => return None,
    };
    Some(to_local(n))
}

/// Avança até passar de `now`.
pub fn next_after(due: &str, recurrence: &str, anchor_day: Option<u32>, now: NaiveDateTime) -> Option<String> {
    let mut n = next_occurrence(due, recurrence, anchor_day);
    while let Some(s) = &n {
        if from_local(s)? > now {
            break;
        }
        n = next_occurrence(s, recurrence, anchor_day);
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mensal_mantem_dia_31() {
        let a = next_occurrence("2026-01-31T09:00", "mensal", Some(31)).unwrap();
        assert_eq!(a, "2026-02-28T09:00");
        assert_eq!(next_occurrence(&a, "mensal", Some(31)).unwrap(), "2026-03-31T09:00");
    }

    #[test]
    fn virada_de_ano() {
        assert_eq!(next_occurrence("2026-12-15T08:30", "mensal", Some(15)).unwrap(), "2027-01-15T08:30");
        assert_eq!(next_occurrence("2026-12-31T23:00", "diaria", None).unwrap(), "2027-01-01T23:00");
    }

    #[test]
    fn anual_29_fevereiro() {
        assert_eq!(next_occurrence("2028-02-29T10:00", "anual", Some(29)).unwrap(), "2029-02-28T10:00");
        assert_eq!(next_occurrence("2031-02-28T10:00", "anual", Some(29)).unwrap(), "2032-02-29T10:00");
    }

    #[test]
    fn next_after_pula_atrasados() {
        let now = from_local("2026-11-27T12:00").unwrap();
        assert_eq!(next_after("2026-11-20T09:00", "diaria", None, now).unwrap(), "2026-11-28T09:00");
        assert_eq!(next_after("2026-11-27T11:59", "semanal", None, now).unwrap(), "2026-12-04T11:59");
    }

    #[test]
    fn casos_da_versao_electron() {
        assert_eq!(next_occurrence("2026-12-28T09:00", "semanal", None).unwrap(), "2027-01-04T09:00");
        let now = from_local("2026-10-11T10:00").unwrap();
        assert_eq!(next_after("2026-08-05T09:00", "mensal", Some(5), now).unwrap(), "2026-11-05T09:00");
        assert_eq!(next_after("2026-10-01T09:00", "diaria", Some(1), now).unwrap(), "2026-10-12T09:00");
    }

    #[test]
    fn unica_nao_repete() {
        assert_eq!(next_occurrence("2026-11-27T12:00", "unica", None), None);
    }
}
