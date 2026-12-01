# Releasing

Releases are built by [`.github/workflows/release.yml`](../.github/workflows/release.yml)
when a version tag is pushed. The workflow only creates a **draft** release;
nothing is public until a maintainer publishes it.

## 1. Prepare

1. Update the version in **all** of these (they must match):
   - `package.json` → `version`
   - `src-tauri/tauri.conf.json` → `version`
   - `Cargo.toml` → `[workspace.package] version`, then run `cargo check` so `Cargo.lock` follows
2. Move the "Unreleased" notes in `CHANGELOG.md` under the new version and date.
3. Check:

   ```bash
   node scripts/check-version.mjs v0.2.0
   ```

4. Optional dry run: **Actions → Release → Run workflow** builds every installer as a workflow artifact, without creating a release.
5. Merge to `main` and make sure CI is green.

## 2. Tag

```bash
git tag -a v0.2.0 -m "Drawbox 0.2.0"
```

```bash
git push origin v0.2.0
```

A tag with a hyphen (e.g. `v0.2.0-beta.1`) is marked as a pre-release.

## 3. Review and publish

1. Wait for the Release workflow to finish. The draft gets:
   - Linux: `.deb`, `.rpm` and `.AppImage` for x86_64 and ARM64
   - Windows: NSIS `-setup.exe` and `.msi` (x64)
   - macOS: `.dmg` for Apple Silicon and Intel
   - `drawbox-mcp-<tag>-<target>` archives with the MCP server
   - `SHA256SUMS.txt`
2. Download the installers and go through [MANUAL_TESTING.md](MANUAL_TESTING.md) on each platform.
3. Edit the draft's notes (the CHANGELOG entry) and press **Publish release**.

If something is wrong, delete the draft and the tag, fix it, and tag again:

```bash
git push --delete origin v0.2.0
```

```bash
git tag -d v0.2.0
```

## Code signing (not set up yet)

The installers are currently unsigned (macOS builds are ad-hoc signed), so
users see the warnings described in the README. To sign later:

- **macOS:** an Apple Developer ID certificate and notarization. Add the
  `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`,
  `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID` secrets and pass them as
  `env` to the `tauri-action` step, and remove `signingIdentity: "-"` from
  `tauri.conf.json`. See <https://tauri.app/distribute/sign/macos/>.
- **Windows:** an Authenticode certificate (or Azure Trusted Signing). See
  <https://tauri.app/distribute/sign/windows/>.

## Notes

- The Linux ARM64 build uses GitHub's `ubuntu-22.04-arm` runners, which are
  free for public repositories. Remove that matrix entry if the repository is private.
- Linux packages are built on Ubuntu 22.04, so they need glibc 2.35 or newer
  and WebKitGTK 4.1 (Ubuntu 22.04+, Debian 12+, Fedora 37+).
