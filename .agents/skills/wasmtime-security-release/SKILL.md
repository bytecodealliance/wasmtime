---
name: wasmtime-security-release
description: >
  Stage and ship a Wasmtime security release: collect the fix PRs from the
  GHSA private forks, squash and apply them onto per-release `fixes-<date>-N`
  branches, test them like CI does, track progress in a meta advisory's
  description table, then on release day prepare the public PRs, the
  announcement mail and the RustSec entries, and clean up. Use when a
  maintainer is preparing a security release or hands over a list of
  advisories to stage.
---

# Wasmtime security release

This skill helps the maintainer running a security release (the *operator*)
with the mechanical parts of `docs/security-vulnerability-runbook.md`. Read
that runbook on `origin/main` first; this skill follows its steps.

Below, `<date>` is the release's date tag (e.g. `4-dec-26`), `N` is a
supported release major version (e.g. `36`), `<meta>` is the meta advisory's
GHSA id, and `<tmp>` is the scratch directory (see "Release parameters").

## Release parameters

Per-release values live in `<tmp>/release-params.md`, where `<tmp>` is
`.claude/tmp/security-release-<date>/` in the worktree the session started in
(make sure `.claude/tmp/` is git-ignored, e.g. in the file
`git rev-parse --git-path info/exclude` names, which all worktrees share). At the
start of a session, find the newest such file. If there's none, or its release
date has passed, ask the operator for the values and write a new one:

- release date (`YYYY-MM-DD`) and date tag (e.g. `4-dec-26`)
- supported release branches, N (see `docs/stability-release.md`)
- the meta advisory's GHSA id, used only to track the release
- the operator's personal fork remote of `bytecodealliance/wasmtime` (the
  *maintainer remote*), used on release day
- the link to the operator's "Upcoming Security Release" announcement thread
- the path to their clone of `rustsec/advisory-db`, and the name of their fork
  remote in it

Some of these may already be in the operator's own agent instructions (e.g.
their `~/.claude/CLAUDE.md` or a personal `CLAUDE.local.md`). Use those when
present, and confirm them with the operator.

## Ground rules

- Everything is embargoed until release day. Before then, the only remote you
  push to is the meta remote (`ghsa-meta-<date>`), and you push only
  `fixes-<date>-N` branches, always with an explicit refspec. On release day
  (Phase 5) you may also push to the operator's maintainer remote: the fixes
  branches, plus rebases and trivial CI fixes on `main` PR branches the
  operator has pushed. Never push
  to `origin`, the per-advisory forks, or anywhere else. Never force-push
  without the operator's OK. The one standing exception is moving and
  amending the release-notes commit (see Phase 3); say so when you push it.
