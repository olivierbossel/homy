# Design

## Storage
- `shopping_lists(id, household_id, name, position)`
- `shopping_items(id, household_id, list_id, name, quantity, note, aisle, checked, checked_at,
  position, created_by)`
- `shopping_aisles(household_id, name_key, aisle)`: the household's aisle choices
- `shopping_history(household_id, name_key, name, times, last_bought)`

`name_key` is the lower-cased, accent-folded, trimmed name, with a trailing plural `s` removed.

## Quick add parsing
Text is split on newlines, commas and semicolons. For each part, the quantity is read in this
order:
1. a leading number with an optional unit (`2`, `2 kg`, `500g`, `1.5 l`, `3 boîtes de`)
2. a trailing `x6` or `×6`
3. a trailing number in parentheses (`(2)`)

What remains is the name, with its first letter in upper case. Empty names are dropped.

## Aisle
The aisle is chosen in this order:
1. the household's remembered choice for the `name_key`
2. the first dictionary keyword found in the `name_key`; longer keywords are tried first
3. `other`

## Ordering
Items are sorted by aisle in the store order (produce first, household last), then by when they
were added. Checked items come last, the most recently checked first.
