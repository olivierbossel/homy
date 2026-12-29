# Design

## The place of Share… is not each menu's choice
Actions about who sees an item carry `share: true` (`shareEntry` does it). `shownActions`, which every
menu goes through, puts them after the item's own actions and before what removes it. A new app gets
the right order without knowing the rule.

## Sharing one contact or one event
Both must be in a list, so they move to the default one of the space, made when it is missing. A
changed occurrence takes its whole series along. The member must be able to edit both spaces, and a
read-only list lets nothing go.

## Sharing a default
The list keeps its content, address and settings. It is the default of its new space only when that one
had none. The space it left gets a new default, so that new items always have a place.

## Files
Their space is part of their path, so sharing is a move to the Files of the other space
(`/files/transfer`), under another name when theirs is taken.