- Your only GitHub writes are editing the meta advisory's description (a
  private draft used as a tracker) and, when the operator asks, cancelling CI
  runs. Per the project's `AGENTS.md` and the [Bytecode Alliance AI Tool Use
  Policy](https://github.com/bytecodealliance/governance/blob/main/AI_TOOL_POLICY.md),
  never open, edit, comment on, review, merge or close PRs or issues. Don't
  publish or close any advisory, and don't edit any but the meta one. Write
  body files and print the
  `gh` commands for the operator instead.
- This skill authorizes creating commits (squashes, cherry-picks, conflict
  resolutions, release notes). Keep the original authors. Never list an AI
  tool as an author or co-author. If a fix commit's message already names an
  AI tool in a `Co-authored-by` or similar trailer, stop and ask the operator:
  the commit's author has to fix it, since it can't land with that trailer.
- Follow the operator's own instructions for their environment: where
  worktrees go, how git and ssh authenticate (e.g. a hardware key that needs a
  touch), commit signing, and tests known to fail on their machine. If an
  operation hangs or fails on authentication, stop and ask; don't retry in a
  loop.
- Batch fetches and pushes to as few `git` invocations as possible.
- Pause and ask the operator when a conflict isn't trivial, tests fail beyond
  the baseline, an advisory or PR doesn't look as expected, or anything here
  is ambiguous.

## Phase 1: setup (once per release)

1. `git fetch origin` with the `release-N.0.0` branch for each supported N.
2. Find the meta advisory's fork with
   `gh api repos/bytecodealliance/wasmtime/security-advisories/<meta> --jq .private_fork.full_name`
   and add it as `ghsa-meta-<date>` if missing (`git remote get-url` first; if
   the name exists with a different URL, stop and ask):
   `git remote add ghsa-meta-<date> git@github.com:<meta fork>.git`.
3. For each N, create branch `fixes-<date>-N` from `origin/release-N.0.0` in
   its own worktree, using the operator's worktree layout (ask if unknown).
   Leave the session's own worktree on its branch. If the branch already
   exists locally or on the meta remote, reuse it (resuming), don't recreate
   it. Run `git submodule update --init --recursive` in each worktree.
4. Push: `git push ghsa-meta-<date> fixes-<date>-N:fixes-<date>-N` for each N.
5. Baseline: run `ci-test.sh` and the extra coverage runs (see "Testing") on
   each fresh fixes branch, in the background, one branch at a time. Record
   which tests and checks fail before any patches, in `<tmp>/baseline-N.txt`.
   Later failures that also appear here aren't caused by the patches. This
   also warms the build cache.

## Phase 2: add advisories to the table

This phase may run several times. The operator can start staging with a
single advisory and add more as their fixes become ready. Each time, they give
one or more advisories to add. For each new one, fetch:

```
gh api repos/bytecodealliance/wasmtime/security-advisories/<GHSA> \
  --jq '{ghsa_id, summary, severity, state, fork: .private_fork.full_name, vulnerabilities}'
```

Flag any advisory that isn't in `draft`/`triage` state or has no private fork,
and any that's already in the table. Then append a row for each new advisory
to the meta description table (format below), with every release cell set to
`?`, and push it. Existing rows keep their place and their cells. Rows stay in
the order they were added, which is also the processing order.

## Phase 3: process each advisory, in order

Process the rows that still have `?` cells, including ones Phase 2 just
added. Skip rows that are already finished unless the operator asks.

1. **Metadata.** Use the advisory fetched above. List its fork's PRs:
   ```
   gh api "repos/<fork>/pulls?state=open" \
     --jq '.[] | [.number, .base.ref, .head.ref, .head.sha, .commits, .title] | @tsv'
   ```
   Use `base.ref` to tell which branch a PR targets. PR titles label the
   release inconsistently (`[release-51]`, `[51.0.x]`), so don't rely on them.
   Ignore PRs against `main` until Phase 5. Stop and ask if two open PRs
   target the same supported branch, or if a PR targets a release that isn't
   supported.
2. **Remote.** Name it `ghsa-<first four chars>`, e.g. `ghsa-gwgc`, with URL
   `git@github.com:<fork>.git`. If that name exists:
   - Same repo (compare URLs without the `.git` suffix): reuse it.
   - Different repo: use `ghsa-<first two segments>`, e.g. `ghsa-gwgc-gc57`.
   Run `git fetch <remote>`. Check that each PR's `head.sha` is what was
   fetched. A fork's branch can move past its PR's head when the author
   amends without updating the PR; if so, ask which one to use.
3. **For each supported N with a PR:**
   1. *Squash* onto `origin/release-N.0.0`:
      - If the PR is a single commit whose parent is the tip of
        `origin/release-N.0.0` and whose message contains the full GHSA id,
        use that commit as is.
      - Otherwise build the commit without touching any worktree:
        `git merge-tree --write-tree origin/release-N.0.0 <head.sha>` gives the
        tree. A conflict here means the PR is stale against its own base
        branch: stop and ask. Then run
        `git commit-tree <tree> -p origin/release-N.0.0 -F <msgfile>` with
        `GIT_AUTHOR_NAME`, `GIT_AUTHOR_EMAIL` and `GIT_AUTHOR_DATE` taken from
        the PR's commits. If the PR has several distinct human authors, add
        `Co-authored-by:` lines for the others.
      - Message: for one commit, keep its message. For several, use the PR
        title as the subject and the original commit messages as the body.
        Make sure the full `GHSA-xxxx-xxxx-xxxx` appears on its own line at
        the end.
      - Save it as local branch `squash-<date>/ghsa-xxxx-N`. Don't push it.
   2. *Apply* it to `fixes-<date>-N` with `git cherry-pick` in that branch's
      worktree.
      - Conflicts caused only by rustfmt laying out code differently on the
        two sides, such as a `use` list reflowed after an import was added or
        removed, or a call or signature rewrapped: trivial. Combine both
        sides' content, then run `cargo fmt` to choose the layout.
      - `RELEASES.md` entries added next to each other: trivial. Keep both.
      - `Cargo.lock` conflicts are trivial when the fix's own `Cargo.lock`
        change (`git show <squash> -- Cargo.lock`) adds or bumps no external
        package version. Take the fixes-branch side
        (`git checkout --ours Cargo.lock`), then regenerate with
        `cargo metadata --format-version 1 >/dev/null`. If cargo errors, or
        the fix does change an external package's version, treat it as a
        nontrivial conflict. Note the regeneration in Notes.
      - Two sides each adding new, whole test functions (or test file
        entries) at the same spot, with no changes to existing lines: trivial.
        Keep both sides, ours first. Note it in Notes.
      - Generated test expectations (see "Blessing test expectations"):
        trivial. Take either side, then regenerate in the fixes worktree with
        that file's bless command (same toolchain as `ci-test.sh`). Check
        that only the conflicted files changed, and `git add` them. If the
        bless run fails, treat it as nontrivial. Note the regeneration in
        Notes.
      - Anything else touching logic or tests: stop. Show the conflict, propose
        a resolution, and wait for the operator. When a conflict was resolved,
        record what was done in the Notes section of the description.
   3. If there's no PR for N, the cell becomes `n/a`. Cross-check against
      `vulnerabilities[].vulnerable_version_range`. If the range says N is
      affected but there's no PR, flag it before writing `n/a`.
4. **Release notes.** Bring each changed fixes branch's release-notes commit
   up to date (see "Release notes commit"). The new fix lands after that
   commit, so first rebase to move the notes commit back to the end, then
   amend it with the new entry. Do this before testing, so the tested tip is
   the one that gets pushed.
5. **Test** each fixes branch that changed (see "Testing"). Run in the
   background and wait for the notification, one branch at a time. A failure
   that isn't in that branch's baseline counts as a nontrivial problem: stop
   and work it out with the operator.
6. **Record and push.** Push the changed fixes branches to the meta remote
   first, so the commit links work. Then set each cell (format below), rewrite
   the meta description and push it. If the operator chooses to defer a fix,
   mark that cell `❌`, leave
   the branch without the commit (`git cherry-pick --abort` or
   `git reset --hard` to the previous fixes tip, after confirming with the
   operator), and continue.

Before the fixes branches are pushed, amending them (fixups, rebuilds) is
fine. Once pushed, only rewrite them with the operator's OK to force-push, and
then regenerate the table and the PR bodies (Phase 4) so every hash is still
valid. The release-notes commit is the one standing exception: moving it to
the end and amending it never changes any fix commit's hash, so it doesn't
need a separate OK. It does need a force-push if it was already pushed; say
so when pushing.

A backport the operator asks for to fix CI on a release branch (not a
security fix) is authored by the operator and has no release-notes entry. Add
it at the end of the branch, after the release-notes commit. It ends up before
the notes commit the next time that commit is moved to the end.

## Release notes commit

Each fixes branch has exactly one commit with the subject
`Release notes for <next version>`, which changes only `RELEASES.md`. It
comes after every fix commit; only CI backports may follow it. It's
authored by the operator (their git identity and usual signing) with no
trailers. The fix commits stay credited to their PR authors.

- **Next version:** the patch bump of the release's workspace version (e.g.
  `36.0.23` → `36.0.24`). Cross-check it against the advisories'
  `vulnerabilities[].patched_versions`. They must agree.
