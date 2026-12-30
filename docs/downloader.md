# The Downloader add-on

The Downloader saves the video or the sound of a link you paste. It's an add-on, off until you switch it on in Add-ons (the "+" at the end of the tab row); then a **Downloads** tab shows. Paste a link, pick **Video** or **Sound** and click **Download**. Each download gets a row with its progress and **Stop** (**Cancel** while it waits its turn, which takes it off the list), then **Open** and **Show in folder** once it's done. While something downloads, the closed island shows its progress in a small pill.

The Microsoft Store build doesn't offer it.

It's part of Studio Pro: it switches on, and its tools download, only for an Oyenza account the Oyenza server says has Pro. Signed out or without Pro, its row in Add-ons stays off and says what's missing.

[yt-dlp](https://github.com/yt-dlp/yt-dlp) does the work. This page says what the add-on downloads, what runs and when, what goes online, and how yt-dlp is kept up to date.

## What switching it on downloads

| File | Size | What it is |
|---|---|---|
| `yt-dlp.exe` | 23.6 MB | yt-dlp 2026.10.26, which reads the link and downloads the video or sound. From yt-dlp's own release on GitHub, unchanged. |
| `qjs.exe` | 2.2 MB | [QuickJS-ng](https://github.com/quickjs-ng/quickjs) 0.17.0, a small JavaScript engine that yt-dlp runs for YouTube. From QuickJS-ng's own release on GitHub, unchanged. |
| `ffmpeg.exe` | a few MB | A minimal [FFmpeg](https://ffmpeg.org) that joins a video's picture and sound into one file. Our own build, made by `tools/build-ffmpeg-min.sh` ([FFMPEG.md](../addons/downloader/FFMPEG.md)), on this project's `addon-downloader-1` pre-release. |
| `NOTICE.txt` | 33 KB | Where each one comes from, and their licenses ([addons/downloader/NOTICE.txt](../addons/downloader/NOTICE.txt)). On the same pre-release. |

Windows stores the tools in `%LOCALAPPDATA%\Poni\addons\downloader\`. The app checks file sizes and SHA-256 against its pins and deletes the files when you turn the add-on off.

## What runs, and when

Nothing runs at rest. With the add-on on and nothing downloading, it has no program, thread or timer going.

- **A download** starts one `yt-dlp.exe`, without a window, at below normal priority. yt-dlp starts `qjs.exe` when YouTube's JavaScript needs answering, and `ffmpeg.exe` to join the picture and the sound once both are in. They all end when the download does.
- **Two at a time:** a third download waits for a free place (`poni_core::downloads::AT_ONCE`).
- **Stop** ends a download's programs at once, and so does quitting Oyenza Studio: each yt-dlp runs in a Windows job object, which ends it with everything it started.
- **The progress** comes from yt-dlp's own lines, five a second at most, read by one thread per running download, which ends with it. A YouTube link first reads **Solving YouTube's puzzle** while QuickJS answers YouTube's JavaScript: seconds, and longer for a YouTube player it hasn't seen before.

## Where the files go

Finished files go to your Downloads folder, and onto the Shelf. **Open** opens a file in its app, and **Show in folder** shows it in File Explorer. The Downloads tab's list is kept in memory only: it's empty after a restart, and the links you pasted aren't saved.

## What goes online

- **The site of the link you paste.** yt-dlp asks it for the page, then downloads the video or sound from wherever that site keeps it. The requests go straight from your PC to the site, as your browser's would.
- **github.com, for the tools:** when you switch the add-on on, and when an Oyenza Studio release pins new ones.
- **api.oyenza.app, whether your account has Pro:** with the add-on on, once the sign-in is there (at start, or as you sign in), and when Add-ons opens. The request carries this PC's Oyenza key and nothing about your downloads; the answer is a yes or a no.
- **Nothing else.** Nothing about what you download goes to us or to anyone but that site. yt-dlp doesn't get your browser's cookies or sign-ins.

## How yt-dlp is kept up to date

Sites change, and yt-dlp follows them with new versions. Here it's updated with Oyenza Studio: each release pins one yt-dlp, one QuickJS-ng and one FFmpeg, by size and SHA-256, in `poni_core::addons::DOWNLOADER_WINDOWS` and `DOWNLOADER_MAC` (the same versions on both), and yt-dlp never updates itself. When a release pins new ones, PCs with the add-on on download them once that release starts, and the old ones are deleted. A site that changed and stopped working works again with the first release that pins a yt-dlp that reads it.

See [Downloader pins](downloader-pins.md) to update yt-dlp and QuickJS. Follow [the FFmpeg build instructions](../addons/downloader/FFMPEG.md) when replacing ffmpeg.exe.

## What you download is up to you

The Downloader saves what a site already plays for you, and what you save with it is your responsibility. Download only what you have the right to keep, such as your own videos or ones under an open license, and respect copyright and each site's terms. It can't save what a site protects with DRM, and it doesn't try.
