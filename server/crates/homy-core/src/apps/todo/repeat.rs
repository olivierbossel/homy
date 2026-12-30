//! Tasks that repeat: completing one makes the next, and opening it again takes the next back.

use super::tasks::TodoTask;
use crate::{Error, Result, new_id};
use chrono::{Datelike, Days, Months, NaiveDate};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

const MAX_EVERY: u32 = 365;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum TodoRepeatUnit {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum TodoRepeatFrom {
    /// The day it was due: rent is due on the 1st, whenever it was paid.
    #[default]
    Due,
    /// The day it is completed: the plants need water a week after the last time.
    Done,
}

/// How often a task comes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TodoRepeat {
    /// Every so many days, weeks, months or years, from 1 to 365.
    pub every: u32,
    pub unit: TodoRepeatUnit,
    /// What the next day is counted from.
    #[serde(default)]
    pub from: TodoRepeatFrom,
}

impl TodoRepeat {
    pub(super) fn check(&self) -> Result<()> {
        if (1..=MAX_EVERY).contains(&self.every) {
            Ok(())
        } else {
            Err(Error::validation(format!(
                "Repeat every 1 to {MAX_EVERY} days, weeks, months or years."
            )))
        }
    }

    /// `n` turns after `from`; `day` is the day of the month a monthly or yearly task is due.
    fn after(&self, from: NaiveDate, n: u32, day: u32) -> Option<NaiveDate> {
        let n = n.checked_mul(self.every)?;
        let months = match self.unit {
            TodoRepeatUnit::Day => return from.checked_add_days(Days::new(n.into())),
            TodoRepeatUnit::Week => return from.checked_add_days(Days::new(u64::from(n) * 7)),
            TodoRepeatUnit::Month => n,
            TodoRepeatUnit::Year => n.checked_mul(12)?,
        };
        let there = from.with_day(1)?.checked_add_months(Months::new(months))?;
        (28..=day.clamp(28, 31))
            .rev()
            .filter(|_| day > 28)
            .chain([day])
            .find_map(|d| there.with_day(d))
    }

    /// The day of the next task, for one due on `due` and completed `today`. It is never past: the
    /// turns that were missed are skipped.
    pub(super) fn next(
        &self,
        due: NaiveDate,
        today: NaiveDate,
        day: Option<u32>,
    ) -> Option<NaiveDate> {
        if self.from == TodoRepeatFrom::Done {
            return self.after(today, 1, today.day());
        }
        let day = day.unwrap_or(due.day());
        (1..)
            .map_while(|n| self.after(due, n, day))
            .find(|d| *d > due && *d >= today)
    }
}

