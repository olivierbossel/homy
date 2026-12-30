//! How many times in a row a chore was done.

use chrono::{Days, NaiveDate};

/// The days between two periods of a chore that repeats (`daily` or `weekly`).
fn step(repeats: &str) -> Days {
    Days::new(if repeats == "weekly" { 7 } else { 1 })
}

/// The lengths of the runs in `periods` (sorted, each once), with the last period of each.
fn runs(periods: &[NaiveDate], repeats: &str) -> Vec<(u32, NaiveDate)> {
    let mut out: Vec<(u32, NaiveDate)> = vec![];
    for p in periods {
        match out.last_mut() {
            Some((n, last)) if *last + step(repeats) == *p => {
                *n += 1;
                *last = *p;
            }
            _ => out.push((1, *p)),
        }
    }
    out
}

/// How many times `target` periods in a row were reached. Counting all of them again each time, less
/// those already won, is what keeps an approval that comes late from paying twice.
pub fn reached(periods: &[NaiveDate], repeats: &str, target: u32) -> u32 {
    runs(periods, repeats)
        .iter()
        .map(|(n, _)| n / target.max(1))
        .sum()
}

/// How far the run that is still going is towards the next `target`. `now` is the current period: a
/// run that ended before the last one is over.
pub fn current(periods: &[NaiveDate], repeats: &str, target: u32, now: NaiveDate) -> u32 {
    match runs(periods, repeats).last() {
        Some((n, last)) if *last + step(repeats) >= now => n % target.max(1),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days(list: &[u32]) -> Vec<NaiveDate> {
        list.iter()
            .map(|d| NaiveDate::from_ymd_opt(2026, 12, *d).unwrap())
            .collect()
    }

    #[test]
    fn a_missed_day_starts_again() {
        assert_eq!(reached(&days(&[1, 2, 4, 5]), "daily", 3), 0);
        assert_eq!(reached(&days(&[1, 2, 3, 5]), "daily", 3), 1);
        assert_eq!(reached(&days(&[1, 2, 3, 4, 5, 6]), "daily", 3), 2);
    }

    #[test]
    fn a_late_approval_joins_two_runs_and_adds_only_what_is_missing() {
        assert_eq!(reached(&days(&[1, 2, 3, 5, 6, 7]), "daily", 3), 2);
        assert_eq!(reached(&days(&[1, 2, 3, 4, 5, 6, 7]), "daily", 3), 2);
        assert_eq!(reached(&days(&[1, 2, 4]), "daily", 4), 0);
        assert_eq!(reached(&days(&[1, 2, 3, 4]), "daily", 4), 1);
    }

    #[test]
    fn weeks_in_a_row() {
        assert_eq!(reached(&days(&[7, 14, 21]), "weekly", 3), 1);
        assert_eq!(reached(&days(&[7, 21, 28]), "weekly", 3), 0);
    }

    #[test]
    fn the_run_still_going() {
        let on = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let done = days(&[1, 2, 3, 4]);
        // Today isn't done yet: the run goes on. A day later it is over.
        assert_eq!(current(&done, "daily", 7, on(5)), 4);
        assert_eq!(current(&done, "daily", 7, on(6)), 0);
        assert_eq!(current(&done, "daily", 3, on(4)), 1);
        assert_eq!(current(&[], "daily", 3, on(4)), 0);
    }
}
