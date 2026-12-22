# Releases and CI

## Versions

- The version is `[workspace.package] version` in the root `Cargo.toml`; every crate in `crates/` takes it
  from there.
- `0.N.0` is the state after task N (`0.14.0` = after Task 14). The last number is for fixes in between:
  `0.14.1`, `0.14.2`.
- A **side quest** between two tasks takes the last number too: the browser preview (Task 20w), done between
  Tasks 20 and 21, is `0.20.1`. The next task is still `0.21.0`.
- A release is a git tag `vX.Y.Z`. **The tag must equal `v` + the version in `Cargo.toml`**, otherwise the
  release stops at its first step.
- Every release is a normal release (not a "pre-release"). It is marked as the repo's **latest** release
  (also while the first number is 0) only when its tag is the highest version among the repo's releases:
  an older tag released by hand, or one that finishes after a newer one, does not take the badge.

## How to release

1. Set the version in the root `Cargo.toml`, and the same number in
   `crates/rustyac-gateway/Cargo.toml` (the gateway's manifest does not inherit it: its
   Docker image is built from that folder alone, where there is no workspace).
2. Build once, so the lock files follow (the tools have their own, and CI builds with `--locked`):

   ```
   cargo build --release
   for m in tools/*/Cargo.toml; do cargo build --release --manifest-path $m; done
   ```

   Then check that no lock file is stale (a dependency change elsewhere, such as v1.1.8's macOS
   crates, can leave a tool's lock behind, and a proof area that builds it with `--locked` stops):

   ```
   for m in Cargo.toml tools/*/Cargo.toml; do cargo metadata --locked --offline --format-version 1 --manifest-path $m > /dev/null || echo "stale: $m"; done
   ```

   If a lock file changed, make `THIRD_PARTY_NOTICES.txt` again (`python tools/notices.py`, with
   cargo-about 0.9.3 installed: see LICENSING.md); `packaging/package.ps1` and `web/build.py` ship it.

3. Rerun the proofs (needs the ignored `oracle/` and `re/gold/` folders and the AC install,
   nothing in `re/scratch/`); every area must have 0 different (table in target/proofs/table.md):

   ```
   bash tools/proofs/run_all.sh --quick                 # every release: a sample of every area (≈ 30 min)
   bash tools/proofs/run_all.sh --changed <last tag>    # every release: all of what the changed files touch
   bash tools/proofs/run_all.sh --full                  # milestones only: everything, against the game's kept results (≈ 4.5 h)
   ```

   Anything a new proof needs goes into `tools/proofs/` (scripts, lists; committed) or
   `re/gold/<area>/` (recordings and other game-derived files; ignored, never committed, with a
   README on how it was made). `docs/port/proofs.md` says what each area compares.

   **A tag publishes the Linux tar.gz too** (since v1.1.7): the `linux` job (Ubuntu 22.04, glibc 2.35) runs first and the Windows job waits for it, so a failed Linux build stops the whole release; its `rustyAC-vX.Y.Z-linux-x64.tar.gz` and `.sha256` go up with the Windows and browser zips.

   **And the macOS zip** (Task P3e, from the first tag after it): the `macos` job (`macos-15`, Apple Silicon) builds both halves, joins them (`lipo`) and packs `rustyAC-vX.Y.Z-macos-universal.zip` (`packaging/package_macos.sh`: `rustyAC.app`, signed ad hoc, not notarised, and `HOW_TO_RUN_MACOS.txt`); the Windows job waits for it as for Linux. It needs 3b's `macos-inputs` first.

3b. **The Linux tar.gz's inputs** (once, and again when FMOD or the install's DLC lists change):
   the release workflow's `linux` job reads `linux-inputs.tar.gz` from this repo's pre-release
   `linux-inputs`, because neither part may come from the repository: FMOD Engine 2.03's
   `libfmod.so.14` and `libfmodstudio.so.14` (fmod.com's Linux download, `api/core/lib/x86_64/`
   and `api/studio/lib/x86_64/`, the `.so.14.15` files renamed) and `required/` (`base.json` and
   the `dlc_<app>.json` lists, `tools/web_pack --required` on a full Steam install: paths and
   sizes, no content; it reads Steam's depot manifests in `Steam\depotcache`, so only what Steam
   ships gets in). Pack them at the top of the archive and upload it (if `linux-inputs` already
   exists, replace its file: `gh release upload linux-inputs linux-inputs.tar.gz --clobber`):

   ```
   tar -czf linux-inputs.tar.gz libfmod.so.14 libfmodstudio.so.14 required
   gh release create linux-inputs linux-inputs.tar.gz --prerelease --title "Build inputs, not a release" --notes "Not a release of rustyAC: the files the release workflow's Linux job packs (FMOD Engine 2.03's two libraries under the FMOD EULA, and the required-files lists: paths and sizes, no game content), the same files every Linux tar.gz ships."
   ```

   `packaging/package_linux.sh <version> <inputs> dist` makes the same tar.gz by hand.

   **The macOS zip's inputs** the same way, in the pre-release `macos-inputs` (its asset
   `macos-inputs.tar.gz`): FMOD Engine 2.03's universal `libfmod.dylib` and `libfmodstudio.dylib`
   (fmod.com's macOS download, `api/core/lib/` and `api/studio/lib/`, unchanged: Firelight's own
   signature is kept in the app) and the same `required/`. On the Mac, without the download's
   quarantine flag and without macOS's `._` files:

   ```
   cd <a new folder> && cp <fmodstudioapi20315mac>/api/core/lib/libfmod.dylib <fmodstudioapi20315mac>/api/studio/lib/libfmodstudio.dylib . && cp -R <linux-inputs' required> required
   xattr -cr . && COPYFILE_DISABLE=1 tar --no-mac-metadata -czf macos-inputs.tar.gz libfmod.dylib libfmodstudio.dylib required
   gh release create macos-inputs macos-inputs.tar.gz --prerelease --title "Build inputs, not a release" --notes "Not a release of rustyAC: the files the release workflow's macOS job packs (FMOD Engine 2.03's two libraries under the FMOD EULA, and the required-files lists: paths and sizes, no game content), the same files every macOS zip ships."
   ```

   `packaging/package_macos.sh <version> <inputs> dist` makes the same zip by hand on a Mac (both
   halves built first, see its head).