/// Make the task that follows one just completed, with its sub-tasks to do again and its files.
pub(super) async fn make_next(
    tx: &mut sqlx::PgConnection,
    t: &TodoTask,
    today: NaiveDate,
) -> Result<()> {
    let (Some(repeat), Some(due)) = (&t.repeat, t.due_date) else {
        return Ok(());
    };
    let day: Option<i16> = sqlx::query_scalar("SELECT repeat_day FROM todo_tasks WHERE id = $1")
        .bind(t.id)
        .fetch_one(&mut *tx)
        .await?;
    let Some(next) = repeat.0.next(due, today, day.map(|d| d as u32)) else {
        return Ok(());
    };
    let id = new_id();
    sqlx::query(
        "INSERT INTO todo_tasks (id, household_id, list_id, section_id, title, description, priority,
             assignee_id, due_date, due_time, repeat, repeat_day, position, created_by, reward_minor,
             reward_prize, reward_by)
         SELECT $2, household_id, list_id, section_id, title, description, priority, assignee_id,
                $3, due_time, repeat, repeat_day, position, created_by, reward_minor, reward_prize,
                reward_by
         FROM todo_tasks WHERE id = $1",
    )
    .bind(t.id)
    .bind(id)
    .bind(next)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO todo_tasks (id, household_id, list_id, parent_id, title, description, priority,
             assignee_id, due_date, due_time, position, created_by)
         SELECT gen_random_uuid(), household_id, list_id, $2, title, description, priority,
                assignee_id, due_date + $3::int, due_time, position, created_by
         FROM todo_tasks WHERE parent_id = $1",
    )
    .bind(t.id)
    .bind(id)
    .bind((next - due).num_days() as i32)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO todo_attachments (id, household_id, task_id, file_id, name, created_by, created_at)
         SELECT gen_random_uuid(), household_id, $2, file_id, name, created_by, created_at
         FROM todo_attachments WHERE task_id = $1",
    )
    .bind(t.id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE todo_tasks SET next_id = $2, next_due = $3 WHERE id = $1")
        .bind(t.id)
        .bind(id)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// A task is open again: the one it made goes, unless someone did something with it. Then that one
/// carries on, and this one doesn't repeat any more.
pub(super) async fn take_back(tx: &mut sqlx::PgConnection, id: Uuid) -> Result<()> {
    // Its files are the ones of this task, which keeps them.
    sqlx::query(
        "DELETE FROM todo_tasks n USING todo_tasks t
         WHERE t.id = $1 AND n.id = t.next_id AND n.completed_at IS NULL AND n.list_id = t.list_id
           AND (n.title, n.description, n.due_date) = (t.title, t.description, t.next_due)
           AND n.priority IS NOT DISTINCT FROM t.priority
           AND n.assignee_id IS NOT DISTINCT FROM t.assignee_id
           AND n.due_time IS NOT DISTINCT FROM t.due_time
           AND n.repeat IS NOT DISTINCT FROM t.repeat
           AND NOT EXISTS (SELECT 1 FROM todo_comments c WHERE c.task_id = n.id)
           AND NOT EXISTS (SELECT 1 FROM todo_tasks s WHERE s.parent_id = n.id AND s.completed_at IS NOT NULL)
           AND (SELECT coalesce(array_agg(title ORDER BY title), '{}') FROM todo_tasks WHERE parent_id = n.id)
             = (SELECT coalesce(array_agg(title ORDER BY title), '{}') FROM todo_tasks WHERE parent_id = t.id)
           AND (SELECT coalesce(array_agg(file_id ORDER BY file_id), '{}') FROM todo_attachments WHERE task_id = n.id)
             = (SELECT coalesce(array_agg(file_id ORDER BY file_id), '{}') FROM todo_attachments WHERE task_id = t.id)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    // `next_id` is empty by now when the other one is gone.
    sqlx::query(
        "UPDATE todo_tasks SET repeat = CASE WHEN next_id IS NULL THEN repeat END,
                repeat_day = CASE WHEN next_id IS NULL THEN repeat_day END,
                next_id = NULL, next_due = NULL
         WHERE id = $1 AND next_due IS NOT NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn every(every: u32, unit: TodoRepeatUnit, from: TodoRepeatFrom) -> TodoRepeat {
        TodoRepeat { every, unit, from }
    }

    #[test]
    fn counts_from_the_day_it_was_due() {
        let week = every(1, TodoRepeatUnit::Week, TodoRepeatFrom::Due);
        // Early, on the day, and three weeks late: the same day of the week, never past.
        for (today, next) in [
            ("2027-01-01", "2027-01-11"),
            ("2027-01-04", "2027-01-11"),
            ("2027-01-26", "2027-02-01"),
            ("2027-02-01", "2027-02-01"),
        ] {
            assert_eq!(week.next(d("2027-01-04"), d(today), None), Some(d(next)));
        }
        let other = every(2, TodoRepeatUnit::Day, TodoRepeatFrom::Due);
        assert_eq!(
            other.next(d("2027-01-04"), d("2027-01-07"), None),
            Some(d("2027-01-08"))
        );
    }

    #[test]
    fn counts_from_the_day_it_is_done() {
        let week = every(1, TodoRepeatUnit::Week, TodoRepeatFrom::Done);
        assert_eq!(
            week.next(d("2027-01-04"), d("2027-01-26"), None),
            Some(d("2027-02-02"))
        );
        let month = every(1, TodoRepeatUnit::Month, TodoRepeatFrom::Done);
        assert_eq!(
            month.next(d("2027-01-04"), d("2027-01-31"), Some(4)),
            Some(d("2027-02-28"))
        );
    }

    #[test]
    fn the_31st_comes_back_after_a_short_month() {
        let month = every(1, TodoRepeatUnit::Month, TodoRepeatFrom::Due);
        let feb = month
            .next(d("2027-01-31"), d("2027-01-31"), Some(31))
            .unwrap();
        assert_eq!(feb, d("2027-02-28"));
        assert_eq!(month.next(feb, feb, Some(31)), Some(d("2027-03-31")));
        assert_eq!(
            month.next(d("2027-03-31"), d("2027-03-31"), Some(31)),
            Some(d("2027-04-30"))
        );
        assert_eq!(
            month.next(d("2027-01-15"), d("2027-01-15"), Some(15)),
            Some(d("2027-02-15"))
        );
        let year = every(1, TodoRepeatUnit::Year, TodoRepeatFrom::Due);
        assert_eq!(
            year.next(d("2028-02-29"), d("2028-02-29"), Some(29)),
            Some(d("2029-02-28"))
        );
        assert_eq!(
            year.next(d("2031-02-28"), d("2031-02-28"), Some(29)),
            Some(d("2032-02-29"))
        );
    }

    #[test]
    fn takes_1_to_365() {
        let ok = |n| {
            every(n, TodoRepeatUnit::Day, TodoRepeatFrom::Due)
                .check()
                .is_ok()
        };
        assert!(!ok(0) && ok(1) && ok(365) && !ok(366));
    }
}
