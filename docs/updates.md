# Windows fork updates

Starting with 0.2.34, both Windows packages read the [latest public GitHub release](https://api.github.com/repos/ryuhasba67/oyenza-studio/releases/latest) from `ryuhasba67/oyenza-studio`. R30 and earlier need one manual upgrade. The upstream website and its signed feed are separate from this updater.

## Preparing a release

1. Use the workspace version, for example `0.2.34`. Windows numeric resources and the MSIX use `0.2.34.0`. Keep the package identity and publisher unchanged.
2. Run `tools/package_fork.ps1` on Windows or the personal job in the Store workflow. Check the two packages and `SHA256SUMS.txt`. The workflow builds artifacts only.
3. When publication is authorized, create a draft in the personal repository with tag `v0.2.34`. Put a short summary on the first line. Attach both files below and the checksum list. Check both assets have the expected size and GitHub SHA-256 digest before marking the release stable and latest.

| Running copy | Required asset for version 0.2.34 |
| --- | --- |
| Setup with MSIX identity | `Oyenza-Studio-0.2.34-Setup.exe` |
| Unpackaged Portable | `Oyenza-Studio-0.2.34-Portable.zip` |

The app compares three numeric components, ignores historical R tags, drafts, previews and older or equal versions, and constructs URLs from the fixed repository and expected asset name. Missing or invalid assets fail the check. No other package or repository is tried. GitHub supplies both the metadata and the file. Its digest detects changed bytes but provides no independent publisher signature.

## What the user sees

The first check runs on the minute timer after the first minute, then every six hours while running. Automatic checks wait during lock, display sleep, battery saver, games and fullscreen use. Settings and the tray can request a check at any time. The island shows one notice per version. The offer remains in Settings and the menu.

Automatic downloads are off by default. The app checks file size and SHA-256 after download and before installation. Only **Install now** starts an installer.

- Setup opens the interactive installer. Windows may request administrator approval to trust that build’s certificate. Windows updates the registered package and the installer reopens the app.
- Portable requires a writable folder and the original `poni.exe` filename. The helper stages the ZIP beside the app and checks its contents and executable version before asking the app to close. It replaces only the executable and bundled notices, rolls back on replacement errors and restarts. If rollback itself fails, preserve the `.oyenza-*` folder for recovery.

### If NSIS reports “Error launching installer”

For MSIX installations through 0.2.36, close the error dialog and start the matching Setup directly from the release page or the package's physical cache. The personal build stores it under `%LOCALAPPDATA%\Packages\JatevoLabs.OyenzaStudio_2mmxvfyz6dc4y\LocalCache\Local\Poni\fork-updates`. Check the file against the release SHA-256 before launching it manually.

Starting in 0.2.37 the MSIX updater asks Windows for the package's LocalCache folder. It uses the same physical file for download, verification and launch. **Show file** in Advanced settings selects that file in Explorer. The fix applies when the running updater is already 0.2.37 or newer.

## Checks before publishing

Run the core update tests and `tools/test-portable-update.ps1`. On real Windows, try R30 to 0.2.34 manually, then each package to a newer test release. Check cancellation, offline use, settings and pins, restart and MSIX notification permission. Verify that neither channel switches if one asset is missing.