3c. **A test of the Linux job before a tag** (needs 3b's pre-release): Actions -> Release -> Run
   workflow, pick the branch, tick **Linux only**, leave the tag empty, Run. The `linux` job builds
   and tests that branch and packs `rustyAC-v<Cargo.toml's version>-linux-x64.tar.gz`; the run's
   page keeps it as the artifact `linux-x64` for 7 days; the publishing job is skipped (nothing is
   released, no tag is needed). Or from a terminal:

   ```
   gh workflow run release.yml --ref web -f linux_only=true
   gh run watch
   gh run download --name linux-x64
   ```

   The macOS zip the same way, with **macOS only** ticked (`-f macos_only=true`, the artifact
   `macos-universal`; needs `macos-inputs`). It first passed on 2026-12-15 (branch `macos`). Run both before a
   tag: the publishing job waits for the Linux and the macOS job, so one failure there stops the whole release.

3d. **What GitHub runs, run here first** (B4: v1.1.8's tag failed on a test nobody had run locally).
   Every build, test and clippy line of `.github/workflows/*.yml`: on Windows,

   ```
   cargo build --release --workspace --locked
   cargo test --release --workspace --locked
   cargo clippy --workspace --locked --all-targets -- -D warnings
   for m in tools/*/Cargo.toml; do cargo build --release --locked --manifest-path $m; done
   python web/build.py
   ```

   and the Ubuntu job's in WSL (`rustyac-2204`):

   ```
   cargo build --release --locked -p rustyac-game --features wgpu --bin rustyac && cargo build --release --locked -p rustyac-launcher
   cargo test --release --locked -p rustyac-math -p rustyac-ode -p rustyac-physics -p rustyac-net -p rustyac-content -p rustyac-gui -p rustyac-audio -p rustyac-launcher
   ```

   The wasm lines too (ci.yml's `Clippy (wasm)` and `Build the WASI replay runner`); without rustup, give
   them the repo's sysroot on the command line only (never exported around `run_all.sh` or `web/build.py`):
   `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--sysroot $(cygpath -m $PWD)/target/wasm-sysroot"`, and
   `CARGO_TARGET_WASM32_WASIP1_RUSTFLAGS` the same.

   The tests that need the game's folder run only here (CI prints NOT TESTED for them), so a failure among
   them is never "CI will catch it" (v1.1.9: `rustyac-web`'s `drive.rs` failed here on two tests sharing
   vfs's read log).

4. Commit and tag:

   ```
   git commit -am "chore(release): v0.15.0"
   git tag -a v0.15.0 -m "rustyAC v0.15.0: <what is new>"
   ```

5. Push the commit and the tag together:

   ```
   git push --follow-tags
   ```

   `--follow-tags` only pushes annotated tags (`git tag -a`), which is what step 4 makes.

About half an hour later (Embree's uncached build is about 20 minutes of it) the release is on the [Releases page](https://github.com/thesupersupersigma/rustyAC/releases).

## Updating the public pack

The pack at `rustyac.com/play/app/preview` is `"*"` minus `ignored/pack_exclude.txt` (`docs/web.md`). Every
update, before and after: copy the live `manifest.json` here and run
`cargo run --release --manifest-path tools/web_pack/Cargo.toml -- --check <that manifest.json>`. Before, it
says what the update must take out; after, it must pass. Build the update with `--delta <live manifest.json>`
into an empty folder, upload that folder, and move (not delete) the files it says the new pack no longer has
into `/storage/rustyac/preview_removed/`.

## What the workflows do

Both run on GitHub's own Windows machines (`windows-latest`), never on a private PC, with Rust pinned to the
version, components and wasm targets in `rust-toolchain.toml` (rustup installs them from it; raise the
version only in its own task, with a full proof run). Neither has any Assetto
Corsa file: the tests that need the game's folder or `cardata/` print NOT TESTED and pass, and the bit-exact
tests that work from the recordings in the repo run in full. The Visual C++ 2013 runtime is installed first,
so the tests compute with `MSVCR120.dll`, the game's own maths. Then Embree 3.13.4's source is cloned
(`EMBREE_DIR`): the x64 Windows `rustyac.exe` casts CSP mode's tyre rays on Embree (Task C5i-a), and
`crates/rustyac-ode/build.rs` builds it as a static library with Visual Studio's C++ tools, CMake and
Ninja, once per target folder (`target/embree-3.13.4-mt`; uncached about 20 minutes). On your own PC,
clone it into `ignored/embree` (`git clone --branch v3.13.4 https://github.com/embree/embree.git
ignored/embree`) or set `EMBREE_DIR`. Without either, or without the C++ tools, the build stops and
says what is missing.

**`.github/workflows/ci.yml`**: on every push to `master` and on every pull request. It can only read the repo.

1. `cargo build --release --workspace`
2. `cargo test --release --workspace`
3. `cargo clippy --workspace --all-targets -- -D warnings`: a warning fails the run. Where clippy's rewrite would change
   what bit-exact code computes (a comparison a NaN must fall through the game's way, an operand order),
   the code carries an `#[allow]` with its reason instead
4. builds every tool in `tools/*/` (they are not run: they need `acs.exe`)
5. builds the browser preview's site with `python web/build.py` (code only: no car, no track, no preview
   pack), runs clippy for the two wasm targets, and builds the WASI replay runner (`docs/port/web.md`)

Cargo's downloads and the build output are cached between runs.

**`.github/workflows/release.yml`**: on a pushed tag `vX.Y.Z`, or started by hand for a tag that exists
(see below). Either way it checks out the tag itself.

1. stops if the tag does not exist, is not of the form `vX.Y.Z`, or is not `v` + the version in `Cargo.toml`
2. stops if a release for that tag already exists (a release is never deleted or overwritten)
3. builds and tests from scratch (no cache, Embree included)
4. `packaging/package.ps1` makes `rustyAC-vX.Y.Z-windows-x64.zip` with `rustyac.exe`, `rustyac-launcher.exe` (Assetto Corsa's
   launcher, `docs/port/launcher.md`), `README.md`,
   `LICENSING.md`, the four license files (ODE's under `crates/rustyac-ode/`, where `LICENSING.md` says it
   is) and `HOW_TO_RUN.txt` (from `packaging/HOW_TO_RUN.txt`), reads the zip back to check that nothing else
   is in it, and writes `rustyAC-vX.Y.Z-windows-x64.zip.sha256`
5. `python web/build.py --zip dist/rustyAC-vX.Y.Z-web.zip` makes the browser preview's site as a second
   zip, with its `.sha256`. It is **the site only**: `index.html`, `app.js`, `style.css`, the wasm and its
   glue script under `pkg/`, `LICENSE-GPL` and `LICENSING.md`. The script reads the zip back and stops if
   anything else is in it. No preview pack and no Assetto Corsa file can get in: neither exists on GitHub's
   machine (`dist-web/` is ignored by git). How to host it: [docs/web.md](web.md)
6. `gh release create`: title `rustyAC vX.Y.Z`, notes generated by GitHub from the commits since
   the last release, the two zips and their `.sha256` files attached; a normal release, marked as the latest
   (`--latest`) only when the tag is the highest version released (versions compared with `sort -V`),
   otherwise `--latest=false`
7. by hand, when the release has a notes file: `gh release edit vX.Y.Z --notes-file docs/releases/vX.Y.Z.md`
   replaces the generated notes with it

### Starting a release by hand

When a pushed tag did not start the workflow (v0.14.0 did not: only CI ran), start it for the tag that is
already on GitHub:

- on the website: **Actions → Release → Run workflow**, type the tag (`v0.15.0`) into **tag**, **Run workflow**
- or with GitHub's command line: `gh workflow run release.yml -f tag=v0.15.0`

The run does the same six steps with the same checks. The "Use workflow from" branch only chooses which
copy of `release.yml` runs; what is built is always the tag.

To try the packaging on your own PC: `cargo build --release --workspace`, then
`packaging\package.ps1 -Version 0.14.0 -OutDir re\scratch\dist`.

## When a release fails

Open the run under **Actions → Release** and read the red step.

- **Nothing started after the push**: start it by hand (above).
- **It failed for a reason outside the code** (GitHub hiccup, a download that timed out): press
  **Re-run jobs → Re-run failed jobs**. Nothing was published, so nothing is in the way.
- **The tag does not match `Cargo.toml`**, and nothing was published: delete the tag and make it again on the
  right commit.

  ```
  git tag -d v0.15.0
  git push origin :refs/tags/v0.15.0
  ```

  then steps 1 to 4 above.
- **The build or a test fails**: the tag points at a broken commit. Fix it on `master` and release the next
  patch version (`v0.15.1`) instead of moving the tag; a tag that was public should stay where it is.
- **"the release vX.Y.Z already exists"**: the run was started a second time after it had published. The
  workflow never replaces a release. If it really has to be made again, delete the release by hand on the
  Releases page, then re-run the job.
