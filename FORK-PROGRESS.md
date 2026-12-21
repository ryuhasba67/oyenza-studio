# Tiến độ fork Oyenza Studio

- Branch phát triển: `store-fork`
- Nền upstream: 0.2.33 (`f923df3`)
- Mốc trước đợt sửa: `e3c886f` — Dock phase 1
- Mục tiêu: notch Oyenza ở trên, taskbar có chức năng như PixelPerch ở dưới, dùng chung cấu hình và các trang của Oyenza.
- Tham khảo: [PixelPerch](https://github.com/Rover1218/PixelPerch), MIT. Những module tray và phím Win+1–9 được chuyển/adapt có ghi bản quyền trong `THIRD-PARTY-NOTICES.txt`.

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
- Context menu có Open new window, pin/unpin, close windows, danh sách Recent/Frequent qua Jump List API, Task Manager, Settings, Disable dock/restore taskbar, Quit.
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
- `tools/ci-preview-fork.ps1` được chỉnh lại để dùng profile và shortcut fixture riêng trong thư mục output; có xác nhận cửa sổ dock được tạo. Không ghi đè pin taskbar Windows hoặc settings Oyenza thật của người dùng.
- Chưa chạy GUI, DWM, Explorer, Win+ keys, package installation hay game thật trên Windows. Chưa build `poni.exe` phát hành/installer thực tế. Theo kế hoạch của người dùng, kiểm thử này sẽ thực hiện trên máy Windows sau khi clone bản code được duyệt.

## Cần kiểm chứng/hoàn thiện trong lượt Windows

- Kiểm thử toàn bộ Taskbar Settings, nhiều màn hình/DPI, pin và running order, preview, auto-hide, Explorer restart, recovery sau kill/crash, appbar work area, tray callbacks, badges và file drop.
- Kiểm thử Alt+Space, file search index, Control, media playing/paused, idle weather, toàn bộ theme và game thực tế (fullscreen/windowed/borderless; browser/video fullscreen).
- Kiểm thử cài `Oyenza-Studio-Notifications-Setup.exe` sạch và cập nhật bản test cũ, cấp quyền đọc thông báo rồi gửi thử WhatsApp/Telegram.
- Mức parity còn khác PixelPerch: dock dùng nền translucent và accent (chưa có blur compositor thực sự); Jump List hiện hỗ trợ Recent/Frequent, chưa parse custom tasks/pinned destinations; cửa sổ preview và overflow UI là triển khai đơn giản; việc import đầy đủ thứ tự và pin Store app từ Explorer cần kiểm chứng. Một số hành vi shell và icon app elevated cần kiểm thử riêng.
- Theo `AGENTS.md`, đo CPU cycles, RAM at rest và installer size sau khi có Windows build. Không thêm crate mới. Các timer mới chỉ chạy trên sự kiện, hover ngắn, hoặc khi người dùng bật hiển thị network speed và đang nhìn thấy dock. Tray/Win+keys/work-area/watchdog chỉ tồn tại khi tính năng liên quan được bật.

## Git

Chưa commit, push, tag hoặc release. Đợi người dùng xác nhận commit/push branch `store-fork`.
