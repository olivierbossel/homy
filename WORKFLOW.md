# A fast and safe development workflow

> **Last updated:** 2026-12-29 (one command after a batch of edits, a share of the processors per build, what a build must not carry)\
> **Applies to:** any stack, with several people or AI agents on one machine\
> **Reference implementation:** the Homy repository, `scripts/e2e-related.mjs`, `server-related.mjs`,
> `passed-tests.mjs`, `heavy.mjs`, `server-binary.mjs`, `server-check.mjs` and `e2e-full.mjs`
>
> When you change this file, update the date and the few words after it in the same commit. In a copy,
> compare this date with the original's to see whether it is behind.

For projects where several people or AI agents work at the same time on one machine, each in its own
git worktree. It applies to any stack. To adopt it, follow [Adopting it](#adopting-it), build the
commands with [How to build it](#how-to-build-it), and paste
[Rules for agents](#rules-for-agents) into the project's `CLAUDE.md` or `AGENTS.md`. If the project
already follows an older version, go to [Updating an existing setup](#updating-an-existing-setup).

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

If the full suite fails on the main branch, fixing it comes before the next feature. The choice of tests
is only safe while the full suite runs and passes: when it is failing or overdue, `test:related` says so
at the top of its output.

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
| A shared module | The tests of the features that use it; everything when most of them do |
| Lockfile, build settings, code that everything stands on | Everything, or the guards for slow browser tests |
| Documents, translations | Nothing |
| A generated file (API client, schema, types) | Nothing: what it is generated from chooses the tests |
| Only lines that declare a module (`mod x;`, a line of an index file) | Nothing: the module's own file chooses |
| Only the value of corners or colors | Only the tests that measure them |
| A file with no known mapping | Everything, and say so |

- Prefer the tool's own graph when it has one (`vitest --changed`, `jest --findRelatedTests`,
  `nx affected`, `turbo --affected`, `bazel`). For browser or API tests, which no import graph
  covers, matching folder and file names works well when tests are named after features.
- Provide a `--list` option that shows what would run **and which file asked for it**, and a way to
  name tests by hand.
- **Look for the files that change in most branches** (module lists, generated clients, registries,
  lockfiles). One of them placed under "everything" cancels the whole system without anyone noticing.
- Skipping generated files needs a check, in the lint or in CI, that they match their source.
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
- A file that the picker can't place cancels every skip, which is right for a truly unknown file and
  very costly for one that changes all the time. Place generated files and module lists first.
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

**Compile once per run.** Several build commands in a row, each for other packages or targets, may
compile the same code again with other options or features. Build everything that the run needs with one
command and one set of options, then run the test programs. To check it, count how many times each
package is compiled in the output of one run: a library should appear once, or twice if its own unit
tests need another build.

**Give every command the same options.** The server, the generated client and the tests may each ask for
other features of the same libraries, and then each compiles its own copy of the project. In Cargo, the
dependencies of tests change the features of the others: build the program with the options that the tests
use, and check that a second command after the first compiles nothing.

**Leave out of a build what it can read when it runs**, in development only: migrations, fixtures,
templates. They change often, and each change compiles what carries them. Releases still carry them. Find
them from the folder that the program runs in, never from the path where it was compiled, since worktrees
share builds.

**Incremental caches stay where they are.** `rustc` ignores one that comes from another folder, so copying
it to a new worktree brings nothing. Don't delete the recent ones when cleaning: the next change would
compile everything again.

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
- **Short jobs go first.** Otherwise a test of 30 seconds waits behind a run of 25 minutes. Order those
  that wait by expected time, taken from earlier runs, and let a job that has waited long enough
  (10 minutes, for example) go before any other, so that long ones get their turn.
- Give each build its share of the processors: all of them divided by the number of places
  (`CARGO_BUILD_JOBS`, `make -j`). By default each takes them all.
- Put everything that compiles behind the queue, also what hides a build, such as generating a client.
- Hold a place only while working: choose the tests and check what already passed before taking it.
- Count memory as well as processors. When swap is nearly full, one place is faster than two.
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
- When a check is slow, measure where the time goes before changing anything. Every run ends with one
  line that splits its time: `waited 9 min, compiled 7 min, tested 1 min`. Each part has its own cure:
  the queue, the builds, the choice of tests.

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
3. A document, a translation, a unit test, a generated file: nothing. List the generated files by name.
4. A file where only corner or color values changed: only the tests that measure those (see below). A
   file where only module declarations were added or removed: nothing (see below).
5. A lockfile, build setting or test setting: the guards and the sign-in test, or everything if that
   is affordable.
6. A file in a feature's folder: the tests named after the feature. For a page, also the guards that
   measure pages.
7. A shared component or module: follow the imports up to the pages or features that use it. Up to about
   4, apply rule 6 to each. More, or none found: the guards for browser tests, everything for the others.
   Do it on the server too: a new shared file, whose name no test has, is otherwise unknown.
8. Anything else: everything (or the guards and the sign-in test for slow browser tests), and add the
   file to `unknown` so that the command prints it.

The **guards** are three to five tests that walk every page and check what a shared change can break:
the page opens, nothing overflows, controls are large enough, the keyboard reaches everything.

**Match names by words.** Split file and test names on `-`, `_` and `/`, make words singular, and
ignore those that say nothing (`page`, `index`, `list`, `utils`). A test is about a file when they
share a word. Two additions make this work in practice:

- a small table of aliases, for areas whose tests have other names (`money` → `budget`, `invoice`);
- in a feature with more than about 4 tests, keep only those that match the file's own subject, plus
  the feature's main test (`photos/album-picker` → `photo-albums` and `photos`, not all of `photo-*`);
- for a file whose own subject matches no test, such as the feature's main page, take the subjects
  from the names in the changed lines and of the functions around them. Keep the tests that match them,
  the main test and the page guards. If nothing matches, run all of the feature's tests.

An alias must not be wider than the thing: `share-link` is about the tests of sharing, not about every
test of files.

**Recognize changes of looks.** Read the file at `$base` and now. In both, replace every corner value
with a placeholder, then every color value. If the two texts are then equal, nothing else changed.
Replace values only, so that adding or removing a class still counts as a change. Don't treat as looks
what can hide something or has a meaning: transparency, the color of errors, sizes, spacing.

**Recognize module declarations** in the same way: remove the lines that only declare a module from both
versions. If the texts are then equal, the file asks for nothing. The compiler finds a wrong declaration,
and the declared file is in the list of changes with its own tests. A line with a condition or an
attribute, or a re-export under another name, is a real change.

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
to 100 commits, and on the branches under way. Read which files ask for the most and how often everything
runs. If that is more than about one commit in ten, place the files that cause it. Do it again every few
weeks: projects grow new shared files.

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

- Leave generated files out of `changed`, as rule 3 of the picker does: they must be neither unknown nor
  a reason to run a test again.
- With `--all` or names given by hand, skip only what passed on exactly the same version.
- Write to a temporary file, then rename it, since several runs may write at once. Keep the newest 50.

**Test it:** a relevant change runs the test again, an unrelated one doesn't, a generated file
that changed alone doesn't, and two small changes in a row are compared with the version that really ran.

### Part 4: the queue

A folder shared by all worktrees holds one lock file per place, two by default. To take a place, create
the file in one atomic step with your process number in it. If it exists, check whether that process is
alive: if it isn't, the place is free. Otherwise wait half a second and try again, and say once that you
are waiting. Set an environment variable for the processes you start, so that a test run which starts a
build doesn't wait for its own place. Put builds and slow tests of all worktrees behind it.

To let short jobs go first, each waiting job also writes a file with its process number, the time it
arrived and its expected time (from the last runs of the same tests, or their number when there are none).
When a place is free, only the first in line takes it: a job that has waited more than 10 minutes, then the
shortest one. Ignore the files of processes that are gone. When a job waits, print what holds the places
and since when.

When a job gets its place, also give its builds their share of the processors (`CARGO_BUILD_JOBS` or the
like, all of them divided by the places), unless it is already set. Commands that hide a build, such as
the one that generates a client, take a place too.

Then add `check`: one command that takes one place and runs the lint, the generated files and
`test:related` in order, stopping at the first that fails. Agents run it once after a batch of edits.

**Test it:** a short job passes a long one that arrived before it, a long one gets its turn after the
limit, and a job killed while it waits blocks nobody.

### Part 5: the full suite

`test:full` runs `test:related --all` on the main branch's latest commit, in a temporary worktree, at low
priority and with few workers. It uses no place in the queue, and a lock file allows one at a time. It
writes the commit, date, result and failed tests to a file that `--status` prints. `--due` does nothing
if the last run is less than a day old. `test:related` reads the same file, and prints one line when the
last run failed or is more than two days old.

### Check the result

Do each of these and look at what runs:

1. Change one feature's page: its tests and the page guards, nothing else.
2. Run the same command again: nothing.
3. Change a corner value: at most the test that measures corners.
4. Break a test on purpose, run, repair it, run: the second run starts with that test only.
5. Add a file in a folder that the picker doesn't know: it is reported, and more runs, not less.
6. Stop a run halfway: no server, database, folder or place in the queue is left.
7. Make the servers fail to start: the command exits with an error, and nothing is recorded as passed.
8. Add a shared module with its declaration line, used by one feature: that feature's tests, not all.
9. Generate the API client again after a change of one route: the tests of that route's feature, and those
   that passed before stay skipped.
10. Start a long run in both places, then a long and a short job: the short one goes first.
11. Read the output of one run: each package is compiled once, and the last line splits the time.
12. Build the program, then the tests, then the program again: the last one compiles nothing. Count the
    compiler's runs in the detailed output (`cargo build -v`): the short one names a package only once.
13. Add a migration, or another file read when the program runs: nothing is compiled, and a worktree that
    runs a shared build reads its own files.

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
| `check` | Lint, generated files and `test:related`, in one turn of the queue |
| `test:full` | Everything, on the main branch, in the background (`--due`, `--status`) |
| `clean` | Deletes what can be rebuilt (`--check` only shows sizes) |

### Updating an existing setup

For the agent asked to bring a project in line with this file. Do it in a worktree of its own, since it
changes shared scripts, and tell the other sessions.

1. **Compare.** Read the scripts, not only the documents, and list which rules of this file they lack.
2. **Measure.** From the logs of recent runs, split the time of each into waiting, compiling and testing.
   Run `test:related --list` in each worktree and replay the picker on the last 100 commits: note how
   often everything runs, and because of which file. Note the load and the swap.
3. **Check the safety net first.** If the last full run failed or is too old, repair that before making
   the choice narrower.
4. **Fix by gain,** each in its own commit with its tests. The usual order: files that change in most
   branches and run everything; generated files that cancel the memory; repeated compilation (other options
   for the same libraries, files that a build needn't carry); the order of the queue and the share of each
   build; features whose main page asks for too many tests.
5. **Update what contradicts it.** Tests of the picker may assert the old behavior (such as "the module
   list runs everything"): change them on purpose, and say so in the commit.
6. **Measure again** with the same commits, report before and after, and run the full suite once. Undo
   what brought nothing.

### It works when

- A change to one feature runs a small part of the suite.
- Running the same command twice runs nothing the second time.
- After one failure, the next run starts with the failed tests only.
- Everything runs for fewer than about one commit in ten.
- A run spends more time testing than waiting and compiling, except after a large change.
- A new worktree is ready to test without recompiling what others already compiled.
- The full suite rarely finds what the related tests missed. When it does, add the missing mapping to
  the picker in the same commit as the fix.

## Rules for agents

Copy this into `CLAUDE.md` or `AGENTS.md`, with the project's own commands.

```markdown
## Development workflow
- **Always show progress. This is mandatory in every task, whatever its size or length.** Write a
  `**PROGRESS n%**` line in every message until the task is done, from the first one: while reading
  and writing code too, not only during builds and tests. For a task with several steps, write the
  `**OVERALL n%**` line when it starts as well. The formats are below.
- Never go more than about 30 seconds without a message. Run any command that may take longer in the
  background, wait for it 30 seconds at a time, and report in between.
- Work in your own worktree and branch, not in the main checkout. Exception: a quick change of looks
  or words (corners, colors, a label) goes straight in the main checkout with lint, types and a look
  in the app, without slow tests; commit only your own files. Before editing a shared file,
  check that no other worktree has changes in it, and agree with the session that does.
- Before a commit, run lint, types and `test:related`. It chooses the tests from what the branch
  changes and skips those that already passed. Don't run the full suite, and don't wait for it.
- While coding, run only the test of the thing you change, by name. Run `test:related` once, when the
  work is ready to commit, not after each edit.
- Finish a batch of edits, then run the checks once with the one command that does them all in order
  (lint, generated files, related tests), not one after each edit.
- Read `test:related --list` before running it. If a small change asks for everything, or for the tests
  of other features, find the file that asks for it and report it, or fix the picker as a task of its
  own. Don't leave out tests by hand to go faster.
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
```