- **Section:** if `RELEASES.md` already starts with `## <next version>` (an
  unreleased backport already queued a section), add to that section and keep
  its non-security entries after the security ones. Otherwise insert a new
  section at the top, followed by the usual 80-dash separator. The date line
  is `Released <release date>.`. For an existing section, replace its date
  line the same way.
- **Entries:** one per fix commit on the branch, in branch order, under
  `### Fixed`. Find each commit's advisory by looking for any tracked GHSA id
  anywhere in the message (some as-is PR commits only mention it in a URL).
  State only the thing that was fixed, with no "has been fixed" or similar
  suffix. Use the advisory summary with its trailing period dropped, wrapped
  at 80 columns, then the link:
  ```
  * <advisory summary>
    [GHSA-xxxx-xxxx-xxxx](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-xxxx-xxxx-xxxx)
  ```
- **Check:** the number of GHSA entries in the section equals the number of
  fix commits (commits mentioning a tracked GHSA id) between
  `origin/release-N.0.0` and the branch tip.
- **Keeping it last:** whenever a fix is added or amended, use an interactive
  rebase with a scripted `GIT_SEQUENCE_EDITOR` to move the notes commit back
  to the end. Then regenerate the section and `git commit --amend --no-edit`.
  If nothing changed, leave the commit as it is.
- **Title changes:** advisory titles can change up to release day. Whenever
  you re-fetch advisories, regenerate the sections and amend if any summary
  changed.

## Meta advisory description

Rewrite only the region between the markers. Keep anything else the operator
has written. Fetch the current description fresh each time and don't cache it.

```
<!-- fixes-table:start -->
| Advisory | Title | Severity | 36 | 48 | 50 | 51 |
|---|---|---|---|---|---|---|
| [GHSA-gwgc](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-gwgc-gc57-mv5f) | wasmtime-wasi-http: Guest setting man... | low | ✅ [1a2b3c4d5e](https://github.com/<meta fork>/commit/<full sha>) | ✅ ... | ? | n/a |

Notes:
- GHSA-gwgc / 36: resolved `use` reflow conflict in types.rs.
<!-- fixes-table:end -->
```

- **Advisory column.** `GHSA-` plus the first four characters, linked to the
  advisory. If two advisories in the release share a prefix, use more segments
  for both.
