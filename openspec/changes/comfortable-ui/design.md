# Design

## One UI for everyone
There is no "simple mode". A second mode doubles what has to be designed and tested, and people who
need it don't find the switch. The page stays simple because rarer actions sit one step away.

## Sizes are tokens
`index.css` holds the sizes: `--control` (44px), `--control-sm` (40px, 44px on touch),
`--control-xs` (32px, 40px on touch, for controls inside a chip or a field), `--nav-row`,
`--panel-pad` and `--gutter`. Components use them as `h-(--control)`. Touch is
`any-pointer: coarse`, so a laptop with a touch screen gets the large sizes too.

The type scale is raised once in `@theme` (`text-sm` 16px, `text-xs` 14px), so call sites keep their
class names. Text that must stay small (calendar cells, photo badges) has an explicit size.

## One "Options" menu per page
`PageMenu` takes the same action list as item menus, so labels, order and keyboard behaviour match
everywhere. Everyday actions come first, then settings, and deleting last.

## Files: one click opens
Double click is not discoverable and doesn't exist on touch screens, where a tap already opened. The
same handler now serves both. Selecting keeps Cmd/Ctrl, Shift, the rectangle, Select mode and the
keyboard, so nothing is lost for people who manage many files.

## Checked by a test
`e2e/tests/comfort.ts` measures every visible control, counting its hit area, on every page and in
the main menus and windows, with a mouse and on a phone. A new control that is too small fails.
