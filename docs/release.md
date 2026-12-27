# Releasing

How a version of frameguin is cut. The version is written by hand once, in
the workspace `Cargo.toml`, and the tag has to agree with it.

## Cutting a release

From a clean tree on an up-to-date `main`, taking `0.2.0` as the version
throughout.

**1. Bump the version.** `version` in the workspace `Cargo.toml` — every
crate inherits it. A patch is enough for new features and fixes. A minor
version is for a rewrite, of the code or of the window's layout, and for a
change to how frameguin is built, packaged or installed: a path `install.sh`
writes to, a service it enables, the archive's format. Another way to run the
same `install.sh`, as the Homebrew cask is, stays a patch.

**2. Refresh the lock.** Any `cargo` command rewrites `Cargo.lock` for the
bumped version; `cargo check --workspace` is the cheapest. The tarball build
passes `--locked`, so a stale lock stops it.

**3. Take the screenshots.** Run the script at every release, whatever changed:

```sh
dev/screenshots.sh
git status --short docs/screenshots
```

It runs the app against the fake daemon's `screenshots` machine, so the
readings are the same every time, and a picture whose pixels did not change is
written as the same file. What git lists was changed by the app, or by a newer
GNOME Shell, GTK, font or icon theme. Look at each of those pictures before
committing it: the script clicks the tabs by where they sit, so a tab added or
moved shows up as the wrong page.

The script needs GNOME Shell and its AppIndicator extension, with the Ubuntu
Sans font and the Yaru-blue-dark icon theme installed for all users, and takes
the pictures in a session of its own beside the desktop's.

`hardware.png` is taken by hand, since the fake daemon lists no mainboard,
memory, storage or Wi-Fi. A non-empty diff of the window's own files means
taking it again, where an agent stops and hands back:

```sh
git diff "$(git describe --tags --abbrev=0)"..HEAD -- app/src/report/mod.rs app/src/report/parts.rs modelview/src/part.rs
```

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

**7. Tag and push.** First wait until every workflow has passed on the
release commit:

```sh
gh run list --commit "$(git rev-parse HEAD)"
```

Pushing the tag is the whole trigger for the release build.

```sh
git tag v0.2.0
git push origin v0.2.0
```

CI builds the tarball and creates a **draft** release with the tarball and its
checksum attached. `gh run watch` follows the build.

**8. Check the draft.** Download what CI attached and check it:

```sh
dir=$(mktemp -d)
gh release download v0.2.0 --dir "$dir"
(cd "$dir" && sha256sum -c frameguin-0.2.0-x86_64-linux.tar.xz.sha256)
```

The tarball's name carries the manifest's version, so a tarball named for
another version under this tag means the bump was missed: fix `Cargo.toml`
and [move the tag](#moving-the-tag). `get.sh` and the Homebrew workflow both
ask for that name and check that checksum, so either being wrong breaks
installs.

**9. Write the notes and publish.** [Writing the release
notes](#writing-the-release-notes) says what goes in them. Publishing makes
this the release `get.sh` installs, and starts the workflow that [updates the
Homebrew cask](#homebrew-tap). Until then both install the previous release.

**10. Check the cask and answer the issues.** Once the Homebrew workflow has
finished, pull its commit and check that the cask has the new version:

```sh
git pull --ff-only
grep '^  version' Casks/frameguin.rb
```

Then reply on each issue the release fixes, with the version that has the fix
and thanks to whoever reported it.

## Homebrew tap

Publishing a stable GitHub release triggers the Homebrew workflow. GoReleaser
uses the release tag for the version and hashes the uploaded x86_64 Linux
tarball. Frameguin's own repository serves as the tap. When the release is
GitHub's latest, the workflow commits `Casks/frameguin.rb` to the default
branch using GitHub Actions' built-in token. The branch must allow that push.

## Writing the release notes

A bullet is for something a user would notice unprompted: a new page, reading
or control, or a new way to install. Refactors stay out, and so do changes a
user could see but would not look for: a renamed label, a fix for a rare case,
an edit to the README or the docs. Whoever drafts the notes gives the maintainer
a list of what was left out, separate from the release body, so that something
can be put back.

A bullet stands above the range rather than beside it: the commits that
together built one thing a reader reaches — a page, a section, a reading — are
one bullet between them, so a release of twelve can have four. A page whose
bullets can each be matched to a commit is the log rewritten, however plainly
each one reads on its own.

Describe plainly what the app gained or lost, with no clause setting it
against what it did before: a page where each bullet carries an "instead of"
reads as one sentence repeated. Where some models lack the feature, the bullet
says which.

A bullet says what changed for the user, not how: no timings, thresholds or
internal names. It describes what this release ships against the last one, so a
change reworked in between is told once, as it ended up. What a user has to act
on comes first, such as a control that was removed or moved, with where to find
it now. The rest go by how many users will notice them.

```markdown
- Add a Fans tab on the Laptop 12 and the Laptop 13, except the Core Ultra Series 1.
- Blink the power button LED while the fingerprint reader waits for a finger.
- Install where /usr is read-only, as on Bazzite.

Thanks to @contributor for the fan curve and fixes to the battery readings (#3, #6).
```

GitHub renders a release body with hard line breaks, so keep each bullet on
one line.

### Thanking contributors

GitHub builds a release's Contributors section from the @mentions in its
notes, not from commit authors. One line after the bullets says what each
person did, with their pull request numbers.

It thanks everyone who wrote code since the previous release, `v0.1.3` in the
commands below: the author of every merged pull request, even one that got no
bullet, and every commit's co-authors. The maintainer and bots are left out,
and someone who only reported a problem is thanked on their issue. The first
command lists the merged pull requests with their authors' usernames, and
saves nothing on GitHub. The second lists commit authors and co-authors, whose
usernames are on the commit's GitHub page:

```sh
gh api 'repos/{owner}/{repo}/releases/generate-notes' \
  -f tag_name=v0.2.0 -f previous_tag_name=v0.1.3 --jq .body
git shortlog -sne --group=author --group=trailer:co-authored-by v0.1.3..v0.2.0
```

## Moving the tag

When the draft was built from the wrong commit, fix it with an ordinary
commit and move the tag onto it:

```sh
git add -u && git commit -m "…" && git push origin main
# wait for CI to pass on it, as in step 7
git tag -f v0.2.0
git push --force origin v0.2.0
```

Only the tag is force-moved, so this does not cross the rule that pushed
commits are not amended. Re-pushing the tag replaces the draft's assets of the
same name and leaves its notes alone. After a missed bump, the ones named for
the wrong version stay: delete each with
`gh release delete-asset v0.2.0 <name>`, then repeat step 8.