- **Title column.** The advisory `summary`. If it's longer than 40 characters,
  cut it to 37 and add `...`. Escape any `|`.
- **Severity column.** The advisory `severity` field, or `unset`.
- **Release cells:**
  - `?`: not processed yet.
  - `✅ [<short sha>](<commit url>)`: applied and tested. The sha is the
    commit on `fixes-<date>-N` (`git rev-parse --short=10`), linked to
    `https://github.com/<meta fork>/commit/<full sha>`. Only link commits that
    have been pushed to the meta remote.
  - `❌`: needs the operator to fix later. Add a Notes line saying why.
  - `n/a`: no patch for that release.

Push the description with:

```
jq -n --rawfile d <tmp>/desc.md '{description: $d}' \
  | gh api -X PATCH repos/bytecodealliance/wasmtime/security-advisories/<meta> --input -
```

## Testing

`ci-test.sh <worktree> [run-tests.py args]` (next to this file) copies what CI
does for the `test` and `rustfmt` jobs on that branch:

- It picks the toolchain the way `.github/actions/install-rust` does: MSRV
  from `Cargo.toml` plus `msrv_range`. Older branches need older compilers to
  build warning-free.
- It uses the same warning setting as CI: `RUSTFLAGS=-D warnings` or
  `CARGO_BUILD_WARNINGS=deny`, depending on the branch.
- It sets `WIT_REQUIRE_SEMICOLONS`, `debug=0`, and the macOS env from
  `ci/build-test-matrix.js`.
- It runs `cargo fmt --check` and then `python3 ci/run-tests.py --locked`,
  even if formatting fails, and reports both.

Always pass `--no-fail-fast` (so one failing crate doesn't hide the rest) and
run with stdin from `/dev/null`:
`ci-test.sh <worktree> --no-fail-fast </dev/null > <tmp>/test-<ghsa>-N.log 2>&1`.

Extra coverage, with the same toolchain and warning settings as `ci-test.sh`:

- On any branch whose `ci/run-tests.py` excludes `wasmtime-fuzzing`, always
  run the `cargo test` command from that branch's "Test wasmtime-fuzzing" CI
  job (e.g. `cargo test -p wasmtime-fuzzing -p wasm-spec-interpreter`),
  whatever files the patches touch. Its smoke tests compile fuzzer-generated
  configs (e.g. Pulley with signals-based traps), so codegen changes can break
  them without touching `crates/fuzzing`. Its `build.rs` only reruns when
  known files change, so after adding `.wast` files delete
  `target/debug/build/wasmtime-fuzzing-*` to avoid stale generated tests.
- Always run CI's "Check *" jobs: read the `micro_checks` job's matrix from
  that branch's own `.github/workflows/main.yml` (the list differs per
  branch) and run `cargo check <line>` for each line of every `checks:` entry.
  This covers `--no-default-features` and other feature combinations that
  `ci/run-tests.py` never builds, e.g. code only used under a cfg'd-out
  feature becoming dead and failing `-D warnings`. It only checks, so it takes
  minutes.
- Always run CI's clippy job: copy the `cargo clippy ...` command from the
  `clippy` job in that branch's `.github/workflows/main.yml`, with
  `rustup component add clippy`. Clippy enforces lints rustc doesn't, such as
  `allow_attributes_without_reason`: every `allow(...)` a fix or amendment
  adds needs a `reason = "..."`.
- If a patch touches another crate that `ci/run-tests.py` excludes (e.g.
  `wasmtime-wasi-tls`, `wasmtime-wasi-nn`), also run that crate's dedicated CI
  job from `.github/workflows/main.yml`.
- If a patch touches `crates/c-api`, also run the `test_capi` steps.

### Blessing test expectations

Some tests compare output with checked-in expectation files and rewrite those
files when run with a `*_TEST_BLESS` variable set. Regenerating them is a
trivial fix (Phase 3 and Phase 5). These exist today. Before relying on one,
check that it's still in the test source on that branch, and look for new
ones with `git grep -n '_TEST_BLESS'`:

| Files | Bless command |
|---|---|
| `tests/disas/**` (Wasm to CLIF/assembly) | `WASMTIME_TEST_BLESS=1 cargo test --test disas -- <filter>` |
| `cranelift/filetests/filetests/**/*.clif` (Cranelift filetests) | `CRANELIFT_TEST_BLESS=1 cargo test -p cranelift-tools --test filetests` |
| `crates/component-macro/tests/expanded/*.rs` (expanded `bindgen!` output) | `BINDGEN_TEST_BLESS=1 cargo test -p wasmtime-internal-component-macro --test expanded` |

The disas harness takes a substring filter. The other two rewrite every file
whose output changed, so check afterwards that only the files you expected
changed. Some `.clif` and `.wat` files are themselves generated by a script
next to them (e.g. `make-load-store-tests.sh`). If one of those conflicts,
rerun the script rather than editing its output.

