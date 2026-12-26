# Releasing PixelPulse

## 1. Verify the candidate

1. Verify that the release candidate branch is on GitHub. The [Microsoft Store submission guide](https://github.com/renahangil/pixelpulse/blob/efafcf3717ebe576e87bbec87a8540cc1fc684fd/docs/MICROSOFT-STORE.md) is available at its historical commit. Use the current release version when packaging.
2. Review the candidate's diff against remote `main`. Review all Git branches, tags and history, plus Actions logs and artifacts, releases, issues and repository attachments for credentials, machine-specific diagnostics, personal information and private publisher records. Rotating any exposed credential comes before publication. Removing a file from the release branch leaves earlier Git history intact.
3. In **Security**, review Dependabot alerts against both the existing default branch and the proposed lockfiles. A newer dependency tree can resolve an alert once merged, but verify the actual advisory and affected version. Review dependency licenses and asset notices, including GPL-3.0 and Silkscreen OFL.
4. In **Settings → Actions → General**, enable GitHub Actions and choose read-only default workflow token permissions. Keep workflow permission to create or approve pull requests off. The supplied CI uses read-only repository contents access, with security-events write scoped to CodeQL jobs for uploading results. No CI job can publish a tag or release. Check repository action restrictions against the SHA-pinned actions.

[Repository visibility implications](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/managing-repository-settings/setting-repository-visibility) · [Actions settings](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/enabling-features-for-your-repository/managing-github-actions-settings-for-a-repository)

## 2. Open and protect the release PR

1. Open or update the release PR into `main`. Confirm the proposed diff and review the **Windows checks** job under **Checks**. CI runs formatting, Clippy, tests, the Windows release build, a LocalTest MSIX probe, dependency audits, and CodeQL for Actions, JavaScript/TypeScript and Rust. It also runs on a subsequent push to `main`; security scans and audits run weekly.
2. In **Settings → Rules → Rulesets → pr-general-ruleset**, verify enforcement is **Active**, the target includes `main`, and pull requests are required. Enable **Require status checks to pass**, selecting the exact check displayed by GitHub after its first successful run. Block force pushes and deletion for `main`. Review bypass actors and keep them limited. Enable up-to-date branches if you want the check to run against the latest base.
3. When a second maintainer can review, require one independent approval and merge after approval and green checks. If you maintain the repository alone, use zero required approvals until a reviewer is available. Authors cannot approve their own PRs. Ruleset availability for private personal repositories depends on the account plan.
4. Confirm that CodeQL has reported results for the PR. The main branch ruleset requires them. The Advanced Setup workflow must report all three analyses. A neutral or missing configuration is not approval. Never bypass the ruleset.
5. Merge the approved PR. A normal merge commit preserves the sequence of phase commits on `main`. In **Actions → CI**, open the run for the resulting `main` commit and confirm Windows checks, all CodeQL analyses, and both dependency audits pass; verify Dependabot alert resolution.

If you need command-line access, authenticate through the browser and complete SSO if GitHub requests it:

```powershell
gh auth login --web
gh api repos/renahangil/pixelpulse/rulesets/27759713
$prNumber = Read-Host 'Pull request number'
gh pr checks $prNumber --repo renahangil/pixelpulse
```

[Rules for protected branches](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets) · [Reviewing pull requests](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/reviewing-changes-in-pull-requests/about-pull-request-reviews)

## 3. Verify public repository metadata and security

1. Wait for the merged `main` commit to pass CI and for the audit to be complete. Confirm the candidate produces the expected executable and the default branch shows the final README, license and design.
2. On the repository home page, use the **About** gear. Suggested description: **A lightweight pixel-art system monitor for Windows with a customizable floating island.** Suggested topics: `windows`, `system-monitor`, `pixel-art`, `tauri`, `rust` and `typescript`. Set the website to the actual Store page when it is live.
3. In **Settings → Security** or **Security and quality**, check Dependabot alerts, secret scanning and push protection as available for your plan and visibility. Enable private vulnerability reporting for the public repository if you can monitor it. Use two-factor authentication on the owner account and review collaborators, tokens and GitHub App access.
4. Confirm that the repository visibility remains as approved. Recheck rulesets and security controls. Open the repository in a signed-out browser and verify the README, license, issues and archive access.

[GitHub release visibility](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/managing-repository-settings/setting-repository-visibility) · [Private vulnerability reporting](https://docs.github.com/en/code-security/security-advisories/working-with-repository-security-advisories/configuring-private-vulnerability-reporting-for-a-repository)

## 4. Promote an approved release

No CI job creates tags or publishes releases. After all required checks have passed on the exact merged main commit, verify the final version across project metadata, the MSIX manifest and the release checklist. Obtain explicit owner approval for tag creation and release publication. Confirm that the proposed tag does not already exist; never move an existing tag. Create the tag on the verified main commit using the approved version and check its target.

Build from that exact tag in a clean checkout; verify the source revision and package SHA-256. Build the Microsoft Store package with its registered identity and publisher, not the LocalTest identity. Test installation and update on supported Windows versions and retain the certification evidence. Deliver the Store submission package privately to the owner for Partner Center.

In **Releases → Draft a new release**, select the approved tag, use the title **PixelPulse 1.2.0.0** for the planned release, and write accurate English release notes. Mark it Latest only after approval. Do not upload executables, MSIX files or firmware archives. GitHub's automatically generated source archives remain available. The Microsoft Store is the sole binary distribution channel. Verify the public listing before announcing the update.

[Managing GitHub releases](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository)

## 5. Isolated interactive accessibility validation (LocalTest)

Use the exact reviewed Windows CI candidate, not the installed Store executable.
Extract the Actions archive into a separate directory and exit any running
PixelPulse normally. From PowerShell in the extracted archive:

```powershell
./scripts/Start-LocalTest.ps1 -Executable ./src-tauri/target/release/pixelpulse.exe
```

The launcher refuses to run alongside another PixelPulse process and sets a
child-only WebView2 user data folder under `%USERPROFILE%\.pixelpulse-localtest\webview2`.
The standalone application requires this folder for explicit LocalTest mode.
The LocalTest MSIX identity also selects separate native preferences.
Both modes use `%USERPROFILE%\.pixelpulse-localtest\settings.json` for preferences
and block both reads and changes of Windows startup registration.
The Settings heading and distribution identify LocalTest. Do not install the
test MSIX or trust a test certificate on the production machine for this
procedure. Exit the candidate normally before reopening the Store version.
No additional configuration is required in a normal Store deployment.

## 6. Post-release cleanup of CI test artifacts

Only after the approved release, private Store package handoff, and final
acceptance evidence have been verified, inventory repository Actions artifacts
across all runs (including failed/cancelled runs and older names). Record
artifact ID, run ID, commit SHA, name, expiry, digest and disposition.
Keep test artifacts available during active validation. Do not delete runs,
logs, CodeQL results, tags, release metadata, or any production Store package.
Archive the required evidence privately before deletion.

Use the GitHub Actions run summary's artifact delete control or the GitHub REST
API's Delete an artifact endpoint. Review the exact artifact IDs with the
maintainer before deletion; this operation is irreversible. Do not extend
normal CI permission to actions:write. Use an authorized maintainer session
for the final, explicit cleanup. Verify the artifact list afterward and
record deleted/already expired IDs. Previously downloaded copies cannot be
revoked. Test uploads currently expire after 14 days, but explicitly remove
remaining obsolete test artifacts at the end of the release.

[Removing workflow artifacts](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/remove-workflow-artifacts)
