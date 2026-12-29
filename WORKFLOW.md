# How we work on Homy

> **Last updated:** 2026-12-29 (worktrees and merges through `forklift`; the general guidelines moved to its guides)

Several AI agents work on Homy at the same time, on one computer. The guidelines, which hold for any project, are in
`forklift guide`: start with `forklift guide principles`. This file only holds what we decided for Homy.

## A task

```sh
cd "$(forklift take add-search)"   # one of the 4 permanent worktrees, on a new branch
# work and commit
forklift check                      # once, when the batch of edits is finished
forklift land                       # waits its turn, checks on top of main, moves main
forklift give                       # after stopping what you started there
```

- While coding, run only the test of the thing you change, by name (`pnpm server:related photos`,
  `pnpm e2e:related photos`).
- A quick change of looks or words (corners, colors, a label) goes straight in the main checkout, with lint, types and a
  look in the app. Check first that nobody has uncommitted work in the same files, and commit only yours.
  What can hide, move or cover something, and any change of behavior, data or server, follows the normal way.
- Work that must wait: commit it, then `forklift give --keep`. `forklift take` with the same name continues it.
- Read `pnpm e2e:related --list` when a small change asks for many tests: find the file that asks, and report it or repair
  the choice as a task of its own. Add a test by hand when your change reaches something that the list doesn't show.
- After landing, start `forklift full --due` in the background and go on. When the last one failed (`forklift status`),
  only its repair lands (`forklift land --fix`).
- Start one test run at a time in a worktree. If a command waits for its turn, let it wait.
- Never make a test pass by raising its timeout, retrying it or skipping it. Find the cause.
- Read the result, not only the exit code: a run that reports no passed test tested nothing.

## Telling the user

- **Always show progress. This is mandatory in every task, whatever its size or length.** Write a
  `**PROGRESS n%**` line in every message until the task is done, from the first one: while reading
  and writing code too, not only during builds and tests. For a task with several steps, write the
  `**OVERALL n%**` line when it starts as well. The formats are below.
- Never go more than about 30 seconds without a message. Run any command that may take longer in the
  background, wait for it 30 seconds at a time, and report in between.
- Each progress report is one short line for each thing under way: `**PROGRESS n%** - <step in a few words>`,
  such as `**PROGRESS 60%** - Browser tests of the photo pages`. Name the step that takes time, not
  the session's whole task; `n` is how far that step is. Base `n` on countable work (tests or files
  done out of the total), so that the pace can be measured. Add ` - __about <time> left__` only with
  a real basis, such as an earlier run of the same step; otherwise leave it out, because the time
  left is measured from the pace of your reports. Don't estimate it again in each report. Never
  write 100%: say that the step is done, add a few words on what is left, and go on.
- For a task with several steps, add `**OVERALL n%** - step <i> of <total>: <step>` on its own line
  when a step starts or ends, not every 30 seconds; `n` is how far the session's whole task is.
- End the message with the state of the work, each on its own line: `**MERGED SUCCESSFULLY**` after a
  checked merge, or `**WAITING FOR MERGE**` with what blocks it. Then `**TASK COMPLETED**`, in a
  worktree or not, only when everything asked is done, tested, committed and merged as needed: the
  user clears the session on it. Never write it while something is left, waiting or failing.
- Report what ran, what was skipped and why, and how long it waited, compiled and tested.