Tests the operator's environment can't run (e.g. ones that need network access
their machine doesn't allow) count as baseline. Get the list from the
operator's own instructions or ask, and don't report those failures again.

Disk is limited: each worktree's `target/` is large. Check `df -h` before the
baseline runs, and tell the operator if free space looks too small for every
branch.

## Finishing staging

When every row is filled in, summarize for the operator:

- per-branch commit lists: `git log --oneline origin/release-N.0.0..fixes-<date>-N`
- every `❌` and `n/a`
- every hand-resolved conflict

Each branch's release-notes commit should come after every fix, with one
entry per fix and the release date filled in. Remind them that the version bump PRs are a
release-day step.

## Phase 4: rollup PRs on the meta fork

These give reviewers one PR per release branch to look at before release day.
The operator opens and edits them; you write the bodies and print commands.

One PR per supported N, on the meta fork:

- base: `release-N.0.0`
- head: `fixes-<date>-N`
- title: `[release-N] Rollup of all fixes to be released on <date>`

Body: the meta table cut down to one release. Columns
`| Advisory | Title | Severity | Commit |`, where Commit is that release's cell
(the linked `✅` hash). Drop rows whose cell is `n/a`. Leave out the Notes.
Wrap it in the same `<!-- fixes-table:start -->`/`<!-- fixes-table:end -->`
markers. The row count must equal the number of fix commits (commits that
mention a tracked GHSA id). Write each body to `<tmp>/pr-body-N.md`.

Before printing commands, list existing PRs
(`gh api "repos/<meta fork>/pulls?state=all"`) and match each N by `base.ref`
and `head.ref`. For a missing PR, print:

```
gh pr create -R <meta fork> \
  --base release-N.0.0 --head fixes-<date>-N \
  --title "[release-N] Rollup of all fixes to be released on <date>" \
  --body-file <abs path>/pr-body-N.md
```

For an existing PR, print
`gh pr edit <num> -R <meta fork> --body-file <abs path>/pr-body-N.md`.
Whenever the table's SHAs change later, regenerate the bodies and print the
`gh pr edit` commands again.

## Phase 5: release day (embargo lifted)

Follows runbook steps 10–11. The fixes may now go public, but only through the
operator's maintainer remote. Never push to `origin`.

1. **Check the version bump PRs (runbook step 10).** The operator triggers the
   `release-process.yml` workflow. Verify with
   `gh pr list -R bytecodealliance/wasmtime --state open`: one open PR per
   supported N, base `release-N.0.0`, head `ci/bump-to-<next version>`, title
   `Release Wasmtime <next version>`, where the next version matches the
   release-notes commit. Report anything missing, extra, or not mergeable.
   Check CI only if the operator asks.
2. **Re-check the advisories.** Re-fetch every advisory. If a title changed,
   regenerate the release notes (see "Release notes commit") before pushing.
3. **Re-check the fixes branches.** Fetch `origin` and the meta remote. Each
   local `fixes-<date>-N` must equal the meta remote's. Report any commits
   that landed on `release-N.0.0` since the branch was based (e.g. flaky-test
   backports), and confirm with `git merge-tree --write-tree` that the branch
   still merges cleanly onto the current release tip. Don't rebase unless it
   conflicts.
4. **Push to the maintainer remote (runbook step 11).** In one batch with
   explicit refspecs:
   `git push <maintainer remote> fixes-<date>-N:fixes-<date>-N` for each N.
   Afterwards, check each with `git ls-remote`.
5. **Public PR bodies.** Start from the Phase 4 body for each N, and rewrite
   commit links from the meta fork to
   `https://github.com/bytecodealliance/wasmtime/commit/<full sha>`. The
   private fork gets deleted in step 13, and the public URL resolves for any
   commit in the fork network and keeps working after merge. Spot-check one
   with `gh api repos/bytecodealliance/wasmtime/commits/<sha>`. Write each
   body to `<tmp>/public-pr-body-N.md`.
6. **Print the release-branch PR commands for the operator:**
   ```
   gh pr create -R bytecodealliance/wasmtime --base release-N.0.0 \
     --head <maintainer remote owner>:fixes-<date>-N \
     --title "[release-N] Security fixes for release on <date>" \
     --body-file <abs path>/public-pr-body-N.md
   ```
   After they run, verify each PR's base, head SHA (= local tip), title and
   body. Every later push restarts CI; if the operator asks, cancel the runs a
   push started with `gh api -X POST repos/bytecodealliance/wasmtime/actions/runs/<id>/cancel`
   (find them by `head_sha`).
7. **`main` PRs.** Each advisory fork usually has its own PR against `main`.
   List them (`base.ref == "main"`, any state) for every tracked advisory, and
   note which advisories have none. For each one:
   - Branch `<date>-main-ghsa-<4 chars>` at the PR's head (or the fork
     branch's newer tip, if the operator chooses it).
   - Check `git merge-tree --write-tree origin/main <head>`. On a conflict,
     rebase onto `origin/main` in a separate worktree, resolving with the same
     rules as Phase 3 (generated test expectations get re-blessed against
     current `main`).
   - Simulate merging all of them one after another onto `origin/main`: the
     merge queue lands them in sequence, so two PRs that each merge cleanly
     alone can still conflict. Report each conflicting pair to the operator
     before anything is pushed. If they want runbook step 9's full local test
     of `main`, run `ci-test.sh` in a scratch worktree of that sequential
     merge.
   - Body: the fork PR's description unchanged, plus a final line
     `Fixes https://github.com/bytecodealliance/wasmtime/security/advisories/<GHSA>`
     if it doesn't already link the advisory. Write it to
     `<tmp>/main-prs/body-<4 chars>.md`.
   - Title: the fork PR's title, without a leading `[main]`. In the advisory
     forks, `[main]` helps tell a PR apart from the release-branch ones.
     Upstream, a PR targets `main` by default, and only release-branch PRs
     are labelled (`[release-N]`).
   - Print one batched push to the maintainer remote, with explicit
     refspecs, and one `gh pr create` per PR against `main`, for the operator
     to run. Then verify each PR and append one line per PR,
     `<prefix><TAB><PR number>`, to `<tmp>/main-prs/pr-numbers.tsv`. The
     prefix is the same one the table uses (e.g. `gwgc`, or `gwgc-gc57` on a
     collision), or the full GHSA id.
   - For each conflicting pair, once both PRs exist, rebase the
     higher-numbered one onto the other (force-push with the operator's OK)
     and print a `gh pr edit` that starts its description with
     `Based on #<other>`. The operator keeps it as a draft until the base
     lands. Then rebase it onto `main` without the base's commit, and print
     a `gh pr edit` that drops the `Based on` line.
   - CI on `main` can fail where the private forks never ran CI. If the fix
     falls under one of Phase 3's trivial conflict rules (rustfmt layout,
     `RELEASES.md`, `Cargo.lock` regeneration, keeping both sides' new tests,
     or re-blessing generated test expectations), apply it as a new
     operator-authored commit on the PR branch, without amending the original
     commits. Run it against `origin/main` merged with the branch, since
     that's what CI tests, and name the commit for what it does (e.g.
     "Update disas test expectations"). Anything else, such as a warning in
     a feature combination, is nontrivial: show the operator the failure and
     wait. Before pushing to a PR branch, check that nobody else (e.g. the PR
     author) pushed to it first.
