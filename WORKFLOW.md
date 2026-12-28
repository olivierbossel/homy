# A fast and safe development workflow

For projects where several people or AI agents work at the same time on one machine, each in its own
git worktree. It applies to any stack. To adopt it, follow [Adopting it](#adopting-it) and paste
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
  main checkout.
- Commit in the worktree, rebase on the main branch, run the related tests, then fast-forward the
  main branch (`git merge --ff-only`). Remove the worktree and its branch.
- Each test run gets **its own ports, database and data folder**. Ask the system for free ports
  instead of fixing them, name the database after the process, and delete both at the end.
- Before editing a shared file (build scripts, lockfiles, agent instructions), check whether another
  worktree has changes in it (`git -C <worktree> status`) and agree on who edits what.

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

## Adopting it

Do it in this order. Each step is useful alone.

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
- Work in your own worktree and branch, never in the main checkout. Before editing a shared file,
  check that no other worktree has changes in it, and agree with the session that does.
- Before a commit, run lint, types and `test:related`. It chooses the tests from what the branch
  changes and skips those that already passed. Don't run the full suite, and don't wait for it.
- Add a test by hand when your change reaches something that `test:related --list` doesn't show.
- After a rebase, run `test:related` again: it runs only what the new changes touch.
- After a merge, start `test:full --due` in the background and continue. If the last one failed
  (`test:full --status`), fix it before the next feature.
- Start builds and tests through the project's commands: they share builds between worktrees and
  limit how many run at once. If one waits for its turn, let it wait.
- Never make a test pass by raising its timeout, retrying it or skipping it. Find the cause.
- When a check is slow, find out why and fix that. Don't skip it.
- Once merged, remove your worktree and its branch.
- Report what ran, what was skipped and why.
```
