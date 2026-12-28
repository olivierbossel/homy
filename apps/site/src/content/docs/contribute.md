Homy is made for families first, and by whoever wants to help. You don't need to write code to be useful.

## Ways to help

- **Report a problem.** [Open an issue](https://github.com/olivierbossel/homy/issues) with what you did, what you expected and what happened. Homy's version is in **Installation**. Leave out names, amounts and documents of your household.
- **Tell us what is missing.** Describe the moment in your family's life where Homy didn't help, rather than the button you imagine. It leads to better solutions.
- **Improve the documentation.** Each page of this site has an edit link at the bottom.
- **Translate or fix wording.** The app speaks English and French. Its texts are in `packages/core/src/i18n`.
- **Write code.** Start with [setting up](/docs/development/), then the [architecture](/docs/architecture/).
- **[Donate](/donate/).** It pays for development time and devices to test on.

## Before you write code

Open an issue first for anything larger than a fix, so nobody spends a weekend on something that can't be merged. For a small fix, go ahead.

Each feature starts as a short proposal with [OpenSpec](https://github.com/Fission-AI/OpenSpec), in `openspec/changes/<id>`: why, what changes, and what stays out. The current behaviour of every part of Homy is written in `openspec/specs/`. Read the one you are about to change: it is the shortest way to understand it.

## How a change gets in

1. Fork the repository and make a branch from `main`.
2. Make the change with its [tests](/docs/tests/), and update the spec and the documentation it affects.
3. Run the checks:

```sh
pnpm lint && pnpm typecheck && pnpm test
pnpm e2e:related       # the app's tests of what you changed
pnpm server:lint && pnpm server:related
```

4. Commit with a [conventional message](https://www.conventionalcommits.org), such as `feat(shopping): sort lists by shop`.
5. Open a pull request that says what changes for the people who use Homy.

## Conventions that matter

- **Private by default.** Every query is limited to the household, then to the spaces the member sees. New items start in the member's own space. This is the first thing a review looks at.
- **No household content in the logs.** Ids, codes, counts and durations only.
- **Simple first.** One main action on a page, controls that are easy to touch, and everything reachable with the keyboard. `PRODUCT.md` and `DESIGN.md` say why and how.
- **Two languages.** Every text goes in both `en.ts` and `fr.ts`.
- **Money is an integer** in the smallest unit, with its currency.
- **Nothing jumps.** What appears, leaves or moves does so with a short transition, and none for people who asked their system for less motion.

`CLAUDE.md` in the repository holds the full list, for people and for AI agents alike.

## Security problems

Please don't describe a security problem in public. Open an issue that only says you found one, without details, and we'll arrange a private way to send them.

## Licence

Homy is under the [Apache License 2.0](https://github.com/olivierbossel/homy/blob/main/LICENSE). What you contribute is under the same licence.