8. **Hand-off.** Remaining steps belong to the operator: merge the fix PRs once
   CI is green (step 11), then merge the version bump PRs (step 12), publish
   the advisories (step 13), send the announcement mail (step 14), and file
   the RustSec PR. Phase 6 drafts the mail and the RustSec PR for them. Watch
   CI: flaky tests fixed on `main` may need cherry-picking to release branches
   as separate public PRs.

## Phase 6: announcement mail and RustSec entries

Both are drafts. Never send mail, never push to the RustSec repo, and never
open the RustSec PR. Both may be prepared before the advisories are published,
but the operator only sends them after.

Both cover only the advisories this release fixes. If any row has a `❌`
cell, ask the operator whether that advisory ships in this release, and leave
it out of the mail and the RustSec entries if not.

Re-fetch every advisory in the release first. Titles and severities change up
to the last minute. Save one line per advisory, in table order, to
`<tmp>/rustsec/adv-full.jsonl`:

```
gh api repos/bytecodealliance/wasmtime/security-advisories/<GHSA> | jq -c '{ghsa_id, summary,
  severity, state, cve_id, cvss3: .cvss_severities.cvss_v3.vector_string,
  cvss4: .cvss_severities.cvss_v4.vector_string, vulns: [.vulnerabilities[] |
  {pkg: .package.name, eco: .package.ecosystem, range: .vulnerable_version_range,
  patched: .patched_versions}]}'
```

### Announcement mail (runbook step 14)

