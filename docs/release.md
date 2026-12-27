# Releasing

How a version of frameguin is cut. The version is written by hand once, in
the workspace `Cargo.toml`, and the tag has to agree with it.

## Cutting a release

From a clean tree on an up-to-date `main`, taking `0.2.0` as the version
throughout.

**1. Bump the version.** `version` in the workspace `Cargo.toml` — every
crate inherits it.

**2. Refresh the lock.** Any `cargo` command rewrites `Cargo.lock` for the
bumped version; `cargo check --workspace` is the cheapest. The tarball build
passes `--locked`, so a stale lock stops it.

**3. Check the screenshots.** A change that moves the window is supposed to
re-shoot in its own commit, so this is the backstop rather than the step that
does it:

```sh
git diff "$(git describe --tags --abbrev=0)"..HEAD -- app/src/window/ app/src/report/ app/src/tray.rs
```

Those are the files that draw what the screenshots show. A non-empty diff
means taking them again:

```sh
dev/screenshots.sh
```

It runs the app against the fake daemon's `screenshots` machine, so the
readings are the same every time and what changes in a picture is the app. It
needs GNOME Shell and its AppIndicator extension, with the Ubuntu Sans font
and the Yaru-blue-dark icon theme installed for all users, and takes the
pictures in a session of its own beside the desktop's. Look at each picture
it changed before committing it: the script clicks the tabs by where they
sit, so a tab added or moved shows up as the wrong page.

`hardware.png` is taken by hand, since the fake daemon lists no mainboard,
memory, storage or Wi-Fi. An agent stops there and hands back.

**4. Check the comparison.** The other tools release on their own
schedule, so their columns in [`comparison.md`](comparison.md) are
checked here. For each tool whose latest release is newer than its
version read, its source is read again at that release, its column and
version updated, and the change committed with the release.

**5. Build the tarball.**

```sh
./packaging/build-tarball.sh
```

The script refuses a build that reports anything but the bare manifest
version, so a `FRAMEGUIN_BUILD` stamp left in the shell, or a bump the
binary did not take, stops here.

**6. Commit and push.**

```sh
git add Cargo.toml Cargo.lock
git commit -m "Release 0.2.0 with …"   # and the screenshots and comparison, if they changed
git push origin main
```

The title names what a reader would notice, as the release notes do.

**7. Tag and push.** Pushing the tag is the whole trigger.

```sh
git tag v0.2.0
git push origin v0.2.0
```

CI builds the tarball and creates a **draft** release with the tarball and its
checksum attached. `gh run watch` follows the build.

**8. Check the draft, write the notes and publish.** The tarball's name
carries the manifest's version, so a tarball named for another version under
this tag means the bump was missed: fix `Cargo.toml` and move the tag, as
below. Otherwise write the notes as [Writing the release
notes](#writing-the-release-notes) describes and publish. Until then `get.sh`
still installs the previous release.

## Homebrew tap

Publishing a stable GitHub release triggers the Homebrew workflow. GoReleaser
uses the release tag for the version and hashes the uploaded x86_64 Linux
tarball. Frameguin's own repository serves as the tap. When the release is
GitHub's latest, the workflow commits `Casks/frameguin.rb` to the default
branch using GitHub Actions' built-in token. The branch must allow that push.
The first stable release tagged with this workflow enables Homebrew installs.

## Writing the release notes

One bullet per change a user can see, never one per commit: most of a range is
refactors, module splits and formatting, and a release names none of them. The
test is whether someone who never reads the repo would notice.

Dropping the invisible commits is not enough. A bullet stands above the range
rather than beside it: the commits that together built one thing a reader
reaches — a page, a section, a reading — are one bullet between them, so a
release of twelve can have four. A page whose bullets can each be matched to a
commit is the log rewritten, however plainly each one reads on its own.

Describe plainly what the app gained or lost, with no clause setting it
against what it did before: a page where each bullet carries an "instead of"
reads as one sentence repeated.

```markdown
- Show the charge limit as a percentage.
- Name the tray icon after the board it found.
- Remove the raw register dump from the battery window.
```

GitHub renders a release body with hard line breaks, so keep each bullet on
one line.

## Moving the tag

When the draft was built from the wrong commit, fix it with an ordinary
commit and move the tag onto it:

```sh
git add -u && git commit -m "…" && git push origin main
git tag -f v0.2.0
git push --force origin v0.2.0
```

Only the tag is force-moved, so this does not cross the rule that pushed
commits are not amended. Re-pushing the tag refreshes the draft's assets and
leaves its notes alone.
