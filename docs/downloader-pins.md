# Downloader pins

The Downloader fetches yt-dlp.exe and qjs.exe from their official releases and ffmpeg.exe from the add-on release. Each size and SHA-256 must match `DOWNLOADER_WINDOWS` in `crates/poni-core/src/addons.rs`.

## yt-dlp, every week

yt-dlp ships fixes most weeks: sites keep changing, YouTube most of all, and an older yt-dlp soon stops working on them. So its pin moves with it.

- **Every Monday**, and by hand (Actions › Downloader pins › Run workflow), `.github/workflows/ytdlp-pin.yml` runs `tools/pin_ytdlp.py` on main.
- **The script** compares the GitHub release digest for yt-dlp.exe with SHA2-256SUMS and updates the Windows pin when they agree.
- **When the pin moves,** the change goes to the `downloader/ytdlp-pin` branch, and the pull request `Downloader: yt-dlp <version>` opens, or the open one is updated. The branch belongs to the workflow: it is rewritten from main when a newer yt-dlp is out, so commits added there don't last. Closing the pull request skips that version; the next yt-dlp opens a new one.
- **Run ci on the branch before merging.** GitHub starts no workflow for a push made with a workflow's own token, so the pull request comes without checks: Actions › ci › Run workflow on `downloader/ytdlp-pin`, or `gh workflow run ci.yml --ref downloader/ytdlp-pin`. Read yt-dlp's release notes too: if they ask for a newer QuickJS, pin it as well (below), in its own pull request.
- **Once, in the repository's settings:** Settings › Actions › General › Workflow permissions › **Allow GitHub Actions to create and approve pull requests**. Without it GitHub refuses the pull request, and the run fails with a link to open it by hand.
- Forks don't run it.

Once merged, the next release carries the new yt-dlp. A copy with the Downloader on checks its files at start, finds that yt-dlp no longer matches, and downloads the new one, once (23.6 MB for 2026.10.26); the other files stay. The add-on's `tag` doesn't change, since yt-dlp comes from its own release.

## QuickJS-ng, by hand

Run the QuickJS command below when yt-dlp needs a newer qjs.exe. The script verifies its release digest against the downloaded bytes.

```sh
python3 tools/pin_ytdlp.py --check            # is there a newer yt-dlp? changes nothing
python3 tools/pin_ytdlp.py                    # pin it in addons.rs
python3 tools/pin_ytdlp.py --quickjs --check  # the same for QuickJS-ng
python3 tools/pin_ytdlp.py --quickjs
```

`GH_TOKEN` raises the GitHub API's rate limit (`GH_TOKEN=$(gh auth token) python3 tools/pin_ytdlp.py --check`). Pin ffmpeg.exe by hand when the new add-on release is ready.
