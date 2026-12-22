# Design

- `budgets(household_id, category_id UNIQUE, amount_minor ≥ 0)`. The currency is always the
  household's: changing the household currency leaves the amounts as they are and only affects how
  they are interpreted.
- **Spent** for a category over a period is `−sum(amount_minor)` over that category's
  transactions in the period:
  - in the household currency only
  - excluding transfers (`transfer_id IS NULL`)
  - can be negative when refunds outweigh purchases (clamped to 0 for display)
- **Income** is the sum of the positive amounts in income categories plus uncategorised positive
  amounts, excluding transfers.
- **Uncategorised spending:** the negative amounts with no category, excluding transfers.
- **Suggestions:** for each expense category with spending in the 3 full months before the
  current one, the total divided by 3 and rounded up to a whole major unit.
- **History:** for each of the last N months, ending with the given month: spent (expense
  categories plus uncategorised) and income.

## UI
- The headline is "Spent X of Y". A thin meter shows spent against planned, with a tick at the
  pace of the month (elapsed days ÷ days in month), visible for the current month only.
- Each category meter is a single neutral ink fill.
  - Over budget shows the destructive status colour together with an icon and an "over by" label,
    never colour alone.
  - Running ahead of pace shows a warning label.
- The 6-month chart is one series (spending), with thin rounded bars and the current month in full
  ink.
  - Hover or focus shows a tooltip with spent and income.
  - An `sr-only` table gives the same data to screen readers.
