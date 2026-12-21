# Tiến độ fork Oyenza Studio

- Branch phát triển: `store-fork`
- Nền upstream: 0.2.33 (`f923df3`)
- Mốc trước đợt sửa: `e3c886f` — Dock phase 1. Mốc tích hợp Phase 2: `4370841` (đã push).
- Mục tiêu: notch Oyenza ở trên, taskbar có chức năng như PixelPerch ở dưới, dùng chung cấu hình và các trang của Oyenza.
- Tham khảo: [PixelPerch](https://github.com/Rover1218/PixelPerch), MIT. Những module tray, phím Win+1–9, import pin Explorer và Jump List được chuyển/adapt có ghi bản quyền trong `THIRD-PARTY-NOTICES.txt`.

## Đã sửa trong đợt này

### Notch

- Bố cục mặc định cho Classic, Oyen, Glass, Pill, Diorama, Minimal, Sakura: Oyen bên trái, đồng hồ giữa, audio visualizer bên phải khi phát nhạc, thời tiết bên phải lúc idle. Lyrics vẫn có ở trang Music. Các idle style đặc biệt (Hidden, Eyes, Minimal và Diorama artwork theo lựa chọn Status) vẫn có thể chọn lại.
- Cấu hình cũ được migrate một lần sang idle Clock (trừ Hidden), game detection Normal thay cho Strict, bật game readout nếu đang dùng tổ hợp mặc định cũ Hide fullscreen / game readout off. Bản cài mới mặc định bật game readout và giữ island hiện trên các app fullscreen thông thường.
- Game detection dựa vào foreground/fullscreen, thư mục cài game, Windows GameConfigStore và module của game engine. Có danh sách loại trừ browser, media player, Office, ứng dụng chat, game launcher và Windows Shell. Kiểm tra cả game windowed/borderless. FPS/ETW chỉ mở khi thực sự cần. Bỏ dwell 1,2 giây trước đây có thể không đánh thức frame để kích hoạt game mode.
- Bỏ tab Discord và worker kết nối bot. API cũ yêu cầu tạo bot, cấp quyền server và ghép Discord user ID; không có triển khai tương đương đơn giản trong app hiện tại. File token cũ không còn được đọc.
- Alt+Space mở Search trên notch Oyenza và focus ô nhập. Search có ứng dụng, Settings, đường dẫn file, lịch sử mở gần đây trong phiên và truy vấn Windows Search index trên worker theo nhu cầu.
- Volume/Network/Quick settings trên taskbar mở trang Control của Oyenza. Worker Control chỉ khởi tạo khi tương tác và kết thúc sau một khoảng không có lệnh.
- Weather giữ vị trí Hà Đông/Hà Nội của fork, chỉ fetch khi nội dung cần hiển thị và không trong trạng thái lock/display off/battery saver.

### Taskbar

- Mục Settings > Taskbar riêng. Dock vẫn tắt mặc định. Bật Enable dock để xem dock cùng taskbar Windows; bật Replace Windows taskbar để thay thế Explorer.
- Vị trí Auto/Bottom/Top/Left/Right; tất cả màn hình, màn hình chính hoặc màn hình island; lọc app theo màn hình.
- Floating/sát cạnh, fit/full width, vertical alignment, icon size/scale, gap, opacity, accent theo theme, animation speed và magnification hữu hạn.
- App pinned/running/all; group theo AppUserModelID hoặc executable; indicator running/active; click open/activate/minimize/restore, pin/unpin, kéo sắp xếp app và các nút status/tray.
- Auto-hide Never/Maximized/Always; ẩn fullscreen; khôi phục sau lock/display off; tùy chọn giữ work area với Windows AppBar khi thay taskbar và auto-hide off.
- Start/Win+X, Search, Volume (wheel), microphone settings, network và tốc độ mạng, battery, Quick settings, ngôn ngữ bàn phím, đồng hồ/ngày, Show desktop. Win+1–9 và Win+Shift+1–9 khi thay taskbar.
- Context menu có Open new window, pin/unpin, close windows, Jump List Recent/Frequent/Pinned/Tasks và nhóm custom từ Windows destination files, Task Manager, Settings, Disable dock/restore taskbar, Quit. Jump List được đọc theo yêu cầu và có giới hạn kích thước/thời gian; action được mở qua shell link, PIDL hoặc packaged app activation.
- Phase 3: Glass blur bằng Windows compositor host backdrop, có công tắc riêng, fallback translucent khi không khởi tạo được. Không copy màn hình hoặc chạy CPU blur.
- Phase 3: import `Taskband\Favorites` theo thứ tự Windows, nhận `shell:AppsFolder` (Store/UWP), lấy icon/nhãn từ Windows Shell và đồng bộ thay đổi pin qua registry notification. Giữ thứ tự do người dùng kéo trên dock, pin riêng và unpin riêng; tắt được Sync Windows pins.
- Native DWM live preview khi hover, tối đa 6 cửa sổ một nhóm; click focus, right-click đóng cửa sổ.
- File drop lên ứng dụng và drop shortcut/exe vào khoảng trống để pin.
- Tray receiver chuyển tiếp các thông điệp Shell_NotifyIcon tới Explorer, hiển thị icon promoted và overflow, click callback, Primary/All/Off, lấy lại icon có sẵn theo nhu cầu.
- Badge đếm notification Windows theo notification ID và AppUserModelID/tên app, cập nhật khi thêm hoặc gỡ thông báo; cần package identity và quyền notification.
- Thay taskbar Windows có lưu trạng thái auto-hide gốc, hook Explorer, khôi phục khi tắt/thoát, watchdog ngủ trên process handle để phục hồi khi crash và phục hồi marker ở lần chạy sau. Nếu dock không tạo được khi đang thay taskbar, Explorer được trả lại.

### Gói cài notification

- Workflow `store.yml` tạo artifact `oyenza-studio-notifications-setup` chứa `Oyenza-Studio-Notifications-Setup.exe`. Installer bọc signed MSIX, certificate public và quy trình cài tự động để chạy bằng double-click.
- Windows vẫn cần package identity, certificate trust (UAC cho test certificate) và quyền Notification Listener. Bản portable `poni.exe` thường chỉ có thể đọc thông báo nếu có package identity phù hợp.
- Artifact test-copy và Store MSIX vẫn được giữ. Có thêm cờ cập nhật cùng phiên bản khi cài lại gói test.

## Kiểm thử

- Rust Windows GNU target đã được cài trên Linux. `cargo check --locked -p poni --tests --target x86_64-pc-windows-gnu` đã qua lượt kiểm tra cuối (63 cảnh báo dead-code/unused sẵn có và một số helper chưa dùng; không có lỗi compile).
- Unit test các crate `poni-core`, `studio-usage`, `studio-diorama` đã chạy trên Linux. Lượt cuối: 589 + 21 + 220 = 830 pass, 1 ignored, 0 fail.
- `tools/ci-preview-fork.ps1` sửa lỗi Add-Type thiếu `using System;`, được chỉnh lại để dùng profile và shortcut fixture riêng trong thư mục output; có xác nhận cửa sổ dock được tạo. Không ghi đè pin taskbar Windows hoặc settings Oyenza thật của người dùng.
- GitHub Actions tại commit `4370841`: [ci](https://github.com/ryuhasba67/oyenza-studio/actions/runs/50781021759) đã tạo artifact `poni-exe` (~4.42 MB ZIP); [store](https://github.com/ryuhasba67/oyenza-studio/actions/runs/50781022051) thành công, packaged self-test exit 0, đã tạo artifact `oyenza-studio-notifications-setup` (~6.07 MB ZIP) và test-copy/MSIX.
- Unit tests Windows tại `4370841`: 382 pass, 12 fail, 12 ignored. Đã đọc log và sửa assertion lỗi do thứ tự tab Home/Control, Discord bị bỏ, default Game Mode và Diorama Clock/Status trong Phase 3. Lần CI mới sẽ kiểm chứng lại.
- CI trước đợt sửa (`e3c886f`) báo download 3.39 MB vượt 3.36 MB, RAM working set idle 57.3 MiB vượt 55 MiB. Giữ nguyên budget để tiếp tục đo. Workflow installer giờ upload artifact trước khi weight check, nên bản build vẫn tải được khi check chi phí báo lỗi.
- Chưa kiểm thử GUI, Explorer, DWM blur, Win+ keys, notification installer sạch hoặc game thật trên máy Windows của người dùng. Các kết quả CI khác với kiểm thử desktop thật; làm một lượt sau khi clone theo yêu cầu.

## Cần kiểm chứng/hoàn thiện trong lượt Windows

- Kiểm thử toàn bộ Taskbar Settings, nhiều màn hình/DPI, pin và running order, preview, auto-hide, Explorer restart, recovery sau kill/crash, appbar work area, tray callbacks, badges và file drop.
- Kiểm thử Alt+Space, file search index, Control, media playing/paused, idle weather, toàn bộ theme và game thực tế (fullscreen/windowed/borderless; browser/video fullscreen).
- Kiểm thử cài `Oyenza-Studio-Notifications-Setup.exe` sạch và cập nhật bản test cũ, cấp quyền đọc thông báo rồi gửi thử WhatsApp/Telegram.
- Glass host backdrop, Jump List custom/pinned và đồng bộ pin đã có code trong Phase 3. Cần xác nhận trên Windows thật vì phụ thuộc behavior Explorer, phiên bản Windows, DWM, danh sách Jump List và ứng dụng Store cụ thể. Preview/overflow/menu dùng giao diện Oyenza và các cửa sổ/menu Win32 hiện tại. Các app elevated có thể cần kiểm tra riêng.
- Theo `AGENTS.md`, đo CPU cycles, RAM at rest và installer size sau khi có Windows build. Không thêm crate mới. Các timer mới chỉ chạy trên sự kiện, hover ngắn, hoặc khi người dùng bật hiển thị network speed và đang nhìn thấy dock. Tray/Win+keys/work-area/watchdog chỉ tồn tại khi tính năng liên quan được bật.

## Git

Commit `4370841` đã push theo xác nhận của người dùng. Phase 3 sẽ được commit/push tiếp lên `store-fork`; không tag, merge hoặc release. Khi gần giới hạn phiên, ghi lại tiến độ và dừng; người dùng sẽ chuyển máy để tiếp tục thủ công. Không tạo automation tự tiếp tục.

## Tải build từ GitHub Actions

Mỗi push lên `store-fork` tự kích hoạt `ci` và `store`. Chọn đúng run theo SHA mới nhất trên [Actions](https://github.com/ryuhasba67/oyenza-studio/actions), kéo xuống Artifacts:

- `poni-exe`: file EXE Windows thường.
- `oyenza-studio-setup`: installer Windows NSIS và portable ZIP.
- `oyenza-studio-notifications-setup`: EXE installer chứa signed MSIX, dành cho bản cần đọc notification Windows.
- `oyenza-studio-test-copy`: MSIX đã ký thử nghiệm và script cài/gỡ thủ công nếu cần.
