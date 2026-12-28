# A fast and safe development workflow

> **Last updated:** 2026-12-28 (agents report the progress and time left of long tasks)\
> **Applies to:** any stack, with several people or AI agents on one machine\
> **Reference implementation:** the Homy repository, `scripts/e2e-related.mjs`, `server-related.mjs`,
> `passed-tests.mjs`, `heavy.mjs` and `e2e-full.mjs`
>
> When you change this file, update the date and the few words after it in the same commit. In a copy,
> compare this date with the original's to see whether it is behind.

For projects where several people or AI agents work at the same time on one machine, each in its own
git worktree. It applies to any stack. To adopt it, follow [Adopting it](#adopting-it), build the
commands with [How to build it](#how-to-build-it), and paste
[Rules for agents](#rules-for-agents) into the project's `CLAUDE.md` or `AGENTS.md`.

## The idea

1. **Run only what a change can break.** Choose tests from the changed files.
2. **Never run the same thing twice.** Remember what passed and what was built, for every worktree.
3. **Run everything regularly, but never wait for it.** The full suite runs in the background and
   catches what the choice missed.
4. **When in doubt, run more.** A change the tools can't place runs everything.
5. **Limit how much runs at once.** On a saturated machine, tests time out and fail for no reason.

Rules 1, 2 and 5 make it fast. Rules 3 and 4 keep it safe. Don't adopt the first group without the
second.

## When each check runs

| When | What | Wait for it? |
| --- | --- | --- |
| While coding | The test of the thing being changed | Yes |
| Before a commit | Lint and types, fast unit tests, the related slow tests | Yes |
| After a rebase | The related tests again: only those touched by what came in will run | Yes |
| After a merge | The full suite, at most once a day, at low priority | No |
| Before a release | The full suite, on the exact release commit | Yes |

If the full suite fails on the main branch, fixing it comes before the next feature.

Don't select what is already fast. If all the unit tests take a few seconds, run them all.

## One worktree per task

- Each session has its own worktree and branch, made from the main branch. Nobody edits files in the
  main checkout, except for [small changes](#small-changes).
- Commit in the worktree, rebase on the main branch, run the related tests, then fast-forward the
  main branch (`git merge --ff-only`). Remove the worktree and its branch.
- Each test run gets **its own ports, database and data folder**. Ask the system for free ports
  instead of fixing them, name the database after the process, and delete both at the end.
- Before editing a shared file (build scripts, lockfiles, agent instructions), check whether another
  worktree has changes in it (`git -C <worktree> status`) and agree on who edits what.

### Small changes

Match the process to what the change can break. A quick change of looks or words (corners, colors, a
label, a document) needs no worktree and no slow tests:

- Make it in the main checkout, after checking that nobody has uncommitted work in the same files.
- Run lint and types, look at the result in the running app, and commit only your own files.

Anything that can hide, move or cover something (sizes, spacing, visibility), and any change of
behavior, shared code, server or data, follows the normal way.

## Choosing the tests

Compare the branch with the point where it left the main branch, and include uncommitted and new
files. Then map each changed file to tests:

| Changed file | Tests to run |
| --- | --- |
| A test file | Itself |
| A test helper or fixture | The tests that use it |
| Code of one feature | The tests of that feature |
| A component used by a few pages | The tests of those pages |
| A component, style or hook used everywhere | A few "guard" tests that visit every page |
| Lockfile, build settings, shared core code | Everything, or the guards for slow browser tests |
| Documents, translations | Nothing |
| Only the value of corners or colors | Only the tests that measure them |
| A file with no known mapping | Everything, and say so |

- Prefer the tool's own graph when it has one (`vitest --changed`, `jest --findRelatedTests`,
  `nx affected`, `turbo --affected`, `bazel`). For browser or API tests, which no import graph
  covers, matching folder and file names works well when tests are named after features.
- Provide a `--list` option that shows what would run **and which file asked for it**, and a way to
  name tests by hand.
- Test the picker itself. Replay it on the last 50 to 100 commits: if most of them run everything,
  look at which files cause it and place them better.

## Remembering what passed

After a run, record each test file that passed, together with the hash of every file of the code at
that moment. Before the next run, skip a chosen test when **the files that differ since its last pass
would not choose it**. Keep the record outside the worktrees so that they all share it.

What keeps this correct:

- Compare with the version where the test really ran. Never carry a skip forward as if it were a
  pass, or small changes add up unnoticed.
- Record passes per test file, even when another file failed. After a fix, only the failed ones run.
- Record nothing if the code was edited during the run, or if the run was interrupted.
- A test that passed on a retry, or that was never reached, is not a pass.
- The full suite only skips what passed on **exactly** the same code. It is the check on the picker,
  so it can't rely on the picker.
- Provide `--force`.

## Sharing builds between worktrees

From the simplest to the most effective:

1. **Package managers:** use a shared store (pnpm, uv, Go modules, Gradle and Cargo registries do it).
2. **Finished binaries:** store them under a hash of their sources, the compiler version and its
   flags. Worktrees with the same sources run the same binary. A change to the client then never
   compiles the server. Before storing one, check that the sources didn't change during the build.
3. **Build folders:** start a new worktree's build folder as a copy of the closest worktree's.
   Copy-on-write makes it take seconds and almost no disk space (`cp -cR` on APFS,
   `cp -R --reflink=auto` on btrfs and XFS).

Don't point every worktree at one build folder: builds wait for each other's lock, and one branch's
output can replace another's.

**The trap with copied build folders.** Cargo, Make and others decide what is up to date from file
**dates**, not contents. A new checkout looks newer than the build, so everything is rebuilt. The
reverse is worse: a different file with an older date is taken as already built, and you test the
wrong code. After the copy:

- give a file with the **same content** as the original its original date;
- give **every other file** the current date;
- do the same for folders that a build script watches;
- don't copy outputs that contain the path of their checkout (in Rust, `env!("CARGO_MANIFEST_DIR")`);
- don't copy while the other worktree is building.

Tests often build external libraries with other options than the application does. Take the library
builds that the closest worktree lacks from the others: they don't depend on the project's sources.

Write a test for the trap: different content, older date, and check that the new code runs.

## Sharing the machine

This often gains more than any cache. Check the load first (`uptime`, and swap use): a load well
above the number of cores means that everything is slow because too much runs at once.

- Put heavy work (compilation, browser tests) of **all worktrees** behind one small queue, for example
  two places. A place is a lock file holding a process number. If that process is gone, the place is
  free. What a job starts uses the job's own place, otherwise it waits for itself.
- Run the background suite at low priority (`nice`), with few workers, and allow only one at a time.
- Don't raise timeouts to hide a saturated machine. Reduce what runs at once.

## Keeping the disk small

Each worktree can hold gigabytes of build output, and a full disk stops everyone.

- Remove a worktree as soon as it is merged.
- Provide one cleaning command that deletes only what can be rebuilt, and skips a folder that a build
  is using. Run it automatically when free space is low.
- When the build tool is upgraded, check that cleaning still finds the old files: their folders move.
- Never delete automatically: settings and secrets, uploaded files, databases, uncommitted work.

## Keeping tests fast and reliable

- Each test creates its own data, so that tests can run in parallel in any order.
- Wait for a condition, never for a fixed time.
- Make retry delays, polling and similar timings configurable, and short in tests.
- When each test gets a database, create it from a prepared template instead of replaying every
  migration.
- Treat an unstable test as a bug: fix it, don't rerun it until it passes.
- When a check is slow, measure where the time goes before changing anything.

## How to build it

Instructions for the agent that sets this up in a project. Build the parts in this order, each as a
small script behind one command, and commit each with its tests. Names in `code` are suggestions.

### Before you start

1. List the kinds of tests and time each one. Leave those that take seconds alone: always run them all.
   The rest of this section is for the slow ones.
2. Check whether the test tool already selects by import graph (see
   [Choosing the tests](#choosing-the-tests)). If it does and it covers your tests, use it and skip
   part 1.
3. Make sure that test files are named after features (`photos-albums`, `invoices`). Rename those that
   aren't: the picker relies on it.

### Part 1: the picker

Write it as a function without side effects, so that it can be tested without running anything:

`related(changedFiles, allTests) → { tests: Map<test, the file that asked for it>, unknown: files }`

**Get the changed files.** Take the point where the branch left the main branch, not the main
branch's latest commit, or other people's work counts as yours:

```sh
base=$(git merge-base HEAD main)
git diff --name-only "$base"                  # commits and uncommitted changes
git ls-files --others --exclude-standard      # new files
```

**Map each file.** Apply the first rule that fits, and add up the tests of all the files:

1. A test file: itself.
2. A test helper or fixture: the tests whose source mentions it. If every test uses it, the guards.
3. A document, a translation, a unit test: nothing.
4. A file where only corner or color values changed: only the tests that measure those (see below).
5. A lockfile, build setting or test setting: the guards and the sign-in test, or everything if that
   is affordable.
6. A file in a feature's folder: the tests named after the feature. For a page, also the guards that
   measure pages.
7. A shared component: follow the imports up to the pages that use it. Up to about 4 pages, apply rule
   6 to each. More, or none found: the guards.
8. Anything else: everything (or the guards and the sign-in test for slow browser tests), and add the
   file to `unknown` so that the command prints it.

The **guards** are three to five tests that walk every page and check what a shared change can break:
the page opens, nothing overflows, controls are large enough, the keyboard reaches everything.

**Match names by words.** Split file and test names on `-`, `_` and `/`, make words singular, and
ignore those that say nothing (`page`, `index`, `list`, `utils`). A test is about a file when they
share a word. Two additions make this work in practice:

- a small table of aliases, for areas whose tests have other names (`money` → `budget`, `invoice`);
- in a feature with more than about 4 tests, keep only those that match the file's own subject, plus
  the feature's main test (`photos/album-picker` → `photo-albums` and `photos`, not all of `photo-*`).

**Recognize changes of looks.** Read the file at `$base` and now. In both, replace every corner value
with a placeholder, then every color value. If the two texts are then equal, nothing else changed.
Replace values only, so that adding or removing a class still counts as a change. Don't treat as looks
what can hide something or has a meaning: transparency, the color of errors, sizes, spacing.

**The command**, `test:related`:

| Call | Does |
| --- | --- |
| `test:related` | Picks, removes what already passed, prints the list with reasons, runs it |
| `test:related --list` | Prints the list and stops |
| `test:related photos inbox` | Runs the tests with these words in their name |
| `test:related --all` | Picks every test |
| `test:related --force` | Also runs what already passed |

It exits with an error when a test fails **or when the tests could not start**.

**Test the picker** with at least one case per rule above, one that checks that every guard exists, and
one that checks that a page does *not* ask for another feature's tests. Then replay it on the last 50
to 100 commits and read which files ask for the most.

### Part 2: a run that meets no other

Each run of `test:related`:

1. waits for a place in the queue (part 4);
2. asks the system for free ports (listen on port 0, note the number, close);
3. creates a database named after its process, and a temporary folder for data;
4. passes all of these to the servers and tests through environment variables;
5. at the end, **also after a failure or a signal**, stops the servers, deletes the database and the
   folder, and gives its place back.

Mind what is still shared inside one worktree: the folder for traces and screenshots (a run empties it
when it starts or ends, and breaks the other one), and development servers that refuse to start twice
in the same folder. Give each run its own output folder, or run only one at a time per worktree.

### Part 3: the memory of what passed

Store one file per version of the code, in a cache folder shared by all worktrees and ignored by git:

```json
{ "files": { "src/a.ts": "<hash>", "src/b.ts": "<hash>" }, "passed": ["photos", "inbox"] }
```

- `files` holds every file that can change a test's result, uncommitted ones included. Leave out
  documents and unit tests. The file's name is a hash of `files`.
- **After a run:** compute the hash again. If it changed during the run, record nothing. Otherwise
  add the tests that passed at the first attempt, read from the tool's JSON report and not from its
  exit code.
- **Before a run**, for each picked test:

```text
for each stored version where the test passed:
    changed = files that differ between that version and now
    if related(changed) has no unknown file and doesn't include the test:
        skip the test
```

- With `--all` or names given by hand, skip only what passed on exactly the same version.
- Write to a temporary file, then rename it, since several runs may write at once. Keep the newest 50.

**Test it:** a relevant change runs the test again, an unrelated one doesn't, and two small changes in
a row are compared with the version that really ran.

### Part 4: the queue

A folder shared by all worktrees holds one lock file per place, two by default. To take a place, create
the file in one atomic step with your process number in it. If it exists, check whether that process is
alive: if it isn't, the place is free. Otherwise wait half a second and try again, and say once that you
are waiting. Set an environment variable for the processes you start, so that a test run which starts a
build doesn't wait for its own place. Put builds and slow tests of all worktrees behind it.

### Part 5: the full suite

`test:full` runs `test:related --all` on the main branch's latest commit, in a temporary worktree, at low
priority and with few workers. It uses no place in the queue, and a lock file allows one at a time. It
writes the commit, date, result and failed tests to a file that `--status` prints. `--due` does nothing
if the last run is less than a day old.

### Check the result

Do each of these and look at what runs:

1. Change one feature's page: its tests and the page guards, nothing else.
2. Run the same command again: nothing.
3. Change a corner value: at most the test that measures corners.
4. Break a test on purpose, run, repair it, run: the second run starts with that test only.
5. Add a file in a folder that the picker doesn't know: it is reported, and more runs, not less.
6. Stop a run halfway: no server, database, folder or place in the queue is left.
7. Make the servers fail to start: the command exits with an error, and nothing is recorded as passed.

## Adopting it

Do it in this order. Each step is useful alone. [How to build it](#how-to-build-it) explains steps 2 to
6 in detail.

1. **Measure.** Time the full suite, the ten slowest tests, a build in a new worktree, and a build
   after a one-line change. Note the machine's load at that moment.
2. **Isolate.** One worktree per task, with its own ports, database and data folder.
3. **Limit.** Add the queue for heavy work.
4. **Background.** Move the full suite to a low-priority background run with a `--status` option.
5. **Choose.** Add the picker with `--list`, its tests, and "unknown runs everything".
6. **Remember.** Record passes per test file, shared by the worktrees.
7. **Share builds.** Binaries by hash first, then copied build folders if compiling still dominates.
8. **Measure again,** and remove what brought nothing.

Suggested commands, whatever the task runner:

| Command | Does |
| --- | --- |
| `test:related` | The tests of what the branch changes (`--list`, `--force`, or names) |
| `test:full` | Everything, on the main branch, in the background (`--due`, `--status`) |
| `clean` | Deletes what can be rebuilt (`--check` only shows sizes) |

### It works when

- A change to one feature runs a small part of the suite.
- Running the same command twice runs nothing the second time.
- After one failure, the next run starts with the failed tests only.
- A new worktree is ready to test without recompiling what others already compiled.
- The full suite rarely finds what the related tests missed. When it does, add the missing mapping to
  the picker in the same commit as the fix.

## Rules for agents

Copy this into `CLAUDE.md` or `AGENTS.md`, with the project's own commands.

```markdown
## Development workflow
- Work in your own worktree and branch, not in the main checkout. Exception: a quick change of looks
  or words (corners, colors, a label) goes straight in the main checkout with lint, types and a look
  in the app, without slow tests; commit only your own files. Before editing a shared file,
  check that no other worktree has changes in it, and agree with the session that does.
- Before a commit, run lint, types and `test:related`. It chooses the tests from what the branch
  changes and skips those that already passed. Don't run the full suite, and don't wait for it.
- Add a test by hand when your change reaches something that `test:related --list` doesn't show.
- After a rebase, run `test:related` again: it runs only what the new changes touch.
- After a merge, start `test:full --due` in the background and continue. If the last one failed
  (`test:full --status`), fix it before the next feature.
- Start builds and tests through the project's commands: they share builds between worktrees and
  limit how many run at once. If one waits for its turn, let it wait.
- Read the result, not only the exit code: a run that reports no passed test tested nothing.
- Start one test run at a time in a worktree.
- Never make a test pass by raising its timeout, retrying it or skipping it. Find the cause.
- When a check is slow, find out why and fix that. Don't skip it.
- Once the checks pass, merge into the main branch without asking. Check that it holds your commits,
  then remove your worktree and its branch.
- When something takes time (more than a few minutes, or left running in the background), report how
  far it is with `**PROGRESS n%** - what is running - __time left__` on its own line, one line for each
  thing under way. In the middle, sum up in a few words the step that takes time, such as
  `**PROGRESS 60%** - Browser tests of the photo pages - __about 4 min left__`, not the name of the
  session's whole task; `n` is how far that step is, and the time left is for that step too. Estimate
  it from what has run so far (time spent, tests or files done out of the total) or from an earlier
  run, and correct it in each report. With nothing to base it on yet, write `time left unknown`
  rather than a guess. Do it when the step starts, then about every 30 seconds until its end:
  wait for it 30 seconds at a time and report in between, instead of ending the turn in silence. Add
  a few words on what is left after it. Never write 100%: say that the step is done and go on.
- End the message with the state of the work, each on its own line: `**MERGED SUCCESSFULLY**` after a
  checked merge, or `**WAITING FOR MERGE**` with what blocks it. Then `**TASK COMPLETED**`, in a
  worktree or not, only when everything asked is done, tested, committed and merged as needed: the
  user clears the session on it. Never write it while something is left, waiting or failing.
- Report what ran, what was skipped and why.
```
