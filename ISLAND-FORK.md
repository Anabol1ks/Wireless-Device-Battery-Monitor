# BatteryHub Island fork

Upstream: https://github.com/ferloom/Wireless-Device-Battery-Monitor (GPL-3.0-or-later).
Keep main aligned with upstream; island-topbar is the fork's integration branch.

## Top bar
Right-click BatteryHub > Widget > Display location > Top bar - left/right.
The new standalone, non-activating layered window uses the reserved primary-monitor work area, keeps the middle third free, and supports DPI-scaled edge margin and optional fullscreen hiding. If no suitable top band is available or the widget does not fit, it hides and exposes a recovery menu through the notification area. Existing taskbar and notification-area modes remain available. Upstream 2.9 system sensor widgets are available in taskbar mode; Island continues to show the device strip on the primary monitor. Top bar is primary-monitor only in this release. BH_TOPBAR_PREVIEW=left or right previews the mode for a single process if no explicit mode is stored.

## Releases and updates
- Version 1.9.1 is the first fork build, based on upstream 1.9.
- The application's updater accepts release assets exclusively from Anabol1ks/Wireless-Device-Battery-Monitor. Device support requests still go upstream.
- Existing manual check, startup automatic check, silent update, installer restart and settings/history handling remain unchanged.
- Review each upstream update on an integration branch, merge after tests, bump VERSION to a strictly newer numeric dotted version, then build on Windows and run the visual smoke test.
- Run cargo test --locked --lib --bins and build-release.ps1; test installer and real top-bar placement before publishing.
- Release assets: setup executable, SHA256SUMS.txt and SHA256SUMS.txt.sig. The embedded public key belongs to the fork; the non-exportable signing key lives in the Windows user's CNG key store (BatteryHub Island Fork Release Signing). Never publish the private key. Builds signed by a different key require manual migration.
- Do not download/install upstream binaries over the fork or publish an unreviewed upstream sync. Keep the official upstream main untouched.
- No GitHub release until actual on-screen placement, mode switching, hover cards, fullscreen and install/update have been checked.


## Automated upstream synchronization
The fork's default branch is island-topbar so its scheduled workflow can run while main remains an exact fast-forward-only upstream mirror. The workflow runs daily at 07:17 UTC and on demand. It mirrors upstream main only by fast-forward. If the incoming history changes .github/workflows/, it leaves main untouched and links to the comparison for manual review; the stable-release check still runs. For a new stable tag, it creates an immutable upstream-sync/vX branch only when the commit is already in the mirror and its workflow files match the mirror. Otherwise it links directly to the upstream tag. In both cases the read-only Windows job verifies the tag SHA and attempts a temporary merge and tests. Conflicts fail visibly; no automatic merge, version bump, signing or publication takes place. Review the candidate, open a PR into island-topbar, resolve conflicts and increment VERSION before building and publishing a new signed release. The installed application updates only from our signed release channel. GitHub may disable scheduled workflows after inactivity; check the Actions page if scheduling stops.