A reply in the operator's "Upcoming Security Release for Wasmtime on
<YYYY-MM-DD>" thread on the
[sec-announce](https://groups.google.com/a/bytecodealliance.org/g/sec-announce)
Google Group. Fetch the raw thread HTML with `curl` and strip the tags:
WebFetch only paraphrases group posts. Model the reply on the previous
release's "Security releases available" post in that group, which has this
shape:

```
[Update <YYYY-MM-DD>] Security releases available

Wasmtime versions <v1>, <v2>, ..., and <vN> are now available on crates.io.
Additionally, binary releases are available on Github for the Wasmtime C-API
shared library and CLI at https://github.com/bytecodealliance/wasmtime/releases.

This release fixes the following security issues rated CRITICAL:

* <advisory summary, with a trailing period>
  https://github.com/bytecodealliance/wasmtime/security/advisories/<GHSA>
...
```

- Versions: the release-notes versions, which must match the advisories'
  `patched_versions`.
- One section per severity, highest first: CRITICAL, HIGH, MODERATE
  (GitHub's `medium`), LOW. Leave out empty sections. Within a section keep
  the table order. Every advisory in the release appears exactly once.
- If the highest severity is above what the "Upcoming" mail said, the section
  header explains it ("which were discovered after the original mail was sent
  indicating that the highest severity issue was ...").
- Write `<tmp>/email/release-email.txt` and an HTML copy
  `<tmp>/email/release-email.html` with real links, for pasting into the
  Groups editor. Give the operator absolute paths.

### RustSec advisory-db entries

**Check the format first.** `rustsec-entries.py` and `rustsec-pr-body.sh`
produce what rustsec/advisory-db accepted on 2026-12-04, when the 4-dec-26
release's entries merged as commit `082b4a100cf7077087002c142cb68df26fc6a4d1`.
Before running either script, `git fetch origin main` in the operator's clone
and compare against that commit:

- `git diff 082b4a100cf7 origin/main -- EXAMPLE_ADVISORY.md CONTRIBUTING.md .github/pull_request_template.md`
  shows any change to the advisory fields, file naming, or PR template.
- `git log 082b4a100cf7..origin/main -- 'crates/wasmtime*'` shows how later
  Wasmtime entries were written, and any fixes the RustSec maintainers made to
  them after they merged (e.g. adding `unaffected` ranges or dropping
  references). Fixes to the previous release's entries mean the scripts got
  something wrong.
- The last Wasmtime PR's description (`gh pr list -R rustsec/advisory-db
  --state merged --search 'wasmtime in:title'`) shows the PR format that was
  accepted.

If anything changed, update the scripts to the latest format before
generating anything, show the operator what changed and why, and put the
script changes in a Wasmtime PR (the operator opens it) so the skill keeps up.
Then replace the reference commit above with the new release's merge commit.

1. `git fetch origin main`. The working tree must be clean. Create
   `wasmtime_<YYYY>_<M>_<D>` (e.g. `wasmtime_2026_12_4`) from `origin/main`
   with `--no-track`.
2. Write `<tmp>/rustsec/release-prs.tsv` (`N<TAB>public release-N PR
   number`, the Phase 5 PRs) and make sure `<tmp>/main-prs/pr-numbers.tsv`
   exists. Then run
   `python3 -I <skill dir>/rustsec-entries.py <tmp> <tmp>/rustsec/out <YYYY-MM-DD>`.
   It replaces `<tmp>/rustsec/out/crates/` with one entry per advisory, in
   `crates/<package>/RUSTSEC-0000-0000.<i>.md`, numbered from 0 in table
   order (RustSec accepts any distinct suffixes). If an advisory needs a
   decision first, it writes nothing, says why, and exits 1.
   - `package`: the advisory's Wasmtime package (e.g. `wasmtime`,
     `wasmtime-wasi-http`). We don't file for `cranelift-codegen`: the script
     skips it and says so. If an advisory lists more than one other package,
     the script stops; ask the operator.
   - `url`: the public PR that landed the fix on `main`. If there's no `main`
     PR, use the PR that landed it on the newest patched release branch. Never
     the advisory itself.
   - `aliases`: the GHSA id, after the CVE id if the advisory has one.
     Wasmtime's advisories haven't had CVE ids at submission time so far.
   - `cvss`: the advisory's v4 vector if it has one, else v3.1, else the
     field is left out.
   - `patched`: one range per release line (`">= 36.0.24, < 37.0.0"`, ...,
     with the newest open-ended `">= 51.0.1"`).
   - `unaffected`: `["< <first vulnerable version>"]` when every vulnerable
     range has a lower bound, else `[]`. The RustSec maintainers have had to
     add these after the fact when they were left out.
   - Heading: the advisory summary. Body: the standard "This is an entry in
     the RustSec database for the Wasmtime security advisory located at ..."
     paragraph.
3. The script checks that, for every advisory, patched + unaffected marks
   exactly the advisory's vulnerable versions as vulnerable. Report everything
   it prints to the operator as problems to fix in the GitHub advisories
   before publishing (e.g. a range that overlaps patched lines, ecosystem
   "Other" instead of "Rust", or whitespace in the package name). The
   generated entries come from `patched_versions`, so they're correct either
   way.
4. Copy `out/crates/.` into the clone and `git add` only the new files.
   `rustsec-admin lint .` needs a working local crates.io index. If it can't
   load one, parse each file's TOML block with `tomllib` instead, and say so.
5. Stop at staged. The operator reviews, commits (subject like
   `advisories for wasmtime project releases on 4 dec 2026`) and pushes the
   branch to their fork.
6. **PR body.** After the branch is committed, run
   `<skill dir>/rustsec-pr-body.sh <rustsec clone> > <tmp>/rustsec/pr-body.md`.
   It fills in the repo's `.github/pull_request_template.md` (re-read the
   template first, and update the script if its sections changed):
   - **Affected crate(s):** one bullet per distinct `package` across the new
     entries.
   - **Links to upstream issue(s) or PR(s):** one bullet per entry, in file
     order:
     `- [GHSA-xxxx-xxxx-xxxx](<advisory url>) [wasmtime#NNNNN](<entry's url>)`.
   - **Severity:** sections `### CRITICAL`, `### HIGH`, `### MODERATE`
     (GitHub's `medium`) and `### LOW`, in that order, skipping empty ones.
     Each lists its advisories as `- [GHSA-...](<advisory url>)`, using the
     advisory's current severity, fetched when the script runs.
   - **Checklist:** all four boxes ticked: the `RUSTSEC-0000-0000` filenames,
     the `date` set to the disclosure date, the titles, and the operator is a
     Wasmtime maintainer.
   Check that the link count equals the number of new entries and that the
   severity sections hold every advisory exactly once.
7. **Print the PR command for the operator:**
   ```
   gh pr create -R rustsec/advisory-db --base main \
     --head <fork owner>:wasmtime_<YYYY>_<M>_<D> \
     --title "advisories for wasmtime project releases on <D> <mon> <YYYY>" \
     --body-file <abs path>/rustsec/pr-body.md
   ```
   Give it only after the advisories are published. Before that, the advisory
   links in the body 404 for everyone else.

## Phase 7: cleanup (after the public PRs land)

Everything here deletes things, and most of it can't be undone. Check first,
list what will go, and get the operator's OK before deleting. Keep `<tmp>`
until the announcement mail is sent and the RustSec PR is open: it holds their
drafts.

1. **Confirm the release branches have everything.** The public PRs are
   squash-merged, so `git merge-base --is-ancestor` will say the fixes
   branches aren't merged. Instead, for each N, compare the PR's
   `merge_commit_sha` tree with the `fixes-<date>-N` tree. Any difference
   must be explained by commits that landed on `release-N.0.0` separately
   (e.g. flaky-test backports): diff the trees and say what accounts for it.
2. **Local cleanup**, once confirmed. Check that no worktree has uncommitted
   changes or processes using it, then:
   - `git worktree remove --force` each fixes and `main` worktree this skill
     made (this also frees the large `target/` dirs; report the size)
   - `git branch -D` the `fixes-<date>-N`, `squash-<date>/*` and
     `<date>-main-ghsa-*` branches whose PRs merged, reporting each last SHA
   - `git remote remove` for the meta remote and each released advisory's
     `ghsa-*` remote
   Leave other worktrees, branches and remotes alone (including those of
   deferred advisories) unless the operator says otherwise.
3. **Maintainer remote.** Print
   `git push <maintainer remote> --delete <branches>` for the operator. GitHub
   may already have deleted some after merge; check with `git ls-remote`
   first, because one missing ref fails the whole push.
4. **Private forks (runbook step 13).** Only for the advisories this release
   fixed; a deferred advisory keeps its fork. Before any fork is deleted,
   check that nothing in it would be lost:
   - Every release-branch PR in the fork is covered by the landed public PR
     for that branch.
   - Every `main` PR in the fork has a matching public `main` PR. Compare the
     files and add/delete counts of the two PRs. A public PR that only adds
     things (re-blessed files, clippy fixes, rebases) is fine. If the fork has
     content the public PR lacks, save the fork PR's diff to `<tmp>`, show the
     operator the commit links on both sides, and keep that fork until they
     decide.
   - Just before deleting, re-check that no fork PR head moved since you
     checked.
   The agent can't delete the forks: the bytecodealliance org forbids members
   from deleting repositories through the API (`403 Organization members
   cannot delete repositories`), even with the `delete_repo` scope and admin
   rights on the fork. Don't request that scope. Give the operator the
   advisory page links, where each draft has a "Delete private fork" button,
   and then confirm each fork returns 404 and each advisory shows no
   `private_fork`. Also report each advisory's `state`. The operator
   publishes from the same page.
5. **Meta advisory.** It's only a tracker, and its fork goes the same way.
   Remind the operator to close it from its advisory page. It must never be
   published.
6. **Scratch dir.** Once the advisories are published, the mail is sent and
   the RustSec PR is open, and the operator agrees, delete `<tmp>`.
