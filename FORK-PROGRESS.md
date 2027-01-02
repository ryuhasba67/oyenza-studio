# Tiến độ fork Oyenza Studio

## Bàn giao hiện tại · 03/01/2027

**Windows x64 [0.2.50](https://github.com/ryuhasba67/oyenza-studio/releases/tag/v0.2.50) · Đã phát hành ổn định.** Nhánh `fix/tray-empty-slot` từ `bdba49e`, mã `654fc31` đã nhập vào `latest`. [Gói Windows](builds/0.2.50/) tại `78e31e0` và [ghi chú](docs/release-notes/v0.2.50.md). Đã kiểm tra bản tải lại và EXE, ZIP trong Products. Giữ nguyên MSIX đang chạy.

**Tiếp theo** thử nâng cấp MSIX, kéo thả sau khi Discord thoát rồi mở lại, menu ứng dụng bên ngoài và phím tắt vật lý trên nhiều màn hình.

### Bản đã phát hành trước đó

**Windows x64 [0.2.49](https://github.com/ryuhasba67/oyenza-studio/releases/tag/v0.2.49) · Đã phát hành ổn định.** Đã nhập `fix/hidden-items-context` vào `latest`. Mã sửa `c0af1c1`, tag `v0.2.49` tại `342ebea`, [gói Windows](builds/0.2.49/) tại `b9c8a9f`. [Ghi chú](docs/release-notes/v0.2.49.md). Đã cập nhật EXE và ZIP trong `D:\Suihm\Products\Oyenza`. Giữ nguyên bản MSIX đang chạy.

**Thử tiếp** nâng cấp MSIX, menu và menu con của Discord, Vanguard bằng chuột thật, Esc khi menu có tiêu điểm, tự ẩn và nhiều màn hình.

### Bản trước · 0.2.48

**Windows x64 0.2.48 · Đã đóng gói để phát hành.** Nhánh `latest` cục bộ, mã `5929669`, tag `v0.2.48` tại `ea45584` kèm [ghi chú](docs/release-notes/v0.2.48.md), [gói Windows](builds/0.2.48/) tại `dcdece8`. Chưa xác minh phát hành công khai. Khi chuẩn bị, GitHub và Products vẫn là 0.2.45.

**Bước tiếp theo** kiểm tra trạng thái GitHub. Nếu chưa đăng, chạy `D:\Suihm\Publish-Oyenza-0.2.48.cmd` bằng tài khoản Windows đã đăng nhập GitHub. Sau khi xác minh các tệp tải về, chương trình cập nhật Products. Kiểm tra Noti và Win+N trên bản cài. Chỉ bấm Clear all khi sẵn sàng xóa toàn bộ thông báo Windows.

### Bản ổn định · 02/01/2027

**Windows x64 [0.2.45](https://github.com/ryuhasba67/oyenza-studio/releases/tag/v0.2.45) · Đã phát hành ổn định.** Nhánh `fix/confirm-close-preview-intent` từ `d484d03`, mã `8ac9b58` đã nhập vào `latest`. [Gói Windows](builds/0.2.45/) · [Ghi chú](docs/release-notes/v0.2.45.md). Bao gồm giao diện 0.2.44 và ba sửa lỗi Taskbar, Alt+Tab và Start. Đã cập nhật Products.

**Tiếp theo** kiểm tra bằng chuột thật với cửa sổ game và trình duyệt, hộp thoại lưu của trình soạn thảo, đổi biểu tượng lối tắt qua Explorer và cập nhật từ bản cài 0.2.43.

### Bản trước · 02/01/2027

**Windows x64 0.2.44 · Xem trước trên Taskbar.** Nhánh `fix/taskbar-preview-motion` từ `70ee45c`, mã `e9d8027` đã nhập vào `latest` cục bộ. [Gói Windows](builds/0.2.44/) · [Ghi chú](docs/release-notes/v0.2.44.md). Đã cập nhật EXE và ZIP tại `D:\Suihm\Products\Oyenza`. Chưa cài đè hoặc phát hành lên mạng.

**Bản công khai [0.2.43](https://github.com/ryuhasba67/oyenza-studio/releases/tag/v0.2.43).** Đã xác minh tag `v0.2.43` trỏ tới `9ca0ef4`, nhánh từ xa tại `70ee45c` và [ba tệp phát hành](builds/0.2.43/). [Ghi chú](docs/release-notes/v0.2.43.md).

**Tiếp theo** thử chuột thật trên desktop, chuyển nhanh giữa preview của game, trình duyệt và nhóm nhiều cửa sổ. Thử lại chuyển sảnh, vào trận, Alt+Tab, FPS và bộ kiểm thử Windows ngoài sandbox.

### Bản công khai trước đó · 01/01/2027

**Windows x64 0.2.42 · đã phát hành.** Nhánh `fix/notch-only-notifications` từ `latest` tại `e04831a`, mã `4372b1c`. [Setup, Portable và SHA-256](builds/0.2.42/) · [Ghi chú](docs/release-notes/v0.2.42.md).

Đã phát hành [v0.2.42](https://github.com/ryuhasba67/oyenza-studio/releases/tag/v0.2.42) trên GitHub cá nhân. Tag trỏ tới `4372b1c`. Hai gói và SHA-256 nằm trong `latest` tại `ce6ad15`.

**Còn cần thử** mở thẻ thông báo thật, giữ trạng thái Clear sau khi mở lại, sao chép từ ứng dụng khác, ghim sau khởi động lại, ghép nối và truyền tệp thật, khôi phục Settings và tài nguyên lúc nghỉ.

### Phạm vi đã chốt

- Fork cá nhân chỉ dành cho Windows. Giữ các theme, thiết lập và dữ liệu người dùng. Không thêm xem trước theme trực tiếp hoặc cấu hình riêng từng màn hình. Vẫn kiểm tra nhiều màn hình với cấu hình chung.
- Search dành cho tìm và mở. Không đưa chức năng gỡ ứng dụng trở lại. Giữ tìm kiếm ứng dụng portable, tệp và Settings.
- Ưu tiên chuyển động mượt, có ý nghĩa, dừng khi ổn định. Xem quy ước tương tác, kiểm thử và ghi công trong [AGENTS.md](AGENTS.md).
- Mỗi dấu [x] ghi nhận đúng bước đã thực hiện. Kiểm thử Windows, đo hiệu năng và phát hành là các bước riêng.

## Lộ trình Windows 0.2.34–0.2.50

### 0.2.34 · Ổn định, phản hồi giao diện và cập nhật riêng · đã phát hành

- [x] Bỏ nút, hộp xác nhận và lệnh gỡ ứng dụng của Search. Toàn bộ dòng mở kết quả, giữ phím ↑, ↓ và Enter.
- [x] Thêm phản hồi nhấn, giữ, nhả và rê chuột cho các thành phần liệt kê trong nhật ký bên dưới. Giữ nguyên vùng bấm.
- [x] Thiết kế lại viền taskbar Kuromi với đầu lâu hồng, cánh dơi tím, tim và sao. Tự thu gọn theo chiều dài thanh và khoảng hở mép trên.
- [x] Gộp hai đoạn MIT giống nhau của phần dock dưới tên Oyenza Studio. Giữ hai dòng bản quyền và đưa nội dung thủ công lên trước vùng tự sinh. Kiểm tra notices đạt.
- [ ] Kiểm tra giao diện trên Windows thật, gồm cả các thành phần vẽ riêng ở Start, menu, Alt+Tab và khay hệ thống. Rà nốt phản hồi, tooltip và luồng bàn phím.
- [x] Làm mới ứng dụng Shell khi cài/gỡ và kết quả tệp khi tìm lại cùng từ khóa. Ưu tiên sự kiện hoặc khi mở Search, tránh quét nền.
- [x] Loại bỏ phần riêng cho macOS trong mã, phụ thuộc, cấu hình và workflow của fork. Giữ phần dùng chung.
- [x] Dùng phiên bản 0.x.y cho Cargo, CI, Setup và Portable. Metadata số Windows và MSIX thêm .0. Kiểm tra định danh, thông báo, giấy phép và cùng `poni.exe` khi đóng gói.
- [x] Chỉ kiểm tra GitHub Releases của `ryuhasba67/oyenza-studio`. Tự kiểm tra sau khi mở rồi mỗi 6 giờ, báo trên đảo một lần mỗi phiên bản. Cho phép kiểm tra thủ công và tùy chọn tự tải trong About. Luôn đợi người dùng bấm Install now.
- [x] Chọn Setup cho MSIX, ZIP cho Portable. Từ chối thiếu gói hoặc sai SHA-256. Portable thay tệp tại chỗ, có hoàn tác nếu lỗi.
- [x] 0.2.37 dùng đường dẫn LocalCache thật khi tải và mở Setup. Xác minh và giữ tệp đến khi khởi chạy. Có Show file sau khi tải. Đã thử mở và đóng trình cài đặt mà không thay ứng dụng.
- [ ] Thử hai đường nâng cấp riêng trên Windows, gồm hủy, thiếu gói, mất mạng, cấp quyền chứng chỉ, lưu thiết lập, ghim ứng dụng và mở lại. Kiểm tra quyền đọc thông báo của MSIX.
- [x] Kiểm thử nâng cấp R30 tự động trên Windows cho cả hai gói. Đóng gói x64, xác minh và lưu Setup, Portable và SHA256SUMS.txt dưới `builds/0.2.34/`. Phát hành và kiểm tra API công khai.
- [ ] Rà cảnh báo và xử lý các bước CI chưa đạt trong nhật ký.

### 0.2.35 · Phông chữ và hiệu năng

- [x] Gỡ phiên âm và từ điển tiếng Nhật cùng hai workflow liên quan ở nhánh cục bộ. Giữ lời gốc, phiên âm tiếng Hàn và tiếng Trung.
- [x] Giữ Outfit mặc định và System từ Windows. Chuyển Itim, Mali, Pangolin, Bellota, Patrick Hand, Dancing Script và Pacifico sang gói tùy chọn.
- [x] Tải khi chọn lần đầu, kiểm tra kích thước, SHA-256, giấy phép và tiếng Việt. Lưu ngoại tuyến, cho phép xóa, về Outfit nếu gặp lỗi. Bảo toàn cấu hình cũ.
- [x] Giảm số lần vẽ khi nghỉ, dùng chung nhịp cho Aura và hiệu ứng mùa, tạm dừng trang trí theo thiết lập chuyển động, tối ưu bộ nhớ đệm ảnh.
- [ ] Đo lại thời gian khởi động, RAM, CPU theo chu kỳ, GPU và số lần đánh thức trên Windows. Kiểm tra taskbar, Aura và các hiệu ứng ở 60/120/144/240 Hz.
- [ ] So sánh với R30 và `tools/weight-budget.json`. Mục tiêu Setup ≤ 3,36 MB, Portable khoảng 3,3 MB, working set nghỉ ≤ 55 MiB, private ≤ 21 MiB, CPU ≤ 3 triệu chu kỳ/s và ≤ 12 lần đánh thức/s. Ghi rõ loại installer khi so sánh.

### 0.2.36 · Search và Start

- [x] Tìm tiếng Việt không dấu trong Search và Start, kể cả đ/Đ.
- [ ] Kiểm tra thứ tự khớp chính xác và tiền tố, lựa chọn theo đích khi kết quả về muộn, ứng dụng portable và bàn phím trên Windows.
- [x] Đổi tên, đổi icon thư mục Start bằng chuột và bàn phím.
- [x] Kéo thả, sắp xếp, thêm và lấy ứng dụng ra khỏi thư mục. Hủy khi thả ngoài cửa sổ.
- [ ] Chạy lại bài tương tác Start trên Windows ở 100/125/150/200% DPI, gồm đổi thứ tự và khôi phục thư mục sau lưu.

### 0.2.37 · Tiết kiệm tài nguyên tự động

- [x] Thêm công tắc tự động. Giảm hiệu ứng khi dùng pin, dừng trang trí liên tục khi tiết kiệm pin, ưu tiên game và giữ Game Overlay.
- [x] Tận dụng tín hiệu nguồn, game, khóa và màn hình hiện có để tạm dừng và khôi phục hiệu ứng.
- [ ] Kiểm tra trên Windows khi rút sạc, cắm lại, khóa máy, tắt màn hình, vào và thoát game. Đo độ phản hồi chuột và bàn phím.

### 0.2.38 · Settings và sao lưu

- [x] Gom nhóm General, Appearance, Island, Taskbar, Shortcuts, Performance, Backup & Restore và About. Thêm tìm kiếm cài đặt, thống nhất khoảng cách, icon và tooltip.
- [x] Xuất/nhập JSON gồm theme, Aura, font, thứ tự tab, bố cục, ghim taskbar và Start, thư mục, phím tắt và hiệu năng. Kiểm tra dữ liệu và sao lưu cấu hình hiện tại trước khi ghi đè. Loại trừ đăng nhập, clipboard và dữ liệu riêng tư.
- [x] 0.2.36 cho chọn đích Export, hiển thị đường dẫn và hỗ trợ mở lại bản sao MSIX. Đã thử lưu, mở, hủy bằng mô phỏng và khôi phục tệp 0.2.35 trong thư mục tạm.
- [ ] Kiểm tra trực tiếp Ctrl+F, Esc, cuộn, tooltip, hộp chọn tệp và khôi phục bố cục trên cả hai loại gói Windows. Xác nhận không mất cài đặt khi hủy hoặc khi tệp bị hỏng.

### 0.2.39 · Kiểm thử bản ổn định

- [x] Sửa lỗi taskbar hiện trong game khi chạm mép, Alt+Tab nhanh chọn sai cửa sổ và thanh trượt phản hồi chậm. Kiểm tra mô phỏng trên Windows, kể cả đổi hướng, mất quyền nhận chuột và nhả ngoài vùng bấm.
- [x] 18 lỗi kết nối, HTTP và DPAPI của lần chạy trước đã qua trong bộ kiểm thử mặc định trên máy này. Vẫn cần thử ghép nối thật và khởi động lại.
- [ ] Thử thêm Alt+Tab nhanh bằng phím thật giữa game, cửa sổ luôn trên cùng và ứng dụng thu nhỏ. Đánh giá trực tiếp âm lượng, mixer, tua nhạc và màu Aura khi kéo nhanh.
- [x] 0.2.38 mô phỏng Alt+Enter, mất topmost, khóa và mở lại, đổi hướng trượt và kiểm tra vùng nhận chuột taskbar. Đã thử nút ẩn notch, rê mở lại và giữ ghim trong bản Portable.
- [ ] Thử bằng chuột thật với game cửa sổ không viền, fullscreen độc quyền, Alt+Enter liên tục và hai màn hình thật. Kiểm tra cả khi giữ và khi thay taskbar Explorer.

- [x] Gom năm commit từ 0.2.35 đến 0.2.38 trên nhánh thử riêng `feature/settings-backup` để kiểm tra trên Windows thật.
- [x] Bài thử Settings bằng bộ dựng phần mềm ở 100/125/150/200% DPI đã chạy đạt trên Windows với thao tác mô phỏng.
- [x] 0.2.36 đã kiểm tra đổi màu Taskbar và Start đang mở theo 10 theme ở 12 chế độ màu và tắt Follow theme bằng cửa sổ thử ẩn.
- [x] Thêm ghim và bỏ ghim văn bản, ảnh trên Clipboard của notch. Kiểm tra giao diện, định dạng tệp, đọc lại dữ liệu mẫu, không nhận kết quả cũ và tạo gói dán Windows.
- [ ] Kiểm tra ghim với DPAPI thật sau khi xóa lịch sử, tắt máy và mở lại. Kiểm tra dán sang ứng dụng khác và bỏ ghim. Chạy lại 18 bài còn lỗi bên ngoài sandbox.

- [ ] Kiểm tra phục hồi taskbar khi Explorer khởi động lại hoặc Oyenza gặp sự cố. Thử Alt+Tab, Win+V, Win+X, Alt+Space, game toàn màn hình và nhiều màn hình dùng chung cấu hình.
- [ ] Kiểm tra 100/125/150/200% DPI, GPU và dựng hình phần mềm, cài mới, nâng cấp từ R30, bảo toàn dữ liệu và quyền thông báo.
- [ ] So sánh CPU, RAM, GPU và dung lượng với R30. Hoàn thiện Setup, Portable, SHA-256 và nhật ký. Chỉ đẩy mã hoặc phát hành khi được yêu cầu.

### 0.2.40 · Noti và cập nhật khi đang mở

- [x] Giữ ong Honey cạnh lịch, rút ngắn Noti, cuộn lịch sử, Clear riêng Oyenza, chọn thẻ Windows theo nội dung và ứng dụng gửi.
- [x] Công bố 0.2.40 là bản ổn định mới nhất và tải lại cả ba tệp công khai để đối chiếu SHA-256.
- [x] Cập nhật Clipboard, Recommended, Search và Control theo sự kiện. Tôn trọng trình mở thư mục mặc định, giữ chọn tệp cho Explorer.
- [ ] Nâng cấp bản đang dùng rồi kiểm tra ứng dụng gửi thật, quyền truy cập, Clear sau khi khởi động lại, dán từ cửa sổ khác, thiết bị thật và mở vị trí tệp bằng Arke.

### 0.2.41 · Thu gọn banner trùng và mở thông báo

- [x] Bỏ thao tác bật tắt Win+N. Đối chiếu tên và giờ hoàn tất trong hàng đợi SuDM, mở thư mục chứa tệp. Với ứng dụng khác, chỉ mở mục đã xác nhận trong AppsFolder.
- [x] Sau khi vẽ thông báo trên notch, thử thu gọn banner khớp ứng dụng, tiêu đề và nội dung. Kiểm tra lại ID và nội dung qua listener. Không thay đổi thiết lập Windows hoặc xóa lịch sử.
- [x] Đã thử nút thu gọn bằng thông báo PowerShell mẫu trên Windows. Đã thử mở thư mục tải bằng Arke.
- [x] Phát hành 0.2.41 trên GitHub cá nhân và đối chiếu cả ba tệp tải công khai.
- [ ] Cài Setup 0.2.41 rồi thử trực tiếp Telegram, SuDM và ứng dụng khác, gồm nhiều tin liên tiếp, toàn màn hình và tắt từng ứng dụng trong Noti. Thử lại Clear sau khi khởi động lại.

### 0.2.42 · Chỉ hiện thông báo trên notch

- [x] Thêm Only on notch mặc định bật. Áp dụng ShowBanner theo nguồn Windows có thiết lập sẵn khi listener hoạt động. Khôi phục giá trị cũ hoặc trạng thái mặc định khi ngừng hiển thị trên notch. Giữ nguyên âm thanh, lịch sử và các nguồn đã tắt.
- [x] Lấy listener mới trong luồng WinRT đọc lịch sử để tránh lỗi 0x8001010E. Giới hạn phần registry dùng chung trong MSIX ở thiết lập thông báo của người dùng.
- [x] Đã nâng cấp 0.2.41 lên 0.2.42, kiểm tra thông báo mẫu, thoát và mở lại trên Windows 11.
- [x] Phát hành 0.2.42 trên GitHub cá nhân và đối chiếu cả ba tệp tải công khai.
- [ ] Thử thông báo thật từ Telegram, NVIDIA và SuDM, app mới đăng ký lần đầu, game, khóa máy, đổi quyền và bật tắt nguồn khi đang dùng.

### 0.2.43 · Tên ứng dụng, biểu tượng và Game Mode

- [x] Taskbar và Start đọc mô tả của EXE khi có. Ưu tiên icon riêng của shortcut, giữ tên shortcut, đích khởi chạy và tham số.
- [x] Chỉ xét game khi cửa sổ đang được chọn phủ toàn màn hình của notch. Loại Riot Client và sảnh League kể cả khi chọn Any. Giữ nhận diện game toàn màn hình không viền.
- [x] Kiểm thử logic, dữ liệu Riot cục bộ, kết xuất cửa sổ ẩn và đóng gói Windows x64. Đối chiếu Setup, Portable và bản chép trong Products.
- [x] Xác minh nhánh `latest`, tag, bản ổn định 0.2.43 và SHA-256 của ba tệp tải công khai.
- [ ] Thử trên màn hình thật khi vào và ra trận, chuyển chế độ hiển thị, đổi màn hình và đo FPS. Chạy lại 19 bài chưa đạt trong sandbox.

### 0.2.44 · Xem trước trên Taskbar

- [x] Khung theo theme, tiêu đề có icon, nút đóng có phản hồi, bố trí theo khoảng trống ở bốn cạnh, giữ tỷ lệ ảnh DWM.
- [x] Trượt từ cạnh hoặc từ ứng dụng bên cạnh, dùng lại cửa sổ xem trước cùng kích thước và bố cục, ngừng yêu cầu khung hình khi ổn định.
- [x] Kiểm tra cửa sổ ẩn, thao tác mô phỏng, giảm chuyển động, thay đổi DPI và tần số quét.
- [x] Đóng gói Setup và Portable, kiểm tra chữ ký MSIX, thông tin phiên bản, SHA-256 và cập nhật Products.
- [ ] Kiểm tra nội dung DWM thật, tốc độ phản hồi chuột và chuyển màn hình trên desktop. Đo CPU và RAM khi mở, đổi và đóng preview.

### 0.2.45 · Đóng cửa sổ, chuyển preview và làm mới Start

- [x] Alt+Tab giữ cửa sổ cho đến khi Windows xác nhận đã đóng. Cập nhật cả danh sách gốc và kết quả lọc, giữ lựa chọn hợp lệ.
- [x] Đổi preview sau 350 ms dù chuột nhích trong cùng icon. Hủy chờ khi quay lại hoặc đi vào khung.
- [x] Đối chiếu kích thước, nội dung ảnh và biểu tượng thư mục của Start, kể cả các ứng dụng trong thư mục.
- [x] Kiểm thử Windows, đóng gói và đối chiếu EXE của Setup với Portable.
- [ ] Kiểm tra chuột thật, lớp ảnh DWM, hộp thoại lưu và nâng cấp tại chỗ.

### 0.2.46 · Khay ẩn và thao tác cửa sổ · bản thử B

- [x] Lưu ô, giữ chỗ cho ứng dụng tạm thoát, nhận diện qua lần đổi phiên bản MSIX, khôi phục biểu tượng đăng ký bằng GUID.
- [x] Xem trước khi kéo, hủy thả ngoài, ghim và bỏ ghim, Esc, trạng thái tooltip. Làm rõ lựa chọn Alt+Tab, tiêu đề preview, thư mục tệp trùng tên và trạng thái tìm tệp.
- [x] Đóng gói thử cục bộ, xác minh MSIX và EXE trong hai gói. Có danh sách thao tác và kết quả cần kiểm tra.
- [ ] Nâng cấp trên tài khoản chính, thử với chuột và bàn phím thật, kiểm tra lại menu Vanguard, Discord, khay sau khi đăng nhập lại, DWM và nhiều màn hình. Thử truyền tệp ngoài sandbox.
- [x] Suihm đã thử B và đồng ý triển khai C.

### 0.2.47 · Start, Settings, menu và thông báo · bản thử C

- [x] Xem trước khi đổi vị trí trong Start và trong thư mục, báo số ứng dụng sau khi gộp. Làm rõ phím tắt, lựa chọn và thao tác xóa trong menu chuột phải.
- [x] Tìm thiết lập bằng Ctrl+F, xác nhận hoặc hủy Reset theo nhóm. Giữ ứng dụng ghim, thư mục, vị trí khay và dữ liệu cá nhân.
- [x] Cho phép Undo trong 10 giây sau Clear. Chỉ khôi phục đợt gần nhất còn hợp lệ, giữ thông báo mới ở trên.
- [x] Chuyển các nhãn còn sót và bộ cài thử sang tiếng Anh. Giữ ngôn ngữ gốc của nội dung, tên người dùng đặt và lệnh do Windows cung cấp.
- [x] Kiểm tra gói, chữ ký MSIX, sao lưu với dữ liệu mẫu và ảnh mô phỏng. Đã có danh sách thao tác thử trong Test-guide.txt.
- [ ] Nâng cấp trên tài khoản chính, thử thông báo thật, khóa phiên, kiểm tra Vanguard và Discord sau đăng nhập lại, thao tác chuột và bàn phím trên nhiều màn hình. Chưa đo tài nguyên lúc nghỉ.

### 0.2.48 · Đồng bộ thao tác xóa với Windows · bản thử

- [x] Clear all gọi ClearNotifications. Khi mở từ tab, thông báo nổi hoặc nút Open, kiểm tra ID và thời điểm tạo trước khi gọi RemoveNotification. Cập nhật số trên Taskbar, giữ danh sách khi Windows báo lỗi. Không thêm tác vụ nền.
- [x] Bỏ Undo, bộ nhớ tạm và hẹn giờ 10 giây của 0.2.47. Các mục ẩn cũ chỉ hiện lại nếu còn trong Windows. Không tự gửi lệnh xóa khi nâng cấp.
- [x] Kiểm thử logic, mô phỏng thao tác và kiểm tra hai gói Windows.
- [ ] Thử MSIX trên tài khoản chính, mở từng mục, xóa ở hai chiều, kiểm tra số trên Taskbar và khởi động lại. Chưa đo tài nguyên lúc nghỉ.

- [x] Nhập vào latest cục bộ và đóng gói lại phần giao diện Setup. Kiểm tra MSIX, EXE và SHA-256 của hai gói trong builds/0.2.48.
- [ ] Đẩy latest và tag lên origin, đối chiếu tệp nháp, đánh dấu stable/latest, xác nhận bản tải xuống và Products.

### 0.2.49 · Menu của Hidden items · đã phát hành

- [x] Giữ khay khi nhấp phải và di chuột sang menu. Nhường Esc cho menu. Bỏ qua nhấp phải vào ô trống và giữ cú nhấp trái khi chuột nhích trong cùng biểu tượng.
- [x] Kiểm tra callback Windows, menu Win32, mô phỏng thao tác ở bốn cạnh và bốn DPI, kiểm tra các gói Windows x64.
- [x] Đẩy latest và tag lên origin, xác minh bản nháp, phát hành stable/latest, tải lại ba tệp và kiểm tra bản chép vào Products.
- [ ] Thử MSIX, menu tự vẽ và ứng dụng phản hồi chậm, chuột và Esc thật trên nhiều màn hình. Chưa đo tài nguyên khi nghỉ.

### 0.2.50 · Dồn biểu tượng Hidden items · đã phát hành

- [x] Bỏ ô giữ chỗ trên màn hình, giữ thứ tự trong cấu hình và ánh xạ vị trí kéo về đúng mục. Thử ẩn, mở lại, kéo, ghim, nhấp phải và mở đóng nhanh.
- [x] Rà lệnh Task Manager, thử cả hai kiểu gọi với chuyển hướng Argus hiện có trên Windows.
- [x] Kiểm tra gói và bàn giao EXE, ZIP tại máy. Giữ nguyên MSIX đang chạy.
- [x] Đẩy latest và tag v0.2.50, xác minh bản nháp, đánh dấu Latest và tải lại đủ ba tệp.
- [ ] Thử thao tác tay và cài đè MSIX.

## Nhật ký 03/01/2027 · Phát hành 0.2.50

- Đẩy latest tại 69d08bc và tag chú thích v0.2.50 trỏ tới 654fc31 trên kho cá nhân. GitHub Releases và API công khai trả đúng bản stable mới nhất. Đã đối chiếu dung lượng, SHA-256 trên bản nháp và kiểm tra ba tệp tải lại trong target/050-verified-downloads với builds/0.2.50. Setup và ZIP khớp nhật ký 02/01. SHA256SUMS.txt khớp 35d9db5cd2599df557ba0956c70ea0a1168ecdd404d90aac9d01fd24b1ba4f3e.
- Đạt 5 bài poni-core update và 6 tình huống test-portable-update trên thư mục tạm. Chưa thử cài trực tiếp. [CI của tag](https://github.com/ryuhasba67/oyenza-studio/actions/runs/53329209760) đang chạy khi ghi nhật ký.

## Nhật ký 02/01/2027 · Hidden items và Argus 0.2.50

- Kho cá nhân trùng origin/latest tại bdba49e trước khi sửa. Giữ các thay đổi có sẵn của nhật ký. Ca hồi quy ban đầu trả 6 ô cho 3 biểu tượng. Lưới mới chỉ dựng ô có biểu tượng, vẫn giữ khóa ứng dụng vắng mặt. Không thêm luồng, bộ hẹn giờ hoặc thao tác nền lúc nghỉ. Chưa đo RAM.
- Start chuột phải dùng Tool::Program và ShellExecuteW với System32, chuột phải Taskbar dùng Command::new("taskmgr.exe"). Ctrl+Shift+Esc là nhãn gợi ý do Windows xử lý. Không thấy điểm gọi riêng khác. IFEO taskmgr.exe đang trỏ đến argus-taskmgr-launcher.exe --task-manager. Thử hai kiểu gọi trên máy đều tạo launcher rồi hiện cùng cửa sổ Argus. Không sửa registry, không gắn cứng Argus. Chưa tự bấm chuột trên MSIX hoặc thử tổ hợp phím thật.
- cargo test --workspace --locked --no-fail-fast đạt 1.227, bỏ qua 38. Chạy riêng Hidden items 3/3 trên cửa sổ ẩn. Bộ dock_host lần đầu thiếu biến PONI_TEST_LEAGUE_UX ở riot_taskbar_shows_the_game_name. Chạy lại với đường dẫn thật đạt 12/12. Self-test EXE đạt 73/73 Honey GPU 100% và 73/73 Pill phần mềm 125%. Notices, tokens và diff --check đạt.
- Windows GNU release và SDK cục bộ với NSIS theo quy trình 0.2.49. VerifyOnly, chữ ký MSIX tự ký, định danh JatevoLabs.OyenzaStudio 0.2.50.0, quyền thông báo đạt. SHA-256 nguồn và builds khớp. Setup 3.910.402 byte f49d5d379f9cff319c2ffb272f12b8b0b0a4a8c166cd682b574500f7bdaa1b39. ZIP 3.653.728 byte 700b51b33dcf3142e487ba4add4a270f3b86619cfb5cdfbfa4a7a8de9f0cfcbb khớp D:\Suihm\Products\Oyenza. EXE 0.2.50 bản release, MSIX, ZIP và Products cùng SHA-256 3f7c74e6acd81ecae05d48a9913fc32c381521f8ab6404a2ef9cdaf4b95c89e2. Bản portable cũ lưu ở D:\Suihm\HH3D-review-20270102\tv19\previous.

## Nhật ký 02/01/2027 · Phát hành 0.2.49

- Đã nhập nhánh bằng fast-forward, giữ nguyên mã ứng dụng đã thử. Chạy lại 3/3 bài Hidden items, notices, tokens và diff --check đạt. Bỏ chữ preview trong lời dẫn NSIS, giữ nguyên MSIX và ZIP. `target/verify049stable.ps1` xác nhận VerifyOnly, chữ ký MSIX tự ký, JatevoLabs.OyenzaStudio 0.2.49.0 và quyền thông báo. Chưa cài đè, chưa thử chuột và Esc với ứng dụng bên ngoài.
- GitHub Release `507511064` lúc 17:53 giờ Việt Nam trên `ryuhasba67/oyenza-studio`. Đã xác minh tag, trạng thái Latest, tên, kích thước và SHA-256 của cả ba tệp nháp và tệp tải lại tại `target/049-published-507511064` khớp `builds/0.2.49`. Setup 3.905.690 byte `2699d56052682350e3b02b01579ca309f85fa305dc15a8dfd47f4a41cc80d45d`. ZIP 3.650.595 byte `043a65a87e5bb5f15d232a98e7f4572c0ba9075533880faec73324c7b673502e`. SHA256SUMS.txt `2b6a9eed540973bbbfd25f0ac0347ed9f0536ca6e67cafb2fe659f5597104c7d`.
- EXE 0.2.49 trong bản build, Setup, ZIP và Products cùng SHA-256 `9cd3afba8c631f8f7881a4f725edcec9f3d1a3370ed59b7f47c621b6eaa4d819`. ZIP tại Products khớp mã trên. Đã lưu lại EXE và ZIP 0.2.48 trong thư mục kiểm tra cục bộ. Không đổi main, upstream hoặc website.

## Nhật ký 02/01/2027 · Bản thử Hidden items 0.2.49

- Tái hiện lỗi đóng khi gửi callback, đóng khi rời khay, mất cú nhấp lệch 6 px và mở nhầm menu Taskbar trong `target/049-red.log` và `target/049-red2.log`. Giữ khay khi chờ menu, kiểm tra trạng thái menu mỗi 300 ms trong phiên chuột phải. Không tạo luồng mới. Khi kết thúc, kiểm tra lại vị trí con trỏ rồi áp dụng tự ẩn. Menu tự vẽ được nhận diện qua cửa sổ nổi mới của cùng tiến trình.
- Windows GNU, `cargo test --workspace --locked --target x86_64-pc-windows-gnu --no-fail-fast` đạt 1.226, bỏ qua 38, không lỗi. Chạy riêng 20/20 bài trong số đó tại `target/049-ui.log`, `049-more-ui.log`, `049-guid.log`. Có thử phục hồi GUID với Explorer, gửi callback cho cửa sổ thử và nhận diện menu thật bằng TrackPopupMenu. Mô phỏng chuột ở dưới 100%, trên 125%, trái 150%, phải 200%. Bản test tắt đăng ký Esc toàn hệ thống. Đã xem ảnh khay, kéo thả, Start, menu sáng và tối, preview trong `target/049-shots`. Notices, tokens, diff --check đạt. Build release còn cảnh báo Rust.
- Dùng `target/package049.ps1`, `target/049-templates` và `target/verify049.ps1` theo quy trình bản thử trước. VerifyOnly, chữ ký MSIX tự ký, JatevoLabs.OyenzaStudio 0.2.49.0 và userNotificationListener đạt. Setup 3.905.959 byte (+799 so với 0.2.48), SHA-256 `0fa1def53bfe8aab0ce88900c686c2f47b7408d1ccb566fc0fc8689aac0ad4ac`. ZIP 3.650.595 byte (+541), `043a65a87e5bb5f15d232a98e7f4572c0ba9075533880faec73324c7b673502e`. EXE 0.2.49 trong cả hai gói và bản build cùng mã `9cd3afba8c631f8f7881a4f725edcec9f3d1a3370ed59b7f47c621b6eaa4d819`. Ba bản chép ở dist khớp nguồn.

- EXE giải nén từ ZIP tự kiểm tra đạt 73/73 trên Honey GPU 100% và 73/73 trên Pill phần mềm 125%, cả hai thoát mã 0. Đã xem ảnh Advanced settings → Taskbar của cả hai. Xem `target/qa-049.log` và hai thư mục báo cáo tương ứng.

## Nhật ký 02/01/2027 · Chuẩn bị phát hành 0.2.48

- Đã fetch origin/latest tại `8d00aac`, nhập các nhánh B, C và đồng bộ Win+N bằng fast-forward. Kiểm tra mã build không đổi giữa `5929669` và tag cục bộ `ea45584`. Không đổi upstream, main hoặc website.
- Giữ nguyên MSIX, sửa lời dẫn NSIS và xác minh lại bằng `target/verify048stable.ps1`. Setup 3.905.160 byte `fd0fd88bdd85cc5557de9f14349c363ca24e51b263aea7795f604e10ef0250f0`. ZIP 3.650.054 byte `73807a0609e31360f3ea5e84905eeeb1ca621a9a13cf04a686af34ba1dc2ddbc`. SHA256SUMS.txt 199 byte `97fcb4ed0098a03503f39505006a4deb3a10202016b542510adb5c6adbc70418`. EXE 0.2.48 trong hai gói và bản release cùng SHA-256 `1977d54a98a5073c94d49b5199cb89df50d971b16694b2aba647cbbb10f01060`. Chưa cài thử và chưa thử xóa thông báo thật.
- Tài khoản sandbox đọc được kho công khai nhưng GitHub CLI báo HTTP 401, git push --dry-run thiếu thông tin đăng nhập. Phiên không cho kiểm tra quyền bên ngoài sandbox. Trước khi thay Products phải xác nhận phát hành và kiểm tra lại tệp tải xuống.

## Nhật ký 02/01/2027 · Đồng bộ Win+N · 0.2.48

- Mã `5929669`. Tái hiện hành vi lưu ID cục bộ trước khi sửa trong `target/048-red.log`. Sau sửa đạt 9/9 trong `target/048-focus-final.log`, gồm bấm từng mục và Clear all ở 100/125/150/200%, từ chối truy cập, ID dùng lại, mở tải SuDM và khớp banner. Chưa xóa thông báo thật hoặc kiểm tra quyền của bản đã cài.
- `target/048-workspace.log` đạt 1.207, bỏ qua 37, lỗi 19. Danh sách bài lỗi trùng `target/046-recheck.log` trong sandbox, liên quan socket, HTTP, DTLS, DPAPI và Registry. Bài preference_round_trip_and_user_changes bị từ chối tạo khóa thử với mã 0x80070005. Build release Windows GNU, notices, tokens và diff --check đạt. Còn cảnh báo Rust.
- Self-test đạt 73/73 trạng thái ở Honey GPU 100% và Pill phần mềm 125%. Đã xem ảnh trang thông báo trên hai cấu hình. Cả hai trả mã 1 do riêng phone-drop-server bị chặn socket 10013. Xem `target/qa-048-honey` và `target/qa-048-pill`.
- Dùng `target/package048.ps1`, `target/048-templates` và `target/verify048.ps1` cục bộ. VerifyOnly, chữ ký MSIX tự ký, JatevoLabs.OyenzaStudio 0.2.48.0, quyền userNotificationListener và thử sao lưu bốn JSON mẫu đạt. SHA-256 của nguồn và dist khớp. Setup 3.905.156 byte `8ed13cfa74fab71751f0b4bd3c3ceb9654b413ec39078b659af1cfd7275c07a6`. ZIP 3.650.054 byte `73807a0609e31360f3ea5e84905eeeb1ca621a9a13cf04a686af34ba1dc2ddbc`. EXE 0.2.48 giống nhau trong hai gói, bản build và dist, SHA-256 `1977d54a98a5073c94d49b5199cb89df50d971b16694b2aba647cbbb10f01060`.

## Nhật ký 02/01/2027 · Bản thử C · 0.2.47

- Nhánh `feat/oyenza-c-047`, mã `dea490b`. Đã đối chiếu nhật ký Windows của phiên đóng gói. `target/047-workspace.log` có 1.224 đạt, 37 bỏ qua, 0 lỗi. `target/047-focus2.log` đạt 40/40, gồm khôi phục biểu tượng GUID với Explorer. Hai báo cáo `target/qa-047-honey` (GPU 100%) và `target/qa-047-pill` (phần mềm 125%) đều đạt 73/73, mã thoát 0.
- Chạy lại trong CodexSandboxOffline đạt 39/39 bài ở `target/047-recheck.log`. Không chạy lại bài cần khay Explorer thật. Đã xem ảnh Start, khay, menu Win+X, Settings và thông báo mô phỏng. Tooltip dùng “Hidden items · Drag to rearrange” và “Waiting for app”. Kiểm tra notices và tokens đạt. Vẫn có cảnh báo Rust.
- Chạy lại `target/verify047.ps1`, VerifyOnly, đối chiếu chữ ký tự ký, JatevoLabs.OyenzaStudio 0.2.47.0 và quyền userNotificationListener. SHA-256 nguồn và bản chép trong dist khớp. Setup 3.910.701 byte `9b7054b5f8b3749859b667ff4099e5108d230711b113b060ecbde47a6d3cb77f`. ZIP 3.655.083 byte `899b653b091744a843577d02b54182013ee04de55e46ce892531e26a2255f24a`. EXE 0.2.47 trong MSIX, ZIP, bản build và dist cùng SHA-256 `d31f2fc08e597a81f6227effb7eb2d49dd753a5de9b5afc599adeb811f87689e`.
- Đã thử riêng hàm sao lưu trích từ Setup với thư mục rỗng và bốn tệp JSON mẫu, mã băm khớp, bỏ qua tệp ngoài danh sách. Khi đóng gói lại cần giữ `target/package047.ps1` và `target/047-templates` cục bộ. Chưa sao lưu dữ liệu thật, cài chứng chỉ hoặc nâng cấp ứng dụng trong phiên này. Thử tiếp theo hướng dẫn ở đầu nhật ký.

## Nhật ký 02/01/2027 · Bản thử B · 0.2.46

- Phiên trước ghi nhận 10 biểu tượng chưa ghim ở Explorer, Oyenza 0.2.45 hiện 9, thiếu Riot Vanguard. Bài thử với Explorer tìm lại vgtray.exe, Discord và không lặp khi quét lại. Khi ứng dụng chưa gửi callback, mục hiển thị “Chờ ứng dụng”. Chưa xác minh thao tác bấm lên Vanguard trên bản cài mới.
- Nhật ký trước `target/046-workspace.log` có 1.220 đạt, 37 bỏ qua, 0 lỗi. `046-focus.log` có 15/15 đạt. Chạy lại trong CodexSandboxOffline có 13/13 bài tập trung đạt, gồm mô phỏng khay, DPI, Alt+Tab và Search. Toàn workspace đạt 1.201, bỏ qua 37, lỗi 19 liên quan socket, HTTP, chứng chỉ DTLS, DPAPI và quyền Registry trong môi trường này. Xem `target/046-recheck.log`. Không thay điều kiện kiểm thử. Notices, tokens, diff --check và build release đạt. Còn cảnh báo Rust.
- EXE giải nén từ ZIP đạt 73/73 trạng thái Honey GPU 100% và 73/73 Pill phần mềm 125%. Cả hai self-test trả mã 1 do kiểm tra riêng phone-drop-server gặp lỗi socket 10013. Đối chứng 0.2.45 Honey cùng lỗi. Xem `target/qa-046-honey`, `target/qa-046-pill` và `target/qa-045-control`. Đã xem ảnh kéo, Alt+Tab và preview mô phỏng trong `target/046-shots`. Chưa đo tài nguyên lúc nghỉ.
- Build Windows GNU, SDK và NSIS cục bộ. Đã kiểm tra VerifyOnly, chữ ký MSIX tự ký, JatevoLabs.OyenzaStudio 0.2.46.0 và quyền thông báo. SHA-256 nguồn và bản chép tại dist khớp. Setup 3.904.849 byte `35e8b75d411589c8361d6144fd5c998fe8d58b9a58d163cf7f98055f78e8bede`. ZIP 3.642.535 byte `2c8a7a2acbe4fcd04b26cd8c7b42684238d3c5b4d599f1d448df132913285808`. EXE 0.2.46 trong cả hai gói, bản build và bản chép cùng SHA-256 `331f5d42c618b03644b69055447a13524dc66708b5a82dd833a6042d393d85e2`.
- Riêng Setup thử đã thêm sao lưu JSON trước nâng cấp vào %LOCALAPPDATA%\OyenzaBackups\Before-0.2.46. Đã thử với bốn tệp mẫu và kiểm tra mã băm. Tệp nguồn của bước này nằm trong `target/windows-046/setup/payload/Install.ps1` sau khi chạy package046.ps1, cần giữ bước này nếu đóng gói lại. Chưa chạy sao lưu thật. Chính sách phiên từ chối kiểm tra Appx ngoài sandbox, không thể cài cho tài khoản của Suihm. Không gỡ bản cũ, không đổi chứng chỉ trên máy.

## Nhật ký 02/01/2027 · Taskbar, Alt+Tab và Start · 0.2.45

- Đã xác minh tag `v0.2.45` trên origin trỏ tới `8ac9b58`, commit lưu gói `014217a`. Đã đối chiếu dung lượng và SHA-256 của ba tệp trên bản nháp GitHub, phát hành rồi xác nhận API công khai trả về 0.2.45 là bản ổn định mới nhất. Đã tải lại không đăng nhập, SHA-256 của Setup, ZIP và SHA256SUMS.txt đều khớp bản lưu. ZIP và `poni.exe` trong `D:\Suihm\Products\Oyenza` khớp phiên bản và SHA-256 bên dưới.
- Đã nhập mã vào `latest` bằng fast-forward. Self-test trực tiếp trên EXE release đạt 73/73 Honey GPU 100% và 73/73 Pill phần mềm 125%. Chưa cài đè bản 0.2.43 đang chạy.
- Tái hiện lỗi bằng cửa sổ ẩn, bỏ qua WM_CLOSE để mô phỏng hủy, sau đó hủy HWND thật và lọc lại. Kiểm tra 100 lần di chuột trong một biểu tượng và thay ảnh mới cùng đường dẫn. Nhật ký `target/045-red*.log` và `target/045-focus*.log`. Dùng sự kiện Shell, thao tác chuyển cửa sổ và một lần kiểm tra sau 120 ms khi gửi lệnh đóng thành công. Không thêm hoạt động lúc nghỉ.
- 13/13 bài tập trung đạt. Đã xem ảnh khung Honey và Glass sáng tại `target/045-shots`. Không chụp được lớp DWM của cửa sổ thật. Workspace Windows đạt 1.217 bài, 35 bỏ qua, 0 lỗi. Notices, tokens và git diff --check đạt. Chưa đo CPU, RAM và độ trễ trên desktop.
- Build Windows GNU với SDK cục bộ và NSIS như 0.2.44. VerifyOnly, chữ ký MSIX tự ký, định danh, quyền thông báo và phiên bản 0.2.45.0 đạt. Setup 3.885.566 byte, SHA-256 `5876476e912f61a43ba6512aa1484a1c9221cc9404f6b965f885b73fb0b24bf9`. ZIP 3.628.438 byte, SHA-256 `31c8ccfea1e73b529fd8dc7b0cfc10c7abef700ace10c3191623950a95879940`. EXE 0.2.45 trong hai gói và bản build cùng SHA-256 `4fb431339b58105abf1ec8df7a810f85c19034372689a8b680ff6213c4156afc`.

## Nhật ký 02/01/2027 · Xem trước cửa sổ · 0.2.44

- Self-test Windows x64 trên EXE 0.2.44 đạt 73/73 Honey GPU 100% và 73/73 Pill phần mềm 125%. Dùng SDK cục bộ và NSIS như 0.2.43. Xác minh VerifyOnly, chữ ký MSIX tự ký, định danh, phiên bản 0.2.44.0 và quyền thông báo. Setup 3.886.118 byte, SHA-256 `cd36ad316faf0da78f5817610be9eab2778d0713ef48227357f2806b3845583e`. ZIP 3.628.195 byte, SHA-256 `86ce5dc13a1126374a1940c58d0594a23be1a3c864d014f4271b6c993b618245` khớp bản nguồn, bản lưu và Products. EXE 0.2.44 có cùng SHA-256 `081f18372e1e1491a7bd3a41a6046f2d3fa7f2067d4ecf94b13474e793a916dc` ở bản build, cả hai gói và bản chép.

- Trước khi sửa, nhả chuột trên dấu × có thể gửi WM_CLOSE dù không bắt đầu nhấn tại đó. Đã kiểm tra nhấn và nhả cùng mục, hủy, chuyển trang, chuột giữa, chọn Alt+Tab và bố cục Start. Tái dùng HWND cùng bề mặt DirectWrite khi chuyển giữa hai ứng dụng cùng bố cục. Không có luồng hay bộ hẹn giờ mới.
- Bài 30 cửa sổ trên vùng làm việc 1280×720, DPI 96, Taskbar dưới, rê từ tiêu đề sang ×. Vùng yêu cầu Windows vẽ lại từ 693.154 xuống 1.296 pixel, khung mới 608.880 pixel. Đây là diện tích yêu cầu cập nhật, chưa đo mức giảm CPU. Đo bằng GetUpdateRect của cửa sổ ẩn trả về 0 nên dùng trực tiếp RECT gửi đến InvalidateRect trước và sau. Nhật ký ở `target/044-red2-build.log` và `target/044-focus-build.log`.
- Đạt 12/12 bài tập trung, gồm cửa sổ ẩn, bốn cạnh, màn hình có tọa độ âm, DPI 96/120/144/192, mô phỏng 60/120/144/240 Hz và tắt hiệu ứng. Đã xem khung Honey và Glass sáng ở `target/044-shots`. Ảnh chỉ có phần do ứng dụng vẽ, không thu được lớp DWM. Bộ kiểm thử workspace đạt 1.197, bỏ qua 35, cùng 19 lỗi sandbox như 0.2.43 khi đối chiếu tên trong `target/044-workspace.log` và `target/043-workspace.log`. Notices, tokens và kiểm tra khoảng trắng đạt.
- Đề xuất sau rà mã, chưa thử trên desktop. Alt+Tab cần xác nhận cửa sổ đã đóng trước khi loại khỏi danh sách nếu người dùng hủy hộp thoại lưu. Nên tính thời gian chờ đổi preview từ lúc vào icon mới để rê nhẹ không khởi động lại 350 ms. Start nên làm mới được icon khi shortcut đổi hình nhưng giữ nguyên đường dẫn và tên.

## Nhật ký 02/01/2027 · Taskbar, Start và Game Mode · 0.2.43

- Sau lần đầu gặp HTTP 401 trong sandbox, đã có bản công khai 0.2.43. Kiểm tra lại bằng Git và GitHub API không đăng nhập cho thấy tag trỏ tới `9ca0ef4`, `origin/latest` tại `70ee45c` và 0.2.43 là bản ổn định mới nhất. Đã tải lại Setup, Portable và SHA256SUMS.txt qua liên kết công khai, cả ba khớp SHA-256 cục bộ và digest GitHub.

- Tái hiện tên LeagueClientUx và icon Riot trên ô League bằng EXE và shortcut thật. Hai shortcut cùng trỏ đến RiotClientServices.exe. Bản mới đọc FileDescription và IconLocation khi tạo mục. So sánh điểm ảnh khớp tệp ICO riêng của League. Khóa nhóm và đường dẫn mở không đổi. Không thêm luồng hoặc nhịp nền. Bỏ kiểm tra thư mục game, registry và engine khi cửa sổ thường được chọn.
- 6/6 bài tập trung đạt, gồm hai bài dùng cài đặt League cục bộ và thao tác Start mô phỏng ở 100/125/150/200%. Đã xem ảnh kết xuất bằng cửa sổ ẩn với bố cục thử, shortcut thật và theme Honey tại 100/150% trong `target/043-shots`. Self-test EXE đạt 73/73 Honey GPU 100% và 73/73 Pill phần mềm 125%. Không lấy được bố cục thật qua Export-StartLayout trong sandbox. Chưa đo FPS trong trận, RAM nghỉ hay thử nâng cấp.
- `cargo test --workspace --locked --no-fail-fast` đạt 1.197, lỗi 19, bỏ qua 34. Bản gốc 0.2.42 tại `6c8e905` trong cùng sandbox đạt 1.195, lỗi đúng 19 bài đó, bỏ qua 32. Danh sách theo tên trong `target/043-workspace.log` và `target/043-baseline.log` gồm 14 bài PairDrop/PhoneDrop, 2 HTTP cache, 2 bảo vệ dữ liệu Windows và 1 registry thông báo. Chính sách phiên chặn chạy ngoài sandbox. Notices, tokens và git diff --check đạt.
- Đóng gói bằng SDK cục bộ và NSIS như 0.2.42 vì thiếu Inno Setup và SDK ở đường dẫn chuẩn. Xác minh chữ ký tự ký của MSIX, phiên bản 0.2.43.0, quyền thông báo và payload qua VerifyOnly. Setup 3.883.710 byte, SHA-256 `46bd95a074ffc82dddef0e0a065dd3a509cbd38cf2ad8b7cad28ca132393d66e`. ZIP 3.627.522 byte, SHA-256 `8818754067e9855769d02eff980c273250cb3bc0ab807741f4ae638b5420491a` khớp bản lưu và bản chép. EXE 0.2.43 có cùng SHA-256 `7ef10d7dfffd062fb3197cfe727d5ca479540ac1607ff6d43ecd1227f47880d1` ở bản build, Setup, Portable và Products.

## Nhật ký 01/01/2027 · Chỉ hiện trên notch · 0.2.42

- Đã đẩy `latest` và tag `v0.2.42` lên `origin`. API GitHub xác nhận đây là bản ổn định mới nhất. Đã kiểm tra SHA-256 của Setup, Portable và SHA256SUMS.txt trên bản nháp rồi tải lại từ đường dẫn công khai. Tất cả đều khớp. Tệp `poni.exe` đang chạy khớp cả hai gói.

- Windows x64 đạt 1.214 bài kiểm thử, 32 bỏ qua. Kiểm tra khóa registry tạm bao gồm giá trị mặc định, bật, tắt, người dùng thay đổi và ứng dụng không lưu lịch sử. Kiểm tra notices, tokens và khoảng trắng đạt. Mô phỏng giao diện đạt 73/73 trạng thái Honey GPU 100% và 73/73 Pill phần mềm 125%. Không thêm bộ hẹn giờ hoặc luồng nền khi nghỉ. Chưa đo RAM khi nghỉ.
- Đóng gói bằng SDK cục bộ và NSIS như 0.2.41. Chữ ký MSIX, định danh, quyền và hai bản `poni.exe` khớp SHA-256 `627f9c5e8c096840405eca3fe210e20e6cc24b8cbdc206cc550331e047673324`. Setup 3.879.864 byte, Portable 3.622.833 byte.
- Đã cài qua Install.ps1 của Setup sau khi được đồng ý. Kiểm tra SHA-256 của poni.exe đang cài, quyền listener và hai lần khởi động không thấy lại lỗi đọc lịch sử. Đếm được 24 nguồn có ShowBanner=0, gồm Telegram, SuDM và NVIDIA. Khi thoát ứng dụng, đối chiếu 30 khóa với trước khi cài, không có khác biệt ở các giá trị đã kiểm tra. Mở lại áp dụng lại 24 nguồn.
- Với thông báo PowerShell mẫu trên bản đã cài, vùng notch từ 219×33 tăng lên 384×54 rồi trở lại. Không thấy banner góc trong 27 lần đọc UI Automation trong khoảng 1,4 giây. Lịch sử giữ đúng một thẻ trước khi dọn mẫu. Nguồn hoàn toàn mới có thể lóe ở lần đầu. Ứng dụng tự vẽ popup cần cấu hình riêng.

## Nhật ký 01/01/2027 · Thông báo Windows · 0.2.41

- Kiểm tra trên desktop với Oyenza 0.2.40 đang chạy và hàm thu gọn 0.2.41 chạy riêng cho thẻ mẫu. Windows có thể nhận lệnh quá sớm mà vẫn hiện banner. Người dùng xác nhận banner lóe lên rồi thu vào khi gửi lệnh muộn hơn. Đã thử lại với lệnh sớm và kiểm tra chính nút đó sau 320 ms. Thẻ biến mất khỏi vùng banner, còn trong lịch sử trước khi dọn mẫu. Chưa thử toàn bộ luồng listener trong gói mới.
- Bản thử trước đã mở đúng thư mục bằng Arke từ hàng đợi SuDM thật với thời điểm mẫu, không mở tệp. Không có thông tin kích hoạt để mở đúng cuộc trò chuyện từ listener. Dùng thẻ gốc trong Win+N cho hành động riêng.
- `cargo test --workspace --locked` trên Windows đạt 1.213 bài, 32 bỏ qua. Kiểm tra notices, tokens và khoảng trắng đạt. Không thêm tác vụ khi nghỉ. Chỉ tìm banner trong thời gian ngắn sau khi hiện thông báo mới. Chưa đo RAM khi nghỉ.
- Máy thiếu SDK ở đường dẫn chuẩn và Inno Setup. Dùng SDK cục bộ, chứng chỉ tạm và NSIS theo quy trình 0.2.40. Đã xác minh chữ ký MSIX, định danh, quyền đọc thông báo và cùng SHA-256 của `poni.exe` trong hai gói (`4643b3ccd18ef62a637dfcc172517b7587539b1c1e4a46929e8fb074027bd893`). Setup 3.871.213 byte, Portable 3.617.337 byte.
- Kiểm thử giao diện mô phỏng trên Windows đạt 73/73 trạng thái Honey GPU 100% và 73/73 Pill phần mềm 125%. Chưa cài đè. Bước tiếp theo là thử bản Setup trên thông báo thật.
- Đã đẩy `latest` và tag `v0.2.41` lên `origin`. Đối chiếu kích thước và SHA-256 trên bản nháp trước khi công bố. API GitHub xác nhận đây là bản ổn định mới nhất. Tải lại Setup, Portable và SHA256SUMS.txt từ các đường dẫn công khai, SHA-256 cả ba tệp đều khớp bản lưu.

## Nhật ký 01/01/2027 · Noti và cập nhật khi đang mở · 0.2.40

- Theo yêu cầu của chủ kho, đã đẩy `latest` và tag lên `origin`, kiểm tra SHA-256 của bản nháp, công bố và xác nhận API GitHub trả về 0.2.40 là bản mới nhất. Các tệp tải lại khớp bản đóng gói. Cần thử thông báo tải xong của SuDM bằng Setup. Nếu không ghép được thẻ gốc, mã ứng dụng gửi `SuDM.SuDownloadManager` không có trong AppsFolder trên máy thử và Explorer có thể mở Documents.

- Mã `7b97e99` giữ danh sách thông báo theo ID. Clear lưu mã và thời điểm tạo để không ẩn nhầm thẻ mới. Không gọi thao tác xóa của Windows. Bấm thẻ mở Win+N nếu cần, tìm duy nhất một thẻ phù hợp rồi gọi hành động chính. Nếu không xác định được thì thử mở ứng dụng gửi.
- Khi người dùng cho phép đã mở và đóng Win+N, kiểm tra cây UI Automation trong ShellExperienceHost và khả năng gọi ListViewItem. Không kích hoạt hay xóa thẻ thật. Đã xác nhận đăng ký mở thư mục của Arke và đăng ký rồi gỡ bộ nhận thay đổi clipboard. Không thay nội dung clipboard thật.
- Phép thử thư mục tạm cho thấy Shell có thể bỏ sót thay đổi ngay sau khi đăng ký. Dùng thông báo trực tiếp của hệ thống tệp và một luồng chờ khi mở Start hoặc Search. Kiểm tra tạo và xóa lối tắt lồng nhau đã qua. Kết quả tìm tệp vẫn phụ thuộc chỉ mục Windows. Không thêm bộ hẹn giờ lặp hay luồng chạy thường trực lúc nghỉ.
- Windows x64 chạy `cargo test --workspace --locked --no-fail-fast` đạt 1.211, bỏ qua 32. Bộ riêng gồm 113 bài đạt, có mô phỏng cuộn, vùng bấm, bộ lọc và phím tắt ở DPI 100/125/150/200%. Notices, tokens và kiểm tra khoảng trắng đạt.
- Thiếu SDK ở đường dẫn chuẩn và Inno Setup. Dùng SDK cục bộ, khóa tạm và NSIS như 0.2.39. Đã kiểm tra chữ ký MSIX 0.2.40.0, quyền thông báo, mở và thoát ở màn hình chào, đối chiếu SHA-256 của poni.exe trong hai gói là `a425e6e1a203130bf5ddba62f81e620b27787c38ac37f7c870aca0b34a93ee59`. Setup 3.866.331 byte, Portable 3.608.942 byte. Chưa đo RAM khi nghỉ. Chưa cài đè.
- Bản Portable đã giải nén đạt 73/73 cảnh Honey ở 96 DPI dùng GPU và 73/73 cảnh Pill ở 120 DPI dựng phần mềm. Đã đối chiếu ảnh System và Noti ở Honey với 11 tab, vị trí ong và lịch giữ nguyên, hiện trọn bốn thẻ.

## Nhật ký 01/01/2027 · Game không viền, Alt+Tab và thanh trượt · 0.2.39

- `24cdb71` ẩn cả dải 3 px khi bật Hide in fullscreen. Phân biệt cửa sổ vừa màn hình với trạng thái phóng to trên màn hình phụ. Phím Win vẫn mở Start. Cập nhật phép thử menu ngữ cảnh để nhắm vào ứng dụng trong thư mục thay vì nút Edit.
- `97c57e1` dùng tối đa 32 mã cửa sổ gần đây trong bộ nhớ, giữ thứ tự khi lọc và chuyển focus trước khi hủy bảng chọn. Giữ thứ tự nhấn Tab và nhả Alt khi Windows xử lý thông điệp lồng nhau. Mô phỏng 100 lượt cách nhau 40 ms với focus trễ và một cửa sổ luôn trên cùng. Kiểm tra thêm ba HWND khác nhau và đóng đích giữa chừng.
- `6850f40` ưu tiên khung hình khi kéo và nhả, giữ mức cuối trong khi đợi âm thanh xác nhận tối đa 200 ms. Mixer chỉ đọc lại phiên vừa chỉnh. Chọn đầu ra theo ID, hủy nhấn khi ẩn và giảm vẽ lại taskbar khi biểu tượng âm lượng giữ nguyên. Không thêm luồng, bộ hẹn giờ định kỳ, phụ thuộc hoặc dữ liệu lưu.
- Windows GNU x64, 1.208 bài mặc định đạt, 31 bài đánh dấu chạy riêng. 87/87 bài tập trung và bài Clipboard riêng đạt, có phần trùng bộ mặc định. Bài ghim Explorer có lúc báo 1 thay vì 3 khi chạy trước đó, đạt ở lần chạy cuối. Dùng bộ dựng phần mềm thử phản hồi âm thanh giả lập ở bốn mức DPI, mô phỏng kéo ở 60/120/144/240 Hz. Notices, design tokens và kiểm tra khoảng trắng đạt. Chưa đo RAM, CPU, GPU khi nghỉ.
- Máy thiếu SDK đường dẫn chuẩn và Inno Setup. Dùng SDK cục bộ, chứng chỉ tự ký tạm và NSIS như 0.2.38. Setup 3.832.198 byte, Portable 3.578.935 byte. Đã mở và đóng ở màn hình chào. Giải nén hai gói, kiểm tra chữ ký MSIX 0.2.39.0, quyền thông báo, giấy phép và SHA-256 chung của `poni.exe` là `b52a333ca9fc0bc66899601fadef736c9fbcf989bf64a5e4087af99273dc5f16`. Chưa cài đè bản 0.2.38.

- Bản Portable giải nén đạt 73/73 cảnh Honey 96 DPI trên GPU và 73/73 cảnh Pill 120 DPI bằng phần mềm. Báo cáo nằm ở `target/qa-039-ship-*/report.json`.

## Nhật ký 31/12/2026 · Auto-hide và ẩn nhanh notch · 0.2.38

- `fix/taskbar-reveal-notch-hide` · `881cb70`. Khi bật Auto-hide Maximized và Hide in fullscreen, giữ dải nhận chuột 3 px tại mép màn hình kể cả khi Alt+Enter làm mất trạng thái maximized. Xử lý thay đổi trên màn hình phụ và khôi phục topmost không lấy focus. Dùng lại bốn lần kiểm tra trong hai giây sau thay đổi cửa sổ, kể cả khi notch ẩn. Không thêm luồng, bộ hẹn giờ hoặc vòng dò lúc nghỉ. Thời lượng trượt ra mặc định giảm từ 460 còn 240 ms.
- Nút ⌃ cạnh ghim trên thanh tiêu đề dùng lại chế độ Aside. Rê vào mép trên tại vị trí cũ hoặc mở bằng phím tắt để trở lại. Không ghi thay đổi vào thiết lập. Giữ thao tác kéo ngang và trạng thái ghim. Ưu tiên chỗ cho các nút khi chiều rộng nhỏ.
- Windows x64 GNU, 66/66 bài tập trung đạt, gồm cửa sổ Windows ẩn, bốn cạnh, 96/120/144/192 DPI, đảo chiều ở 60/120/144/240/360 Hz và mô phỏng tiêu đề 480/620/900 DIP. Bộ chung 1.184 đạt, 18 lỗi giống danh sách 0.2.35 (14 kết nối truyền tệp, 2 HTTP, 2 DPAPI). Bốn lỗi trong poni tái hiện cả trên tệp kiểm thử 0.2.37. Notices, design tokens và kiểm tra khoảng trắng đạt.
- Thiếu SDK ở đường dẫn chuẩn và Inno Setup nên đóng gói bằng SDK cục bộ, chứng chỉ tự ký tạm và NSIS như 0.2.37. Setup 3.827.632 byte, Portable 3.571.575 byte. Đã mở rồi hủy ở trang chào, giải nén cả hai, kiểm tra chữ ký MSIX 0.2.38.0, quyền thông báo, giấy phép và SHA-256 chung của `poni.exe` là `b0929c9eccb213a179c84d477fe82824ce262614dcb7795263f85bf3f5ff7aed`.
- Bản Portable đã giải nén đạt 73/73 cảnh Honey 96 DPI trên GPU và 73/73 cảnh Pill 120 DPI bằng phần mềm. Cả hai báo cáo `target/qa-038-*/report.json` đạt mục `quick-hide` khi mô phỏng bấm ẩn và rê chuột mở lại. Chưa đo RAM/CPU khi nghỉ, cài đè hay thử game thật.

## Nhật ký 30/12/2026 · Khởi chạy Setup từ MSIX · 0.2.37

- `fix/msix-setup-launch` · `b7656f8`. Bản 0.2.35 gọi Setup từ đường dẫn LocalAppData ảo. Tệp 0.2.36 thực tế nằm dưới LocalCache của gói, khớp SHA-256 của GitHub và mở được khi dùng đường dẫn thật. Chưa tái hiện lỗi bên trong tiến trình MSIX. Bản mới lấy LocalCacheFolder của gói qua WinRT, mở tệp sau khi kiểm tra lại cỡ và SHA-256, giữ quyền chia sẻ chỉ đọc đến khi tạo tiến trình. Không đổi đường dẫn Portable. Không thêm crate, luồng nền hoặc bộ hẹn giờ.
- Windows GNU x64, 24/24 bài Settings và dịch vụ cập nhật, 5/5 bài chọn gói, 6/6 ca cập nhật Portable. Bài mở Setup 0.2.36 chạy từ tệp trong LocalCache, chỉ gửi lệnh đóng cho cửa sổ chào của đúng tiến trình vừa tạo. Kiểm tra Show file bằng thao tác mô phỏng ở 96/120/144/192 DPI. Notices, design tokens và kiểm tra khoảng trắng đạt.
- Đóng gói NSIS với SDK cục bộ và chứng chỉ tự ký tạm như bản trước. Setup 3.822.958 byte, Portable 3.566.823 byte. Đã mở và hủy ở trang chào Setup 0.2.37, giải nén, kiểm tra chữ ký MSIX 0.2.37.0, quyền thông báo, giấy phép và cùng SHA-256 của `poni.exe` là `863c130fb2c410e0ebdd80e423c75e07575d19596ef074f7892c3f564d708b66`.
- [x] Bản Portable đã giải nén đạt 73/73 cảnh Honey trên GPU ở chế độ ngoại tuyến, mã thoát 0. Báo cáo ở `target/qa-037-portable-honey/report.json`.
- [ ] Cài thủ công 0.2.37 rồi thử Install now từ chính tiến trình MSIX khi có bản mới hơn, gồm cấp quyền chứng chỉ, mở lại, bảo toàn dữ liệu và trường hợp hủy. Không tự động cài hoặc phát hành.

## Nhật ký 30/12/2026 · Export, Import và màu Taskbar, Start · 0.2.36

- `fix/settings-transfer-shell-theme` · `809a80f`. Bản MSIX cũ lưu vào LocalCache nên Explorer bên ngoài gói có thể mở sai chỗ. Export dùng Save As, xác nhận ghi đè và ghi nguyên tử. Import có lối tắt Backups khi Shell nhận thư mục, báo đường dẫn bản dự phòng và làm mới ghim Start khi cần. Không đưa dữ liệu cá nhân vào kho mã.
- Kiểm tra Windows x64 GNU ngoại tuyến. 14/14 bài backup và look đạt. Nhóm Settings, dock và seasonal đạt 52/53, gồm mô phỏng giao diện trên Windows. Bài đọc ghim Start gốc `real_start_export` thất bại trên cả tệp kiểm thử 0.2.35 và 0.2.36 trong sandbox. Đã thử đọc riêng từng bản sao cũ, xuất lại và khôi phục trong thư mục tạm. Trình thử cục bộ mô phỏng Save, Open, hủy cả hai hộp thoại với tên tiếng Việt và đuôi JSON tự thêm.
- Bảng màu đảo áp dụng cho nền, chữ, biểu tượng, thư mục và nhãn kéo thả. Giữ độ mờ thanh, hiệu ứng Glass và họa tiết. 24 ảnh chụp từ cửa sổ thử ở 96 DPI, dữ liệu mẫu, không làm mờ nền, trong `target/qa-036-shots/palette-*.png`. Không thêm crate, luồng hoặc bộ hẹn giờ. Notices, tokens và kiểm tra khoảng trắng đạt.
- Đóng gói bằng NSIS và SDK cục bộ như 0.2.35 vì thiếu Inno Setup. Setup 3.819.595 byte, Portable 3.564.722 byte. Đã giải nén, xác minh chữ ký MSIX tự ký, định danh, phiên bản 0.2.36.0, quyền thông báo, các tệp giấy phép và cùng SHA-256 của poni.exe `0496bea06777f50cb0bcc3bcbbb508f567ccec8c56bd96e4b5377277451d10c4`. Honey trên GPU đạt 73/73 cảnh. Kiểm tra máy chủ Phone Drop bị lỗi socket 10013. Portable giải nén chạy lại ngoại tuyến đạt 73/73, mã thoát 0.
- [ ] Thử cài đè bản MSIX trên hồ sơ thật, kiểm tra lối tắt Backups, nhập và phục hồi, ghim Start gốc, màu khi bật làm mờ, Phone Drop và tài nguyên lúc nghỉ. Chưa cài chứng chỉ hoặc thay ứng dụng đang chạy.

## Nhật ký 30/12/2026 · Đóng gói Windows 0.2.35

- [x] Dựng Windows GNU x64 với Cargo khóa phụ thuộc. Dùng SDK cục bộ, quy trình NSIS của R30 và chứng chỉ tự ký tạm thời vì máy thiếu Inno Setup. Giữ định danh gói và quyền đọc thông báo. Không cài chứng chỉ lên máy đang chạy.
- [x] Giải nén lại Setup và Portable. Kiểm tra chữ ký MSIX, chứng chỉ, metadata 0.2.35.0, tệp thông báo bản quyền và cùng SHA-256 của `poni.exe` là `7f544213c8d5e0bd5905e5002652c05385bb624bc6a454b3849d544a112befa5`. Setup 3.814.282 byte, Portable 3.563.505 byte.
- [x] Bản 0.2.35 đạt 73/73 cảnh Glass sáng và 73/73 Oyen trên GPU. Dùng trình cập nhật Portable của 0.2.34 trong thư mục thử, mô phỏng dừng và mở lại ứng dụng. Gói 0.2.35 thay đúng tệp, giữ nguyên settings mẫu. Chạy bản sau nâng cấp đạt 73/73 Glass đổi sáng/tối. Sáu ca kiểm thử Portable đạt.
- [x] Kiểm thử workspace trên phiên bản mới vẫn có 1.182 đạt, 18 lỗi, 25 bỏ qua. Chạy riêng 11 bài giao diện Windows đạt đủ. Các giới hạn DPAPI, DTLS, mạng cục bộ được ghi bên dưới và trong ghi chú phát hành.
- [ ] Xác minh GitHub Releases, SHA-256 của tệp công khai và cập nhật trong ứng dụng từ 0.2.34 cho cả hai gói.

## Nhật ký 30/12/2026 · Ghim Clipboard và rà soát Windows

- `9f3831b` lưu mỗi mục ghim thành một tệp riêng ở `%LOCALAPPDATA%\Poni\clipboard-pins\` bằng DPAPI của người dùng và ghi nguyên tử. Không ghi bản rõ khi mã hóa thất bại. Không xuất theo Settings. Tải ghim trước lịch sử Windows, giữ bản xem trước khi mở trang, đọc lại bản gốc để dán. Bỏ ghim chỉ xóa bản riêng. Không có bộ theo dõi clipboard, luồng chờ hoặc lịch chạy mới khi nghỉ.
- `f297fed` sửa cách lấy phiên bản mẫu cập nhật Portable. Trên Windows cả sáu ca sai hash, sai phiên bản, hủy, đường dẫn sai, hoàn tác và thành công đều đạt. Hai SHA-256 ở `builds/0.2.34/` khớp. Notices, design tokens và `git diff --check` đạt.
- `5b3fd1b` đăng ký lớp cửa sổ dock một lần để chạy chung nhiều bài. 11/11 bài giao diện chạy riêng khỏi bộ mặc định, cùng tiến trình, một luồng kiểm thử, đạt trên Windows. Có Search, Settings, Start, dock, khay và Clipboard ở bốn mức DPI. Đây là thao tác mô phỏng. Kiểm tra dữ liệu gói dán bằng văn bản dài, tiếng Việt, emoji, ảnh và cả hai định dạng cùng lúc, không thay clipboard thật.
- `87e6b30` dùng sự kiện WinSock trong lúc mở Phone Drop. Trước đó khi kết nối về máy bị chặn, lệnh đóng chờ luồng nhận vô hạn. Bài dọn tệp và dừng khi nhàn rỗi đạt 20 lần liên tiếp cho mỗi bài. Không thêm vòng thăm dò hay crate mới. `89096f9` trả lỗi kết nối nếu không tạo được chứng chỉ DTLS, tránh panic khi dựng phiên. Chưa xác minh truyền tệp với điện thoại thật.
- Bản dựng thử cuối `target/release/poni.exe` từ `89096f9` có 7.379.456 byte, 567 cảnh báo khi biên dịch, SHA-256 `625ff4fd0b59c379a79a9c715bfcc8c630e88428e6c340b62fe6f2126b258564`. Chưa đóng gói. Nhật ký cục bộ ở `target/qa-verified*.log` và `target/qa-verified-glass_96_default_light/report.json`.
- Windows x64 GNU, `cargo test --workspace --locked --offline --no-fail-fast` chạy hết, 1.182 đạt, 18 lỗi, 25 bỏ qua theo khai báo, trong đó 11 bài giao diện đã chạy riêng. Hai lỗi DPAPI 0x80070002 gồm kiểm thử có sẵn và mở lại ghim. Hai ca HTTP không kết nối được, chín ca Phone Drop bị chặn socket 10013, một ca STUN thiếu phản hồi, bốn ca Pair Drop không tạo được chứng chỉ DTLS. Môi trường không cho phép chạy thử DPAPI ngoài sandbox. Không đánh dấu đã xác minh ghim qua khởi động lại. Workflow Windows cá nhân chạy thêm nhóm `pages::clips::` kể cả bài giao diện.
- Bản Portable 0.2.34 đạt 73/73 ở Oyen GPU và Glass phần mềm sáng, tối. Glass GPU sáng và đổi sáng/tối đạt 71/73, trượt `glass-lens` ở `game-stats` và `game-stats-allow`. Trên bản thử có ghim, cùng ngưỡng kiểm tra, Glass GPU 96 DPI sáng, tối và đổi sáng/tối cùng Glass phần mềm 192 DPI sáng đều đạt 73/73. Chưa đo CPU, RAM, GPU lúc nghỉ vì có phiên Oyenza đang chạy. Chưa cài thay phiên đó. Gói gần nhất vẫn là 0.2.34.

## Chuẩn bị kiểm thử 0.2.39 · 30/12/2026 · Nhánh thử Windows

- Nhánh `feature/settings-backup` có năm commit mã sau `origin/latest` (`e4b89bb`). Kiểm tra `git diff --check` đạt. Trên Windows, dùng artifact `poni-exe` của [CI nhánh thử](https://github.com/ryuhasba67/oyenza-studio/actions/workflows/ci.yml?query=branch%3Afeature%2Fsettings-backup) hoặc chạy `cargo run --locked --release -p poni` từ thư mục repo. Thoát ứng dụng cũ trước khi thử. Hai gói trong `builds/0.2.34/` vẫn là bản phát hành cũ.

- Trên Linux, PowerShell 7 chạy lại sáu ca `tools/test-portable-update.ps1` trong thư mục tạm, gồm sai mã băm, sai phiên bản, hủy, đường dẫn ra ngoài thư mục, hoàn tác và thành công. Mẫu giả lập bộ đếm GPU đạt. Kiểm tra bộ chọn gói với phản hồi API đã lưu của 0.2.34 đạt cho cả Setup và Portable.
- Bài `settings_search_toggle_and_escape_at_four_scales` dùng cửa sổ 440 DIP, nhập truy vấn, đổi công tắc ngay trong kết quả, nhấn Esc và chuyển sang Backup & Restore. Workflow cá nhân chạy riêng bài này với sáu bài giao diện cũ. Chờ kết quả chạy trên Windows.
- Trên máy Windows thử nghiệm, ghi trạng thái tự ẩn taskbar ban đầu. Thử cả bật và tắt tự ẩn. Khi thay taskbar, kiểm tra lại sau khi khởi động lại Explorer, thoát bình thường và dừng đột ngột tiến trình giao diện. Kiểm tra cả thanh phụ và trạng thái tự ẩn ban đầu sau khi thoát.
- Kiểm tra xuất, thay font, vị trí đảo, thứ tự tab, ghim Start, thư mục và phím tắt, rồi khôi phục. Đóng mở lại ứng dụng, so với cấu hình đã xuất. Dùng bản dự phòng vừa được chọn trong Explorer để quay về cấu hình trước lúc khôi phục. Thử hủy và tệp JSON bị cắt. Xác nhận dữ liệu cá nhân còn nguyên.
- Đo hai lần với bộ dựng mặc định và `PONI_RENDERER=software` trên cùng máy. Dùng `tools/ci-weight.ps1` với thư mục đầu ra riêng cho từng lần. So sánh cùng trạng thái nguồn và tần số quét. Ghi riêng trường hợp Windows không cung cấp số đo GPU.

## Nhật ký 0.2.38 · 30/12/2026 · Cục bộ

- Advanced settings có tám nhóm. General chứa cả nhạc, thông báo, pop-up và tập trung. Island chứa tùy chọn tab. Phím tắt chuyển sang Shortcuts, tiết kiệm tự động và lịch sử System sang Performance. Bấm ô tìm hoặc Ctrl+F, gõ các từ trong tên nhóm, nhãn, mô tả hoặc lựa chọn. Đổi giá trị ngay trong kết quả. Esc xóa truy vấn trước khi đóng cửa sổ.
- Backup & Restore xuất tệp JSON riêng vào thư mục `Backups` cạnh `settings.json` rồi chọn tệp trong Explorer. Chỉ nhập tệp đáng tin cậy vì có đường dẫn ứng dụng ghim và tên thư mục. Giữ riêng tài khoản, lịch sử, danh sách người gửi thông báo, dữ liệu clipboard, đề xuất gần đây và bộ nhớ đệm ghim Explorer. Giữ tùy chọn Win+V và đồng bộ ghim.
- Khi khôi phục, giới hạn 2 MiB, kiểm tra phiên bản, các trường, kích thước, màu, font và đích ghim cục bộ hoặc AppsFolder. Không áp dụng khi cấu hình trên đĩa đã thay đổi hoặc không thể lưu bản dự phòng. Chỉ cập nhật giao diện sau khi ghi tệp thành công. Explorer chọn bản dự phòng để có thể khôi phục lại.
- Linux đạt 811 bài, một bài bỏ qua theo khai báo. Kiểm tra dữ liệu riêng tư, lỗi ghi bản dự phòng, dữ liệu sai và 99 vị trí đảo khi chuyển qua JSON. Sửa trường hợp từ chối nhầm tọa độ do độ chính xác số thập phân. Kiểm tra chéo Windows gồm mã kiểm thử đạt với 403 cảnh báo. Kiểm tra YAML, tên bảy bài giao diện của workflow cá nhân, notices và SHA-256 của hai gói 0.2.34 đều đạt.
- Bản thử x64 MinGW sau Settings đạt với 567 cảnh báo. Dùng chung bộ đọc cấu hình khi nhập JSON giảm EXE từ 7.332.352 xuống 7.304.704 byte, tăng 180.736 byte so với bản thử 0.2.34. Xác nhận chuỗi giao diện và kênh cập nhật trong EXE. Wine trên máy thiếu CoreMessaging.dll. Không dùng bản thử làm Setup hay Portable.
- Không thêm phụ thuộc, luồng hoặc lịch chạy nền. Tìm kiếm chỉ duyệt các mục khi có truy vấn và Settings vẽ lại. Chưa có số đo Windows, chưa chạy lại CI hoặc phát hành.

## Nhật ký 0.2.37 · 30/12/2026 · Cục bộ

- Công tắc Automatic power saving mặc định tắt. Khi bật, dùng pin hoặc có game phía trước sẽ dừng hiệu ứng liên tục của Aura, trang trí mùa, Oyen và thanh nhạc, tạm ngừng chụp hình nền Glass. Hoãn làm mới thời tiết khi chơi game. Nhận diện game khi tắt Overlay cũng hoạt động độc lập với bộ đếm FPS. Dùng lại sự kiện có sẵn, không thêm luồng hay bộ hẹn giờ.
- Linux đạt 808 bài, một bài bỏ qua theo khai báo. Mô phỏng riêng 128 tổ hợp nguồn điện, game, Overlay, tiết kiệm và trạng thái vắng mặt bằng hai hàm trích từ mã ứng dụng. Kiểm tra chéo Windows gồm mã kiểm thử đạt, 403 cảnh báo. Notices đạt. Cần đo trên Windows thật.

## Nhật ký 0.2.36 · 30/12/2026 · Cục bộ

- Search giữ lựa chọn bằng loại và đích qua các lần vẽ. Nếu đích biến mất, Enter không mở nhầm kết quả thay thế. Start tìm lại ứng dụng đã chọn theo đường dẫn khi danh sách cập nhật. Thả ngoài cửa sổ Start hủy thao tác, còn thả bên ngoài thư mục nhưng trong cửa sổ vẫn đưa ứng dụng ra Pinned.
- Linux đạt 807 bài, một bài bỏ qua theo khai báo, gồm khớp tiếng Việt, tên chính xác, tiền tố, hậu tố EXE và kết quả đến muộn. Kiểm tra chéo Windows đạt, 403 cảnh báo. Cần xác minh tương tác thật và phím tắt với ứng dụng portable trên Windows.

## Nhật ký 0.2.35 · 30/12/2026 · Cục bộ

- Gỡ bộ phân tích tiếng Nhật của Windows, từ điển 3.790.036 byte trong kho mã, công cụ tạo từ điển, vibrato, giao diện và bài thử riêng. Từ điển vốn không nằm trong bộ cài. Chỉ dùng ruzstd khi kiểm thử. Giữ nhận diện kana để tránh áp pinyin cho lời có kana. Không xóa tệp hay cài đặt của người dùng.
- Chuyển bài thử Oyen sang tiếng Hàn và bỏ bước CI cố bật Prayer Times đã ngừng hỗ trợ. Không thay đổi định dạng cấu hình cũ. Kiểm tra YAML, notices và 805 bài Linux đạt, một bài bỏ qua theo khai báo. Chạy riêng hai bài kiểm tra lời bài hát trên Linux, gồm mẫu Hàn, Trung, Việt và lời có kana. Kiểm tra chéo Windows với `cargo wcheck --tests --locked --offline` đạt, 403 cảnh báo. Chưa chạy CI Windows của nhánh cục bộ.
- Biên dịch chéo x64 MinGW phần tối ưu trước thay đổi Search đạt với 567 cảnh báo. Tệp thử 7.076.352 byte, giảm 47.616 byte so với lần biên dịch chéo 0.2.34. Không thấy bộ phân tích hoặc từ điển tiếng Nhật trong EXE. Đây chưa phải gói cài.
- Hai lần chớp mắt 160 ms và một lần vẫy tai 350 ms giữ chu kỳ 6,5 giây. Mô phỏng lịch vẽ trong ba cử động ở 60/120/144/240 Hz lần lượt từ 75/147/177/291 xuống 24/24/28/24 khung, tính cả khung kết thúc. Đây là mô phỏng riêng chuyển động nghỉ. Không quy đổi thành CPU hoặc số lần đánh thức thực tế.
- Dùng lại lịch hẹn khi hạn không đổi, dừng hẹn khi không còn việc, bỏ yêu cầu vẽ thừa từ thông báo và kiểm tra thứ tự cửa sổ. Dùng số khung cuối cho bộ nhớ đệm ảnh. Không thêm luồng hoặc bộ hẹn giờ. Ghi thời gian từ khi vào ứng dụng đến lần hiện đảo đầu tiên. `tools/ci-weight.ps1` đọc mức sử dụng trung bình của engine GPU bận nhất của tiến trình nếu Windows cung cấp bộ đếm. PowerShell 7 đạt các mẫu giả lập kể cả thiếu dữ liệu.
- Đường phân cách của nền mẫu Glass sáng gần như đồng màu tại mép Game Stats cao 42 DIP. Bổ sung chỉ báo tab để thấu kính có chi tiết để bẻ cong, giữ nguyên shader và ngưỡng kiểm tra. Thử công thức dịch điểm trên Linux ở 100/125/150/200% DPI, mẫu cũ trượt, mẫu mới đạt. Cần thử lại cả ba chế độ Glass trên Windows.
- Mốc so sánh khi nghỉ trên máy GitHub cho R30 là 56,6 MiB working set, 16,2 MiB private, 4,31 triệu chu kỳ/s và 36,6 lần đánh thức/s. Setup R30 (NSIS) 4.664.132 byte, Portable 4.394.573 byte. Setup 0.2.34 dùng Inno Setup chứa MSIX.

## Nhật ký 0.2.34 · 30/12/2026 · Đã phát hành

- [Windows x64](https://github.com/ryuhasba67/oyenza-studio/actions/runs/52684235206) đạt kiểm thử UI, cập nhật và hoàn tác Portable. Nâng cấp từ R30 qua Setup và Portable đều chạy đúng tệp thực thi, đạt 73/73 trạng thái mỗi gói. Listener thông báo MSIX phản hồi. Chưa thử cấp quyền và thao tác tương tác trên máy cá nhân.
- Setup 5.831.917 byte, Portable 3.602.867 byte. Đã đối chiếu artifact và SHA-256 với GitHub. Mã cập nhật đọc được API công khai, chọn đúng gói khi giả lập phiên bản cũ và không đề nghị cập nhật cho 0.2.34.
- [CI chung](https://github.com/ryuhasba67/oyenza-studio/actions/runs/52684235137) đạt các bài đơn vị Linux và Windows. Khi nghỉ, working set 57,3 MiB, CPU 7,33 triệu chu kỳ/s và 41,4 lần đánh thức/s vượt mục tiêu. Glass sáng đạt 71/73, trượt hai cảnh Game Stats. Glass tối và đảo màu đạt 73/73. Bài thử bật Prayer Times đã lỗi thời vì fork không còn bật tiện ích đó.

- Trên `feature/windows-roadmap`, làm mới Search khi cần và tìm không dấu (`ba8e04b`), bỏ ứng dụng macOS (`8b4b721`), thêm kiểm tra gói (`bd7eb63`) và đồng bộ phiên bản (`a7a5355`). Đối chiếu SHA-256 của cả hai tệp R30 với GitHub. MSIX trong Setup R30 có phiên bản 0.2.33.30 và cùng định danh, publisher, kiến trúc x64, ID ứng dụng với mẫu 0.2.34.0.
- Phông chữ (`b65ca85`) giữ bốn độ đậm Outfit. Chín tệp tùy chọn tải thử trùng SHA-256 với R30, tổng 2.263.052 byte, đủ 146 ký tự tiếng Việt kiểm tra. Outfit dùng phông thay thế của Windows khi thiếu ký tự. Start (`9144427`) thêm F2, dán tên, đổi giữa bảy icon, Enter lưu và Esc hủy.
- Thay luồng cập nhật ứng dụng bằng GitHub Releases của fork, tách khỏi dữ liệu website gốc. Kiểm tra tên gói, phiên bản, dung lượng và SHA-256 do GitHub cung cấp. Đây là kiểm tra toàn vẹn, không phải chữ ký độc lập của tác giả. CI của fork tạo gói để kiểm tra và không tự đăng khi gắn tag.
- Linux chạy `cargo test --locked --offline --workspace` đạt 832 bài, bỏ qua `prayer::tests::fit_muhammadiyah` theo khai báo. `cargo wcheck --locked --offline --tests` đạt với 403 cảnh báo. PowerShell 7 đạt sáu mô phỏng cập nhật Portable, gồm khôi phục khi thay tệp lỗi. Bộ thử MSIX giả lập chấp nhận mẫu hợp lệ, từ chối bốn mẫu sai. Kiểm tra YAML, design tokens và notices đạt.
- `cargo wbuild --offline --locked` biên dịch chéo MinGW x64 thành công với 567 cảnh báo. Tệp thử `poni.exe` 7.123.968 byte có chuỗi 0.2.34, FileVersion và ProductVersion số 0.2.34.0, API của fork, trình cập nhật Portable và bốn phông Outfit. Không thấy địa chỉ feed cũ hoặc chín tệp phông tùy chọn trong EXE. Thử riêng qua pipe với tiến trình tạm trên Linux đã xác nhận helper chờ thoát và thay tệp trong thư mục có dấu tiếng Việt, mô phỏng bước mở lại.
- Wine 9 thiếu CoreMessaging.dll nên không chạy được bộ thử giao diện. Kết quả Windows của tag được ghi riêng ở đầu nhật ký.

### Ghi nhận từ nhánh giao diện trước khi tiếp tục

- Thêm `feedback.rs` dùng lò xo và đồng hồ khung hình hiện có. Icon màn hình sáng lên khi nhấn trong Control và Show desktop. Nút media, loa, mic, slider âm lượng, mixer, tua nhạc và RGB phản hồi theo thao tác. Tab, nút viên, bộ chọn, tăng giảm, công tắc, Tasks, Clipboard, thông báo, Shelf, System và các dòng Search dùng phản hồi tương ứng. Mũi tên Hidden items giữ cơ chế đảo chiều riêng.
- Khi bật Follow island theme, Kuromi có hai đầu lâu nghiêng ngược chiều, mũi tim và cánh dơi. Thanh ngắn còn một, thanh hẹp ẩn cánh và thanh sát mép trên thu nhỏ họa tiết. Dùng vị trí tổ ong Honey, giữ vùng bấm cũ. Đã xem bản dựng SVG từ mã vẽ trên thanh mẫu, lưu cục bộ ở `design-review/kuromi-rim.png`.
- Slider âm lượng chỉ gửi mức mới khi con trỏ đổi vị trí hoặc bắt đầu thao tác khác. Bộ trộn nhận diện phiên bằng ID để tránh nhầm ứng dụng khi danh sách đổi thứ tự.
- Không thêm crate, luồng, bộ hẹn giờ hay yêu cầu mạng. Trạng thái chuyển động của nút được dọn khi rời đi và đã dừng. Chưa đo RAM, CPU, GPU, kích thước bản dựng hoặc kiểm tra cảm giác bằng chuột thật.
- Trên Linux, `cargo test --locked --offline -p poni` đạt 5/5. Bộ thử Rust cục bộ đạt 15/15, trùng 3 bài feedback với bộ trên. Gồm logic slider, vị trí họa tiết, đường vẽ icon và mô phỏng nhấn ở 60/120/144/240 Hz. `cargo wcheck --locked --offline --tests` đạt, còn 417 cảnh báo như trước thay đổi. `python3 tools/make_notices.py --check` đạt.
- Chưa chạy các bài Windows dùng cửa sổ thật. Thử `noel_snow_tracks_the_dock_without_moving_its_buttons` với Kuromi, Honey ở 100% và 200% DPI, `notch_search_keys_and_full_row_hover`, `hidden_items_rapid_toggle_during_close`, `dock_interaction_and_rendering` và kiểm tra Direct2D ở cả hai bộ dựng hình. Kiểm tra Animation effects tắt, Battery Saver, hủy nhấn, không gửi lệnh hai lần, không bật lại đồng hồ khi nghỉ.

## Round 30 · 29/12/2026 · Tổ ong trên taskbar

- Khi bật Follow island theme với Honey, viền taskbar có hai tổ ong vàng nghiêng về hai phía. Thanh ngắn có một tổ và tổ ong thu nhỏ khi thanh sát mép trên màn hình. Họa tiết đi theo viền, không thay đổi vùng bấm hoặc thêm bộ hẹn giờ.
- Đã kiểm tra giao diện trên cửa sổ ẩn ở 100% và 200%, gồm thanh ngắn và thanh đặt ở mép trên. 12 ảnh của Sakura, Noel và Kuromi giữ nguyên. Bảy bài kiểm tra logic đều đạt.
- Bản Windows x64 0.2.33.30 tại builds/R30/ kèm SHA256SUMS.txt. Setup 4.664.132 byte, Portable 4.394.573 byte. Đã kiểm tra phiên bản, chữ ký MSIX tự ký và cùng SHA-256 của poni.exe với bản thử Honey đã duyệt. Cả hai gói qua 73/73 cảnh với Honey, dùng bộ dựng hình phần mềm từ MSIX và GPU từ Portable. Chưa cài đè.

## Round 29 · 29/12/2026 · Start, Search, chủ đề và Aura

- Start cập nhật ghim từ Explorer khi mở. Recommended nhận shortcut mới tạo qua Arke. Search tìm được ứng dụng portable theo tên tệp, kể cả khi tên chứa chữ uninstall. Kéo thả để sắp xếp ứng dụng, tạo thư mục, thêm hoặc lấy ứng dụng ra khỏi thư mục. Thư mục có hoạt ảnh khi mở và đóng.
- Thêm Kuromi, Honey và bảy phông chữ viết tay hỗ trợ tiếng Việt. Aura có màu theo chủ đề, bảng màu và RGB tùy chỉnh. Độ rộng Soft, Wide và Extra wide lần lượt là 20, 32 và 44 DIP. Giảm biên độ trôi ngang của Soft để ánh sáng liền mạch.
- 23 bài kiểm tra liên quan đến Aura, hiệu ứng và cài đặt đều đạt. Trong lượt kiểm tra Start và Search trước đó, ba bài HTTP và DPAPI vẫn lỗi như các vòng trước. Xem target/qa-start-arke/ và target/qa-aura-spread/.
- Bản Windows x64 0.2.33.29 tại builds/R29/ có SHA256SUMS.txt. Setup 4.661.866 byte, Portable 4.392.713 byte, kèm giấy phép phông chữ. Đã kiểm tra phiên bản, chữ ký MSIX tự ký và cùng SHA-256 của poni.exe trong hai gói. Honey từ MSIX dùng bộ dựng hình phần mềm và Kuromi từ Portable dùng GPU đều đạt 73/73 cảnh. Chưa cài đè hay đo RAM nghỉ.

## Round 28 · 27/12/2026 · Phản hồi của Hidden items

- Mũi tên đổi hướng theo lần nhả chuột hợp lệ cuối cùng, kể cả khi khay còn đang thu lại. Hướng mũi tên theo cạnh đặt taskbar. Các lần bấm giữa hai khung hình chỉ tạo một đích đến. Hoạt ảnh đổi chiều từ độ hiển thị hiện tại và mất tối đa 110 ms ở tốc độ Normal theo đồng hồ hoạt ảnh.
- Khi đã có icon, bấm mũi tên chỉ thay đổi lưới Hidden items. Dock dùng lại icon đến khi nhận cập nhật khay, không quét lại danh sách cửa sổ hay yêu cầu tìm icon thiếu sau mỗi lần bấm. Cập nhật đến lúc đang giữ chuột được xử lý sau khi nhả. Không thêm luồng hoặc bộ hẹn giờ.
- Tái hiện trên R27 ở 60 Hz khi vừa bấm mở lại nhưng độ hiển thị vẫn giảm từ 88,11% xuống 81,51%. Bài `hidden_items_rapid_toggle_during_close` mở rộng đạt 10/10 lượt với cửa sổ ẩn trên Windows. Đã thử bốn cạnh, mô phỏng 60/144/240 Hz, 19 lần bấm giữa hai khung hình, kiểm tra không đảo chiều sau khi nhả và khay trống trong lúc nhấn. Xem `target/r28-before.log`, `target/r28-final.log` và `target/r28-tray-*.log`.

- Bản Windows x64 0.2.33.28 lưu tại `builds/R28/` kèm `SHA256SUMS.txt`. Setup 3.587.330 byte (tăng 250 byte so với R27), Portable 3.341.472 byte (tăng 664 byte). Đã kiểm tra phiên bản, chữ ký MSIX tự ký và SHA-256 của `poni.exe` trong hai gói trùng nhau. Chưa cài đè, đo RAM nghỉ hay thử bằng chuột thật trên desktop chính.

## Round 27 · 27/12/2026 · Sửa lỗi đóng mở Hidden items

- Khi người dùng giữ chuột để bấm tiếp, hoạt ảnh đóng có thể kết thúc trước khi nhả chuột. Trước đây taskbar đánh dấu khay đã đóng trong khi danh sách icon và vị trí vẫn thuộc khay mở, gây truy cập vượt mảng. Giờ trạng thái khay chỉ đổi cùng lúc với bố cục. Không thêm bộ hẹn giờ hoặc luồng nền.
- Chỉ kiểm thử Hidden items bằng cửa sổ ẩn trên Windows. Đã tái hiện lỗi tại `dock_host.rs:1279` trên R26. Sau khi sửa, bài `hidden_items_rapid_toggle_during_close` đạt 7/7 lượt, gồm bấm liên tục ở bốn cạnh, đảo chiều hoạt ảnh, giữ hoặc hủy nhấn, bấm hai lần giữa hai khung hình và khay hết icon. Xem `target/r27-hidden-before.log`, `target/r27-hidden-after.log` và `target/r27-tray-*.log`.
- Bản Windows x64 0.2.33.27 lưu tại `builds/R27/` kèm `SHA256SUMS.txt`. Setup 3.587.080 byte (giảm 190 byte so với R26), Portable 3.340.808 byte (giảm 112 byte). Đã xác minh phiên bản, chữ ký MSIX tự ký và SHA-256 của `poni.exe` giống nhau trong hai gói. Chưa cài đè hay đo RAM lúc nghỉ.

## Round 26 · 27/12/2026 · PowerShell, menu và chọn cửa sổ

- Terminal và Terminal (Admin) mở shortcut Windows PowerShell trong Start giống Search của notch. Nếu thiếu shortcut thì mở trực tiếp PowerShell trong thư mục hệ thống. Bản Admin vẫn dùng `runas`.
- Menu taskbar, Start và Windows options phân màu các lệnh gỡ, xóa, đóng và tắt máy. Noel dùng xanh bạc hà và đỏ, Sakura dùng hồng và vàng. Menu gốc của notch và khay hệ thống dùng chấm màu bên cạnh lệnh.
- Khi nhả chuột trong cùng icon của app nhiều cửa sổ, chuyển động nhỏ không còn bị tính là kéo sắp xếp. Bảng chọn bám theo nhóm cửa sổ khi Windows cập nhật taskbar. Rê chéo qua icon bên cạnh có thời gian sang bảng chọn trước khi đổi nhóm. Dùng lại bộ hẹn giờ sẵn có, không thêm tác vụ chạy lúc nghỉ.
- Clipboard dùng icon dán. Search có icon thùng rác và vẫn yêu cầu xác nhận gỡ ứng dụng. Cả hai có tooltip khi rê chuột. Đã ghi quy ước vào `AGENTS.md`. Search dùng ↑ và ↓ để chọn, Enter để mở, giữ lựa chọn theo đích khi kết quả file đến muộn.
- 395 bài kiểm thử poni đạt. Ba lỗi HTTP và hồ sơ Windows trùng với R25. Chạy riêng sáu bài giao diện đều đạt, gồm thử nhả chuột lệch 7 px, trỏ vào hai ảnh xem trước và nhập phím trên Search. Xem `target/r26-final.log` và `dist/round26/`. Chưa thử UAC, dán từ lịch sử thật, rê chuột trên desktop chính hay đo RAM nghỉ.

- Bản x64 0.2.33.26 ở `D:\Suihm\Oyenza-Studio-R26-Setup.exe` (3.587.270 byte, tăng 3.329 byte) và `D:\Suihm\Oyenza-Studio-R26-Portable.zip` (3.340.920 byte). Đã kiểm tra chữ ký MSIX tự ký, DPI PerMonitorV2 và đối chiếu cùng poni.exe (6.906.368 byte). Sakura từ MSIX và Noel từ portable đều đạt 73/73 cảnh phần mềm ngoại tuyến. Chưa cài đè hay phát hành.

## Round 25 · 27/12/2026 · Cuộn mượt, Alt+Tab và sắp xếp tab

- Start, All apps, thư mục và menu dài cộng dồn quãng cuộn và giảm tốc khi đến đích. Nhấn chuột sẽ dừng cuộn để giữ đúng mục. Clipboard và Today dùng chung chuyển động với Tasks. Cuộn tiếp tục dùng đồng hồ sẵn có và dừng khi đến đích.
- Alt+Tab dùng thẻ bo góc, viền theo màu theme và hàng icon để hủy, lùi, tìm, tiến và đóng cửa sổ đã chọn. Windows DWM vẫn cấp ảnh xem trước. Chỉ tạo bề mặt vẽ khi cần hiển thị.
- Kéo tab trực tiếp trên notch, thả để lưu `tab_order` theo khóa trang. Giữ các tab ẩn trong thứ tự đã lưu. Đổi tab bằng con lăn và hướng trượt theo thứ tự mới. Ghim và bánh răng vẫn nằm bên phải.
- 393 bài poni đạt, 3 lỗi như vòng trước ở HTTP và hồ sơ Windows. 558 bài lõi ngoại tuyến đạt. Năm bài giao diện riêng đạt, có kiểm tra kéo thả qua bộ dựng hình và cuộn trong thư mục. Ảnh thử ở `dist/round25/`. Chưa thử Alt+Tab với cửa sổ thật, GPU hay đo RAM nghỉ.
- Bản x64 0.2.33.25 tại `D:\Suihm\Oyenza-Studio-R25-Setup.exe` (3.583.941 byte, tăng 19.303 byte) và `D:\Suihm\Oyenza-Studio-R25-Portable.zip` (3.338.480 byte). Đã kiểm tra chữ ký MSIX tự ký, DPI PerMonitorV2 và cùng poni.exe (6.905.344 byte) trong hai gói. Sakura từ MSIX và Noel từ portable đều đạt 73/73 cảnh phần mềm ngoại tuyến. Không cài đè hay phát hành.

## Round 24 · 27/12/2026 · Start, phím tắt và chuyển động

- Cài Ponytail ở `.agents/skills/ponytail` của dự án. Tham khảo cách chuyển động và lớp nền của Smooth cùng video `improve-effect.mp4`. Dùng lại đồng hồ, lò xo, DWM và HostBackdropBrush của Oyenza. Giảm đỉnh zoom từ 34% xuống 17%, tính vùng phóng theo từng nút, thêm chuyển động mở và đóng khay ẩn, trượt vùng sáng qua lựa chọn, chỉnh tint Glass.
- Chuẩn bị ghim và danh sách ứng dụng trên luồng nền khi bật dock có Start. Chuyển Windows Start xuống chân trang, thêm chú thích cho các nút, ảnh và email theo tài khoản Windows. Nhận diện Settings khi chạy trong ApplicationFrameHost. All apps trượt ngang và chỉ lọc ứng dụng. Notch tìm cả 55 mục Settings, file trong chỉ mục Windows và có lối tìm toàn máy trong Explorer.
- Taskbar → Shortcuts bật mặc định Win+V và Alt+Tab, có công tắc riêng. Dùng lại hook bàn phím, hoạt động cả khi tắt dock. Tab Clipboard đọc lịch sử Windows khi mở, xóa bản xem trước khi đóng. Alt+Tab xem trước cửa sổ, gõ để lọc, Del gửi yêu cầu đóng, Esc hủy. Không thêm timer hay dịch vụ theo dõi clipboard.
- 392 bài poni đạt, 3 lỗi HTTP và hồ sơ Windows như vòng trước. Chạy riêng 4 bài cửa sổ ẩn đều đạt, gồm cả rê chuột mô phỏng 60/144/360 Hz. 558 bài lõi ngoại tuyến đạt, 1 bỏ qua, 34 lọc ra do nhóm PairDrop lỗi và PhoneDrop chờ kết nối. Xem `target/r24-final.log`, `target/r24-core-local.log` và `dist/round24`. Chưa thử phím tắt toàn hệ thống trên desktop chính, dán lịch sử thật hay đo RAM nghỉ.
- Bản x64 0.2.33.24 tại `D:\Suihm\Oyenza-Studio-R24-Setup.exe` (3.564.638 byte, tăng 30.792 byte) và `D:\Suihm\Oyenza-Studio-R24-Portable.zip` (3.316.920 byte). Hai gói giải nén có cùng poni.exe (6.863.872 byte). Đã xác minh chữ ký MSIX tự ký, quyền thông báo và DPI PerMonitorV2. Sakura từ MSIX và Noel từ portable đều đạt 73/73 cảnh phần mềm ngoại tuyến. Chưa cài đè hay phát hành.

## Round 23 · 25/12/2026 · Phụ kiện mèo Noel và Sakura

- Mèo trên notch và Start đội mũ Noel hoặc cài nhành hoa Sakura theo chuyển động đầu. Taskbar dùng Follow island theme và Start logo → Oyen. Sakura dùng nền đỏ rượu, điểm nhấn #FF859A, hoa trên mép taskbar và cánh hoa rơi trong 2,9–4,6 giây. Hiệu ứng dùng đồng hồ sẵn có như tuyết Noel, dừng khi mở rộng, ở bảng game, ẩn notch, khóa máy, tắt màn hình hoặc tiết kiệm pin. Không thêm luồng, timer hay crate.
- Hai theme qua 73/73 cảnh mỗi theme trên bộ dựng hình phần mềm ở 96 DPI, ngoại tuyến. Kiểm tra riêng taskbar qua với ảnh nghỉ, nghe nhạc, game và ban đêm ở `dist/round23/`. Test chung poni qua 390, bỏ qua 17, lỗi 2 HTTP và 1 bảo vệ dữ liệu Windows giống log trước. Xem `target/r23-all.log`. Chưa đo RAM nghỉ hay kiểm tra GPU ở vòng này.
- Bản x64 0.2.33.23 chép ra `D:\Suihm\Oyenza-Studio-Noel-Sakura-Setup.exe` (3.533.846 byte, tăng 7.952 byte so với Noel) và `D:\Suihm\Oyenza-Studio-Noel-Sakura-Portable.zip` (3.285.384 byte). Đã giải nén, đối chiếu SHA-256 và xác minh chữ ký MSIX tự ký cùng quyền thông báo. Hai gói chứa cùng poni.exe (6.796.288 byte). Bản portable chạy độc lập, qua 73/73 cảnh Sakura sau giải nén, không đăng ký đọc thông báo. Dùng Setup nếu cần thông báo Windows. Không cài đè hay phát hành.

## Round 22 · 25/12/2026 · Noel và System

- Thêm tuyết ở notch và taskbar. Bỏ các tính năng Add-on trừ System, chuyển công tắc System sang Tabs, giữ các tab ngoài và tắt tự động cập nhật. Setup cục bộ 0.2.33.22 nằm ở `dist/noel/setup/`.

## Round 21 · 25/12/2026 · Bỏ ghim Start, tiếng Việt trong PowerShell và menu chuột phải

- Windows trả về `0x80070005` khi gọi lệnh từ menu. Nếu đúng lệnh `UnpinFromStartScreen` bị từ chối, Oyenza lưu riêng đường dẫn trong `dock_options.hidden_start_pins` và cập nhật ngay Start trên các màn hình. Lọc sau khi chia thư mục để giữ đúng nhóm. Nút Restore pins hiện lại tất cả mục đã ẩn trong Oyenza. Ghim taskbar và Recommended độc lập.
- Máy thử không có wt.exe. Windows PowerShell mở trực tiếp dùng Lucida Console và bảng mã 437. Khi thiếu Windows Terminal, Win+X mở PowerShell qua cmd hệ thống với UTF-8 trong phiên đó. Thử cửa sổ Admin ẩn cho kết quả Consolas, 65001 cho cả nhập và xuất, đọc lại đúng “Tiếng Việt đầy đủ dấu” từ bộ đệm console. Chưa gõ Telex trực tiếp bằng VKey.
- Qua 430 bài poni mặc định ngoài sandbox và 24 bài settings của poni-core. Chạy riêng 5 bài desktop gồm Start export, tương tác dock với icon khay thử nghiệm, Win+X, nhóm cửa sổ và chuột Game Mode. Kiểm tra vùng bấm, mã lệnh menu, xác nhận nguồn và End task, ẩn rồi khôi phục ghim trong bộ nhớ. Không thay đổi ghim Windows hoặc thực thi lệnh phá hủy. Log ở `target/r21-*`, ảnh riêng tư ở `dist/round21-shots/`.
- Setup x64 0.2.33.21 trong `dist/round21/` có MSIX tự ký và quyền thông báo. Đã giải nén, kiểm tra chữ ký, chứng chỉ, phiên bản và nội dung gói. Bản chép ra `D:\Suihm\Oyenza-Studio-Setup.exe` khớp SHA-256. Chưa cài đè hoặc phát hành.
- Setup 4.497.876 byte, tăng 5.156 byte so với Round 20. `poni.exe` 8.778.240 byte, tăng 9.216 byte. Không thêm crate, timer, luồng nền hay tác vụ mỗi khung hình. Chưa đo RAM nghỉ.

## Round 20 · 24/12/2026 · Chuột xuyên qua notch khi hiện chỉ số game

- Chỉ bật WS_EX_TRANSPARENT trên cửa sổ nhận chuột của notch khi hiện bảng chỉ số Game Mode. Nhả capture nếu notch đang giữ chuột, bỏ thao tác kéo và các sự kiện click trái/phải còn trong hàng đợi. Khôi phục tương tác khi rời bảng chỉ số. Không thay đổi taskbar.
- Chỉ chạy hai test `game_mouse_` trong `target/r20-mouse-out.txt`, đều qua. Đã kiểm tra capture và khôi phục style trên cửa sổ Windows ẩn. Chưa thử trong game thật.
- Bản tự ký 0.2.33.20 trong `dist/round20/`. Đã xác minh MSIX và quyền thông báo, chép ra `D:\Suihm` và đối chiếu SHA-256. Setup 4.492.720 byte, ZIP portable 4.233.496 byte. Không thêm timer hay luồng, chỉ đổi style lúc vào và ra khỏi bảng chỉ số. Chưa đo RAM nghỉ, không cài đè.

## Round 19 · 24/12/2026 · Phím Win khi game ẩn taskbar

- Khi Start của dock bật, vẫn nhận phím Win lúc game toàn màn hình ẩn taskbar. Hiện thanh cùng menu Start của Oyenza trên màn hình có con trỏ và áp dụng lại chính sách ẩn ngay khi đóng. Khóa máy và tắt màn hình vẫn ngừng nhận phím.
- Chỉ kiểm tra taskbar. 64 unit test và hai bài riêng `start_and_win_x_anchors`, `dock_interaction_and_rendering` qua, gồm mô phỏng toàn màn hình, mở và đóng Start, ẩn lại và khóa máy. Chưa thử phím vật lý trong game. Không chạy self-test notch.
- Gói thông báo tự ký 0.2.33.19 qua `dist/build-round19.ps1`, đã kiểm tra chữ ký MSIX, quyền thông báo và đối chiếu SHA-256 sau khi chép ra `D:\Suihm`. Setup 4.493.208 byte, ZIP portable 4.233.392 byte. Không thêm timer, luồng hay tác vụ định kỳ. Chưa đo RAM nghỉ. Không cài đè bản đang chạy.

## Round 18 · 24/12/2026 · Win+X, Game Mode và Portable có thông báo

- Nhánh `fork-all`. Trên máy đang chạy MSIX 0.2.33.17. Giữ các thay đổi chưa commit. Không cài đè, đăng ký gói hay thay đổi quyền của máy.
- Chuột phải Start mở Win+X tại tâm icon Windows hoặc mèo trên màn hình chứa dock. Bấm trái vẫn mở bảng Start giữa thanh. Dock dọc giữ tọa độ gốc khi bảng Start nạp xong hoặc khi chuyển sang menu nguồn và quay lại. Chỉ dịch vào trong nếu chạm mép màn hình.
- Bật Game overlay để tự hiện các cột đã chọn ngay khi nhận diện game. Bỏ chế độ chỉ hiện mèo, thao tác bấm để thu gọn, phím Alt+Shift+F và tùy chọn Peeks. Cấu hình cũ có `game_peek` vẫn đọc được. Thông báo ngắn và thanh âm lượng nhường chỗ cho chỉ số. Giữ ưu tiên cho điều khiển ghi hình và ghi chú trực tiếp.
- Khi bật Follow island theme, Kuromi có hai đầu lâu nghiêng ngược chiều, mũi tim và cánh dơi. Thanh ngắn còn một, thanh hẹp ẩn cánh và thanh sát mép trên thu nhỏ họa tiết. Dùng vị trí tổ ong Honey, giữ vùng bấm cũ. Đã xem bản dựng SVG từ mã vẽ trên thanh mẫu, lưu cục bộ ở `design-review/kuromi-rim.png`.
- Slider âm lượng chỉ gửi mức mới khi con trỏ đổi vị trí hoặc bắt đầu thao tác khác. Bộ trộn nhận diện phiên bằng ID để tránh nhầm ứng dụng khi danh sách đổi thứ tự.
- Không thêm crate, timer hoặc luồng khi nghỉ. Trong game, bộ đo hệ thống cập nhật mỗi giây và chỉ chạy ETW nếu chọn FPS. Dừng đo khi khóa máy, màn hình tắt hoặc tiết kiệm pin và tự tiếp tục khi có thể. Khi rời game, bộ đo trở lại theo cấu hình System.
- Gói local 0.2.33.18 trong `dist/round18/` qua `dist/build-round18.ps1`. Hai file đã chép thẳng ra `D:\Suihm` và đối chiếu SHA-256. Setup 4.493.547 byte (giảm 1.655 so với Notifications Round 17), ZIP portable 4.233.495 byte, poni.exe trước ký 8.768.512 byte (giảm 2.560). Chưa đo RAM nghỉ do bản đang dùng vẫn chạy.
- Đã kiểm tra chữ ký hai MSIX tự ký, quyền `userNotificationListener`, hash file trong Setup, danh tính nhúng và các hash đăng ký portable. Portable dùng danh tính riêng. Thoát bản đang chạy, giải nén cả thư mục và chạy `Enable Notifications.cmd` một lần, rồi mở `poni.exe` cho các lần sau. Dùng `Unregister.cmd` trước khi chuyển thư mục. Chưa thử nhận thông báo trên hai bản mới hoặc đo FPS trong game thật.
- Test Windows qua 425 ca poni và 590 ca poni-core. Chạy riêng thành công `start_and_win_x_anchors` và `dock_interaction_and_rendering`. Kiểm tra vị trí cửa sổ Win+X qua GetWindowRect ở bốn cạnh, DPI 96/120/144/192, menu nguồn và Back. Log `target/r18-*.txt` và `target/r18-core.log`. Ảnh riêng tư của dock ở `dist/round18-shots/`.

- Self-test GPU trên bản cuối qua 152/152 cảnh mẫu, không có frame mẫu vượt ngưỡng 16 ms. Báo cáo ở `target/r18-final-smoke/report.json`, các ảnh 60–63 cho Game Mode.

## Round 17 · 24/12/2026 · Glass và menu chuột phải

- Đã build local trong `dist/round17/` bằng `dist/build-round17.ps1`. So với Round 16, Setup 3.415.866 byte (+7.481), Notifications 4.495.202 (+10.181), portable 8.771.072 (+17.408). SHA-256 của poni.exe trong MSIX tự ký 0.2.33.17 khớp portable và bản build. Không cài đè, commit hay push.
- Self-test GPU qua 152/152 cảnh, không có frame mẫu vượt 16 ms. Xem `target/round17-smoke/report.json`, `target/round17-units-out.txt` và `target/round17-dock-out.txt`.
- Trước khi sửa, notch đang dùng Glass, dock bật follow_theme và glass_blur, opacity 90%. Windows tắt Transparency effects. Dock chỉ theo accent, Start vẽ nền 99% và thiếu lớp mờ. Giữ nguyên thiết lập máy và ứng dụng.
- Follow island theme đồng bộ accent và bảng màu Glass của notch mở rộng theo chế độ sáng/tối của Windows. Taskbar, Start, menu chuột phải và menu con dùng chung màu nền. Với opacity 90%, lớp phủ taskbar khoảng 48%, Start và menu khoảng 69% để chữ dễ đọc. Hộp thoại folder và power có nền đậm hơn. Vẫn có thể tắt riêng Glass blur.
- Start và menu dùng chung compositor với dock, mỗi cửa sổ chỉ tạo lớp mờ bo góc trong lúc mở. Khi Start trượt và mờ dần, lớp mờ đi theo. Giảm độ che của backdrop nếu Windows tắt Advanced effects, dùng nền bán trong khi thiếu compositor. Tông màu theo notch, độ mờ phụ thuộc DWM. Không chạy thêm bộ chụp màn hình hoặc shader khúc xạ của notch.
- Chuột phải ứng dụng trong Start, folder, Recommended và Windows options trên dock dùng menu Oyenza. Đọc nhãn, trạng thái, nhóm lệnh và ID từ IContextMenu của Windows. Menu con nạp khi mở, dùng Back hoặc phím trái để trở lại. Vẫn giữ Shift, Pin/Unpin trên dock và Remove from Recommended. Với extension tự vẽ không có nhãn, thử lấy tên lệnh từ Windows, bỏ qua mục không xác định được tên. Menu do app khác tự mở từ khay hệ thống vẫn do app đó vẽ.
- Test Windows qua 424 ca poni và dock_interaction_and_rendering. Đã kiểm tra đổi theme trong khi mở Start, nền sáng/tối, menu ứng dụng trong thư mục, Recommended, điều hướng vào và trở lại từ menu con 7-Zip có 13 mục. Ảnh riêng tư ở `dist/round17-shots/` chỉ có lớp Oyenza, chưa ghép desktop DWM. Không gọi gỡ app hoặc thay đổi ghim thật.
- Khi bật Follow island theme, Kuromi có hai đầu lâu nghiêng ngược chiều, mũi tim và cánh dơi. Thanh ngắn còn một, thanh hẹp ẩn cánh và thanh sát mép trên thu nhỏ họa tiết. Dùng vị trí tổ ong Honey, giữ vùng bấm cũ. Đã xem bản dựng SVG từ mã vẽ trên thanh mẫu, lưu cục bộ ở `design-review/kuromi-rim.png`.
- Slider âm lượng chỉ gửi mức mới khi con trỏ đổi vị trí hoặc bắt đầu thao tác khác. Bộ trộn nhận diện phiên bằng ID để tránh nhầm ứng dụng khi danh sách đổi thứ tự.
- Không thêm crate, timer, luồng hay công việc định kỳ khi nghỉ. Đo 180 bước chuột trên dock ẩn trung bình 1.779.276 thread cycles/bước, Round 16 là 1.766.296. Chưa đo RAM nghỉ do bản đang dùng vẫn chạy.

## Round 16 · 24/12/2026 · đã build và kiểm tra local

- Gói local ở `dist/round16/` qua `dist/build-round16.ps1`. Setup thường 3.408.385 byte (+7.414), Notifications 4.485.021 (+14.118), portable 8.753.664 (+18.944) so với Round 15. MSIX tự ký 0.2.33.16, hash poni.exe trong gói khớp bản portable. Không cài đè, sửa bộ cài cũ, commit hay push.
- `target/round16-smoke/report.json` tự kiểm tra GPU qua 152/152 cảnh, exit 0, không có frame mẫu nào vượt ngưỡng 16 ms.

- Trên MSIX 0.2.33.15, Start và Oyen đều đang bật. Kiểm tra riêng cửa sổ dock thấy mèo lẫn giữa các app. Đưa nút mèo về đầu thanh như Round 14, giữ bảng Start giữa thanh. Không sửa thiết lập cá nhân hay bản đang chạy.
- Folder hiện thành hộp thoại trên Start, giữ nguyên vị trí và kích thước bảng phía sau. Cuộn riêng khi nhiều app. Đóng bằng nút ×, Esc hoặc bấm nền ngoài hộp thoại. Bấm ra ngoài Start đóng cả hai.
- Chuột phải app trong Start gọi IContextMenu của Windows qua AppsFolder và chuyển tiếp thông điệp menu con. App trên dock có thêm Windows options… trong menu đang có. Chạy TrackPopupMenu và InvokeCommand qua Deferred để vòng lặp Windows không giữ borrow App. Lệnh do Windows cung cấp tùy app, ví dụ Unpin from Start, Uninstall, Run as administrator. Shift + chuột phải yêu cầu lệnh mở rộng. Dùng menu của shortcut khi không tìm được app đăng ký tương ứng.
- Pin/Unpin from Oyenza taskbar dùng riêng danh sách ghim dock. Remove from Recommended lưu trong dock_options.removed_recommendations, không xóa file. Khi thử nghiệm chỉ đọc các lệnh, không gọi gỡ cài đặt hay thay đổi pin thật.
- Test Windows qua 422 poni + 590 poni-core. Lần chạy poni-core trong sandbox bị chặn socket, đã dừng lượt bị kẹt và chạy lại ngoài sandbox thành công. Log `target/round16-units-out.txt`, `target/round16-core-local.log`. Chạy riêng real_start_export và dock_interaction_and_rendering đều qua. Đã đọc 34 app (33 có icon), 15 ô, 7 thư mục. Kiểm tra nhãn Unpin from Start và Uninstall do Windows trả về cho Word trong Office và LocalSend trong Recommended. Có kiểm tra đổi nhãn Pin/Unpin trên dock bằng dữ liệu giả. Xem `target/round16-dock-out.txt` và ảnh riêng tư `dist/round16-shots/`, không commit.
- Không có crate mới, timer hay công việc mới lúc nghỉ. Chỉ tra menu Windows khi yêu cầu. Nếu shortcut không có ID, đối chiếu tên và đường dẫn đích trong AppsFolder. Một mẫu 180 bước chuột trên dock ẩn trung bình 1.766.296 thread cycles/bước, Round 15 là 1.837.784. Chưa đo RAM nghỉ vì bản cũ đang chạy.

## Round 15 · 24/12/2026 · đã build và kiểm tra local

- Thùng rác cạnh Hidden items dùng SIID_RECYCLER và SIID_RECYCLERFULL của Windows. Một đăng ký Shell chung cho các màn hình. Đọc trạng thái trên worker ngắn khi khởi tạo, nhận sự kiện, mở menu chuột phải và sau lệnh Empty. Giữ hộp xác nhận Windows, khóa Empty khi thùng trống.
- Căn giữa nút Start và menu theo trục dock. Win trái/phải đơn bật tắt Start ở màn hình có con trỏ hoặc dock khả dụng đầu tiên, kể cả khi dock tự ẩn. Bật theo tùy chọn Start của dock, độc lập với Win+1–9 (vẫn cần Replace Windows taskbar). Giữ Windows Start gốc qua nút trong menu. Bỏ qua phím do phần mềm gửi.
- Hàng dưới cố định gồm tài khoản Windows, Downloads, Settings và nguồn, theo ghi chú bàn giao vì không nhận được ảnh #1. Lệnh nguồn cần xác nhận lần hai. Chuột phải app trong Pinned, folder hoặc Recommended để mở, ghim/bỏ ghim trên dock hoặc xem vị trí file nếu có đường dẫn. Không sửa pin của Windows.
- Start dùng clock dock. Mở 190 ms, đóng 135 ms ở tốc độ Normal, trượt và mờ bằng bitmap có sẵn. Hover nâng icon trong 115 ms, sau khi đổi ô chỉ vẽ lại vùng đang chuyển động. Dừng khi xong hoặc khi khóa máy, tắt màn hình, tiết kiệm pin. Không thêm crate hay timer lặp. Hook bàn phím cũ hoạt động cả khi chỉ bật dock và Start.

### Kết quả kiểm tra và gói cài

- `poni.exe --selftest target/round15-smoke` exit 0. GPU qua 152/152 cảnh mẫu, danh sách slow_frames trống ở ngưỡng 16 ms. Xem `target/round15-smoke/report.json`.
- Build offline bằng môi trường và lệnh Round 14, đóng gói bằng `dist/build-round15.ps1`. Đã tạo `dist/round15/Oyenza-Studio-Notifications-Setup.exe` (MSIX test 0.2.33.15 tự ký), `Oyenza-Studio-Setup-0.2.33.exe` và `poni.exe`. Kiểm tra hash bản portable và file trong MSIX giống file build. Giữ nguyên Round 14 và bản đang chạy. Không commit, push hay phát hành.
- 421 test poni qua, 16 bỏ qua mặc định. Chạy riêng thành công real_start_export (34 app, 33 có icon, 15 ô, 7 thư mục) và dock_interaction_and_rendering. Kiểm tra Win trái/phải trong unit test, dock tự ẩn, 4 cạnh, DPI 96/120/144/192, so sánh hover với vẽ lại toàn khung, popup folder và Recommended, đọc trạng thái thật và render icon Windows cả hai trạng thái. Log trong `target/round15-units-out.txt`, `target/round15-export.txt`, `target/round15-dock-out.txt`. Ảnh cá nhân trong `dist/round15-shots/`, không commit.
- So với Round 14, setup thường 3.400.971 byte (+13.328), Notifications 4.470.903 (+10.507), portable 8.734.720 (+38.912). Một mẫu 180 bước chuột trên dock ẩn trung bình 1.837.784 thread cycles/bước, Round 14 là 1.787.926. Chưa đo RAM nghỉ của bản mới do app cũ đang chạy và dùng chung mutex. Cần thử phím Win vật lý với các app khác nhau, theo dõi khi thay đổi nội dung thùng rác từ Explorer và nâng cấp MSIX. Không xóa dữ liệu thật hoặc thực thi lệnh nguồn trong test.

## Round 14 · 24/12/2026 · đã build và kiểm tra local

- Workspace trên Windows, branch `fork-all` theo dõi `origin/store-fork`. Đã có nhiều thay đổi chưa commit từ trước Round 14, kể cả module dock mới. Giữ toàn bộ diff. Chưa merge, push, tag hoặc cài đè app đang chạy.
- Nạp môi trường bằng `. D:/Suihm/dev-tools/enter-oyenza-env.ps1`. Build test bằng `cargo test --offline --locked --release -p poni --target x86_64-pc-windows-gnu --no-run`. Đặt `PONI_DOCK_SHOTS` đến thư mục có sẵn, chạy test binary với `dock_interaction_and_rendering --ignored --nocapture` trên desktop. Log trong `target/round13-build.log`.
- User chốt chỉ ghim Thùng rác cạnh Hidden items, không thêm nút Pinned. Bỏ nền hover các nút, mèo lắc ngắn khi idle, nền và icon chạy chung tâm khi lướt. Game chỉ vẽ mèo tĩnh, bấm mới đo, bấm lại dừng.
- Đã có sẵn bản cài Round 13, nên dùng `dist/round14` cho bản mới. Log/test tạm ở target vẫn mang tên round13.
- Start custom và Win+X trong dock_menu.rs, dock_launcher.rs và dock_start.rs. Xuất Start qua COM của Export-StartLayout, đọc các ô PinnedList qua UI Automation của CoreWindow StartMenuExperienceHost kể cả khi Start đang đóng. Đã xác minh 34 app, 15 ô, 7 thư mục đúng Office, Tools, Remote, Monitor, Apple, Network, Entertainment. Nếu số mục lệch sẽ giữ danh sách phẳng. Recommended lấy 6 shortcut mới theo ngày tạo. Có nút mở Start Windows gốc.
- Explorer có lúc đứng trước Oyenza trong thứ tự Shell_TrayWnd. Khôi phục thứ tự theo sự kiện shell, trước click, truy hồi icon bị lỡ khi mở Hidden items. Test live_vkey_switches_picture đã thấy callback 1025, V → E → V và HICON mới. Test này cần desktop thật có VKey, chỉ chạy chủ động. Bật `PONI_TEST_TRAY=1` khi chạy dock_interaction_and_rendering để test thêm luồng Shell_NotifyIcon thật bằng icon riêng.

### Kết quả kiểm tra và phần tiếp theo

- Bản cài local `dist/round14/Oyenza-Studio-Notifications-Setup.exe` (MSIX test 0.2.33.14, tự ký) và `dist/round14/Oyenza-Studio-Setup-0.2.33.exe` (thường), portable `dist/round14/poni.exe`. Đóng gói bằng `dist/build-round14.ps1` sau `cargo wbuild --offline --locked`. Bản đang cài trên máy lúc test là MSIX 0.2.33.13. Chưa chạy bộ cài mới.
- Unit test Windows 420 poni + 590 poni-core + 21 studio-usage + 208 studio-diorama qua. Test socket local cần chạy ngoài sandbox. Log `target/test-all.txt`, `target/round14-libs.log`. Test riêng đã qua gồm real_start_export, dock_interaction_and_rendering với PONI_TEST_TRAY=1 và live_vkey_switches_picture. Test Start 4 cạnh, DPI 96/120/144/192 và màn hình tọa độ âm mô phỏng, điều hướng folder và menu nguồn, phóng to khi rê ở 60/144/360 Hz. Ảnh riêng tư trong `dist/round14-shots/`, không commit.
- `poni.exe --selftest target/round14-smoke` exit 0, GPU qua 152/152 cảnh, không frame nào vượt ngưỡng 16 ms của self-test. Xem `target/round14-smoke/report.json` và ảnh 60–63 cho game. Đây là dữ liệu mẫu. Cần đo thêm FPS/game thật, RAM idle của bản chạy thường và thử nâng cấp MSIX, app elevated, bố trí nhiều màn hình vật lý. Không thử tắt máy, restart hay sign out.
- Chi phí so với Round 13, setup thường 3.387.643 byte (+18.676), Notifications 4.460.396 (+30.842), poni.exe 8.695.808 (+46.080). 180 bước chuột trong dock test trung bình 1.787.926 thread cycles/bước (Round 13 đo 1.859.531, mỗi bản một mẫu). Không crate mới hoặc poll lúc nghỉ. Đọc Start bằng worker tạm khi mở. Không chạy ETW và bộ đo riêng của game cho tới khi bấm mèo hoặc Alt+Shift+F. Mèo dock lắc 440 ms ở tốc độ Normal.

## Bàn giao sau Round 12 · 23/12/2026 (lịch sử)

Người dùng đã thử và chốt taskbar Round 12. Thanh dùng nền bo góc, bỏ viền cả lúc nghỉ lẫn khi hover. Nền nhô theo con trỏ như Lucent. Lớp kính và tint trượt cùng nhau khi auto-hide. Bản cài local nằm ở `dist/round12/`.

### Round tiếp theo · Start custom

- Hiện nút mèo Start gửi phím Windows và mở menu hệ thống. Chuyển thao tác bấm mèo sang mở Start của Oyenza.
- Giữ các app người dùng đã ghim **trong Start của Windows**, kể cả các nhóm/thư mục như Tools và Network trong ảnh tham khảo. Khi triển khai, cần kiểm tra cách đọc được danh sách ghim hiện có trên bản Windows đang dùng. Danh sách này độc lập với các app ghim trên taskbar.
- Giữ mục **Recommended** để tìm và mở nhanh app mới cài. Ưu tiên app mới nhất.
- Dùng theme của taskbar và notch Oyenza. Người dùng giao quyền tự sắp xếp bố cục cho hai mục trên.
- Menu mở về phía trong màn hình, chừa khoảng hở với taskbar đang hiện. Tính vị trí theo khung taskbar thực tế trên màn hình chứa nút mèo và DPI của màn hình đó. Nếu thiếu chiều cao thì cho cuộn nội dung. Khi kiểm tra, toàn bộ taskbar, kể cả nút mèo, phải vẫn nhìn thấy và bấm được khi Start mở.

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
