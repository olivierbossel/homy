# Proposal

## Why

Groceries are the most frequent shared chore in a household. Everyone adds to the list during the
week; whoever goes to the shop needs it sorted by aisle and up to date while they tick items off.
Usual items ("staples") should be one tap away. Adding should be as fast as typing a sentence, so
the chat assistant can add items later as well.

## What Changes

- **Lists:**
  - Shopping lists per household. A default "Groceries" list is created on first use.
  - A list can be renamed, deleted, and reordered.
- **Items:**
  - name, optional quantity and note, aisle, checked state
- **Quick add:**
  - `POST /shopping/lists/{id}/items` takes free text such as `lait, 2 kg pommes, oeufs x6`.
  - It splits the text into items, pulls out quantities, and skips names already unchecked on
    the list.
- **Aisles:**
  - A built-in EN/FR keyword dictionary assigns an aisle: produce, bakery, dairy, meat & fish,
    frozen, pantry, drinks, household, personal care, other.
  - When a member moves an item to another aisle, the household's choice is remembered for that
    name.
- **Clearing:**
  - `POST /shopping/lists/{id}/clear` removes checked items and records them in the purchase
    history.
  - `GET /shopping/lists/{id}/suggestions` returns the most often bought items that are not on
    the list (staples).
- **App:**
  - a Shopping module with list tabs, a quick-add bar, and items grouped by aisle with large tap
    targets
  - checked items fall to the bottom; one button clears them
  - staple suggestions appear as chips
  - the open list refreshes every few seconds, so a second person in the shop sees changes
  - Today shows how many items are on the lists

## Capabilities

### New Capabilities
- `shopping`: shared shopping lists, quick add, aisles, history and staples.

## Non-goals

- Prices, stores and loyalty cards.
- Recipes and meal planning (later).
- Push-based real-time sync (polling for now).
