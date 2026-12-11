# Releasing the Rust CLI

The next automated release is `0.6.0`: the source manifest and npm root package are at `0.5.4`. A push to `master` runs the release checks, increments the minor version, creates a tag and GitHub Release, then calls the reusable build and publish workflow exactly once.

## First publication of platform packages

The root package already exists on npm, but the six native package names do not. npm cannot configure a Trusted Publisher until its package exists. Bootstrap those package names once before triggering the stable release:

1. Put the prepared workflow changes on `master` in a commit whose message contains `[skip ci]` (for example, `chore: prepare polyglot release [skip ci]`). This makes the `release.yml` check skip the automatic version bump while adding the bootstrap workflow to the default branch.
2. In GitHub Actions, run **Build and publish Rust CLI packages** manually. Keep the default `bootstrap_version` of `0.5.4`. This mode builds and tests all targets and uploads `tenets-release-stage`; it does not publish anything.
3. Download and unpack `tenets-release-stage`. From its parent directory, publish each first platform version interactively with npm 2FA:

   ```sh
   npm publish ./release-stage/platforms/linux-x64 --access public
   npm publish ./release-stage/platforms/linux-arm64 --access public
   npm publish ./release-stage/platforms/darwin-x64 --access public
   npm publish ./release-stage/platforms/darwin-arm64 --access public
   npm publish ./release-stage/platforms/win32-x64 --access public
   npm publish ./release-stage/platforms/win32-arm64 --access public
   ```

   These packages are created at `0.5.4`. The root package does not depend on these bootstrap versions; its first native dependencies are `0.6.0`. npm requires [2FA for interactive publishing](https://docs.npmjs.com/requiring-2fa-for-package-publishing-and-settings-modification/).

4. In npm [Trusted Publishing](https://docs.npmjs.com/trusted-publishers/), configure the GitHub Actions publisher for repository `Diego22rct/tenets` and workflow filename `release.yml` on the six platform packages. `release.yml` is the caller of the reusable `publish.yml`; npm validates the caller workflow. The root package publisher is already configured and has succeeded in previous release runs. Each new platform publisher must complete its first successful publish within two days, so trigger the release soon after setting them up.
5. Push the approved release commit to `master`. The workflow publishes platform packages first, tests installation of the staged root package on all six operating systems and architectures, and publishes the root package only if those tests pass.

No npm token is stored in GitHub Actions. The one-time package creation uses interactive 2FA; subsequent release publishing uses OIDC Trusted Publishing.

## Release contents

The publish workflow runs formatting, Clippy, Rust tests, CLI recorded-behavior tests, and release builds on native hosted runners for:

- Linux x64 and ARM64 (glibc 2.39 baseline)
- macOS x64 and ARM64 (macOS 11 baseline)
- Windows x64 and ARM64

Each binary runs with `--help` on its native runner. The staged npm launcher is then installed and run on all six targets using the published platform package. The workflow publishes platform npm packages before the root package and attaches one standalone archive per platform plus `SHA256SUMS` to the GitHub Release. Existing npm versions are skipped so a failed run can be retried without publishing duplicate versions.

The source `package.json` is private so a direct `npm publish` cannot accidentally publish the old TypeScript CLI. The staged root manifest uses the release tag version, keeps the JavaScript API export, and points its CLI command to `bin/tenets.js`. It includes the compiled `dist/` API files, README, and license.

## Before the release

- Publish all six `0.5.4` platform bootstrap packages interactively with npm 2FA.
- Keep the existing root npm Trusted Publisher; configure `release.yml` for the six newly created platform package names.
- Add the workflow changes to `master` with `[skip ci]`, then run the bootstrap workflow before making a normal release-triggering push.
- Confirm the six GitHub-hosted runner types are enabled for the repository.
- Review the target build matrix and package dry-run output.
- Push the release commit to `master`; do not create a tag manually. Only `release.yml` should invoke the publish workflow.
