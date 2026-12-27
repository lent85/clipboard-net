# Vì sao ClipboardNet có thể hiện hơn 400 MB RAM trên Windows?

**Phần lớn bộ nhớ nằm ở WebView2, dùng để hiển thị giao diện React.** Bản cài đặt 0.1.18 có tổng working set 405,68 MiB, trong đó 367,97 MiB thuộc sáu tiến trình WebView2. Khi chỉ tính các trang RAM riêng, cả nhóm dùng 117,48 MiB và tiến trình chính dùng 5,44 MiB. Nếu mục tiêu là giảm RAM khi đồng bộ nền, ưu tiên thay đổi vòng đời cửa sổ.

## Số đo thực tế

Đo ngày 26/12/2026 trên Windows, với bản đã cài đang chạy, không khởi động lại hay thay đổi clipboard. Bảng lấy từ bộ đếm Windows theo PID ở lần đo đầu. Đơn vị MiB = 1.048.576 byte.

| Tiến trình | PID | Working set | Working set riêng | Private bytes |
|---|---|---:|---:|---:|
| ClipboardNet (Rust/Tauri) | 14212 | 37,71 | 5,44 | 7,28 |
| WebView2 browser | 12512 | 114,03 | 22,69 | 30,26 |
| WebView2 GPU | 13988 | 87,96 | 43,45 | 117,09 |
| WebView2 renderer | 14328 | 94,70 | 35,89 | 46,00 |
| WebView2 utility × 2 | 14132, 14304 | 58,38 | 8,37 | 17,18 |
| WebView2 crashpad | 13260 | 12,90 | 1,64 | 2,86 |
| **Tổng lần 1** | | **405,68** | **117,48** | **220,67** |
| **Tổng lần 2, cùng PID** | | **407,54** | **119,27** | **219,39** |

- **Working set** gồm các trang đang ở RAM, kể cả trang có thể chia sẻ. Cộng các tiến trình có thể đếm trùng. Con số này tái hiện mức trên 400 MB, nhưng chưa xác nhận cột người dùng đã xem.
- **Working set riêng** là RAM riêng đang thường trú. Dùng để so sánh trước và sau tối ưu. Chỉ số này bỏ qua phần dùng chung nên cũng không thể hiện toàn bộ chi phí RAM.
- **Private bytes** là bộ nhớ riêng đã cam kết, có thể chưa nằm trong RAM. Không cộng ba cột với nhau. Số liệu của tiến trình GPU cũng không phải phép đo VRAM.

Hai mẫu ngắn chưa đủ kết luận có rò rỉ bộ nhớ. Chưa đo riêng trạng thái ẩn, lịch sử rỗng hay lúc truyền tệp. Mã dưới đây được đối chiếu ở cây làm việc trên nền commit `d623ea7`, chưa xác nhận trùng hoàn toàn với bản cài.

## Vì sao build bằng Rust vẫn có chi phí này?

1. [Cấu hình Tauri](../src-tauri/tauri.conf.json) khai báo cửa sổ `main` 1080 × 720. Bản đóng gói dùng frontend từ `dist`. Rust chạy engine và quản lý cửa sổ, còn Windows chạy WebView2 để thực thi JavaScript và vẽ giao diện. Riêng GPU và renderer chiếm 79,34 MiB RAM riêng ở mẫu đầu. Tinh chỉnh Cargo để giảm kích thước file thực thi ít có khả năng tác động đến hai tiến trình này.
2. [Cấu hình mặc định](../crates/clipnet-core/src/config.rs) bật `minimize_to_tray`. Trong [lib.rs](../src-tauri/src/lib.rs), khi đóng, ứng dụng gọi `prevent_close()` rồi `hide()`. Khi khởi động thu nhỏ, app cũng ẩn cửa sổ đã tạo. [Tray](../src-tauri/src/tray.rs) tìm lại cửa sổ có sẵn. Vì vậy WebView có thể tiếp tục giữ bộ nhớ khi người dùng chỉ cần đồng bộ.
3. **Lịch sử có thể làm tăng đỉnh RAM khi có tải.** [HistoryStore](../crates/clipnet-core/src/history.rs) lưu PNG gốc trên đĩa nhưng giữ thumbnail dạng data URL và văn bản thường tới 128 KiB mỗi mục trong RAM. Mặc định 100 mục chưa ghim có thể chứa 12,5 MiB văn bản nếu mỗi mục đều sát ngưỡng. Mục ghim nằm ngoài giới hạn này. [Engine](../crates/clipnet-core/src/engine.rs) sao chép danh sách qua `history.list()`, Tauri gửi toàn bộ qua `clipnet://history`, rồi [React](../src/App.tsx) giữ danh sách trong state. Khi cập nhật, nhiều bản dữ liệu có thể cùng tồn tại. Chưa có bằng chứng lịch sử gây ra mức nền đã đo.

## Giải pháp theo thứ tự ưu tiên

| Ưu tiên | Thay đổi đề xuất | Điều cần kiểm tra |
|---|---|---|
| 1. Giảm RAM khi chạy nền | Khi khởi động thu nhỏ, hoãn tạo `main` đến lần mở đầu tiên. Khi đóng xuống tray, thử hủy cửa sổ sau 30 giây ẩn liên tục. Hủy bộ đếm nếu người dùng mở lại. Giữ engine, tray và khóa single-instance trong Rust. | Tạo lại cửa sổ nếu chưa có trong `show_main_window`. Chặn thoát do đóng cửa sổ cuối khi còn chạy nền, vẫn cho phép Quit và đóng hẳn khi tắt tùy chọn tray. Đo độ trễ mở lại và lưu trạng thái giao diện cần thiết. |
| 2. Nếu cần mở lại tức thì | Giữ cửa sổ và thử đặt `MemoryUsageTargetLevel.Low` khi ẩn, trả về `Normal` khi hiện nếu runtime và binding Windows hỗ trợ. Dừng truy vấn IP mỗi 4 giây ở tab Connections khi ẩn. | So sánh độc lập với phương án 1. Mức Low chỉ là gợi ý cho WebView2. Xem [khuyến nghị của Microsoft](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance). |
| 3. Giảm đỉnh RAM khi đồng bộ | Gửi ID và loại thay đổi thay cho toàn bộ lịch sử. Tải theo trang, chỉ lấy thumbnail đang hiển thị và nội dung đầy đủ khi cần. Khi mở lại, lấy trạng thái mới từ Rust. | Kiểm tra ghim, xóa, sao chép và gửi lại. Nếu UI vắng mặt, giữ yêu cầu ghép đôi trong engine và mở đúng màn hình từ thông báo hoặc tray. |

## Cách đo lại

Chạy PowerShell trên Windows với một bản ClipboardNet đang chạy. Đo theo quan hệ cha–con để loại WebView2 của ứng dụng khác. Mỗi lần chạy sẽ tìm lại PID, kể cả sau khi tạo lại cửa sổ.

```powershell
$all = Get-CimInstance Win32_Process -Filter "Name='clipboard-net.exe' OR Name='msedgewebview2.exe'"
$group = @($all | Where-Object Name -eq 'clipboard-net.exe')
if ($group.Count -ne 1) { throw 'Cần đúng một tiến trình ClipboardNet' }
do {
    $children = @($all | Where-Object {
        $_.ParentProcessId -in $group.ProcessId -and $_.ProcessId -notin $group.ProcessId
    })
    $group += $children
} while ($children.Count)
$rows = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process |
    Where-Object { $_.IDProcess -in $group.ProcessId }
$rows | Format-Table Name, IDProcess, WorkingSet, WorkingSetPrivate, PrivateBytes
foreach ($metric in 'WorkingSet','WorkingSetPrivate','PrivateBytes') {
    $bytes = ($rows | Measure-Object -Property $metric -Sum).Sum
    '{0} = {1:N2} MiB' -f $metric, ($bytes / 1MB)
}
```

So sánh bản release trước và sau từng thay đổi trên cùng máy, cùng lịch sử và cùng số thiết bị. Lấy mẫu mỗi 5 giây, ghi trung vị và đỉnh từng giai đoạn.

1. Mở UI 2 phút, ẩn xuống tray 5 phút, rồi thử khởi động trực tiếp ở tray. Với phương án 1, kiểm tra có còn tiến trình WebView2 con sau thời gian chờ không.
2. Khi đang ẩn, thử đồng bộ hai chiều, nhận yêu cầu ghép đôi và mở lại bằng tray hoặc chạy app lần hai. Kiểm tra lịch sử mới nhất, thời gian mở và lệnh Quit.
3. Lặp 20 lần mở và đóng, chờ qua thời gian hủy mỗi lần. Theo dõi số PID và private bytes sau khi ổn định. Nếu tăng liên tục với dữ liệu cố định, khoanh vùng tiến trình tăng để phân tích heap.
4. Chạy riêng với 100 đoạn văn bản khác nhau, ảnh lớn và truyền tệp. So sánh đỉnh khi xử lý với mức sau 5 phút nghỉ để phân biệt cấp phát tạm thời và dữ liệu còn giữ.

Tiêu chí chọn phương án là giảm được trung vị RAM riêng lúc ẩn, không tăng dần qua các lần mở lại và vẫn đồng bộ nền bình thường. Chưa có số đo sau tối ưu để cam kết mức tiết kiệm.

## Tùy chọn giải phóng WebView trong bản Tauri

Trong Settings, **Release interface memory when closing to tray** mặc định bật, kể cả với hồ sơ cũ chưa có tùy chọn này. Khi bật thêm **Minimize to System Tray on close**, bấm **X** sẽ đóng cửa sổ và giải phóng WebView. Engine Rust, khay hệ thống, lịch sử, kết nối và truyền tệp tiếp tục hoạt động. Khởi động ở chế độ thu nhỏ sẽ hoãn tạo giao diện đến lần mở đầu tiên.

Mở lại từ khay, chạy app lần hai hoặc mở lại từ Dock trên macOS sẽ tạo cửa sổ mới. Ứng dụng tải lại lịch sử, tiến độ truyền tệp và phiên ghép đôi còn hiệu lực. Lần mở lại có thể chậm hơn và các mục đang nhập dở, bộ lọc và tab đang chọn sẽ được đặt lại. Tắt tùy chọn giải phóng bộ nhớ nếu muốn giữ trạng thái giao diện khi đóng xuống khay. **Quit** và bấm **X** khi đã tắt đóng xuống khay sẽ dừng ứng dụng.

Để kiểm tra thay đổi, mở Tauri, đóng xuống khay và đo cây tiến trình theo quy trình trên. Kiểm tra đồng bộ trong lúc cửa sổ đóng, mở lại bằng menu **Pair Requests**, rồi thử tắt tùy chọn để xác nhận WebView được giữ lại. WebView2 có thể cần một khoảng thời gian để dọn tiến trình sau khi cửa sổ đóng.

## Nếu bỏ hẳn WebView và tự vẽ giao diện

Hướng này đáng thử nếu muốn giảm RAM **cả khi cửa sổ đang mở**. Ở mẫu đầu, WebView2 chiếm 112,04 MiB RAM riêng. Thay WebView sẽ bỏ các tiến trình đó nhưng giao diện mới vẫn cần bộ nhớ cho font, ảnh, vùng đệm vẽ và có thể cả driver GPU. Không thể lấy 5,44 MiB của tiến trình chính hiện tại làm dự báo cho toàn bộ app mới.

| Phương án | Lợi ích cho ClipboardNet | Đánh đổi |
|---|---|---|
| [Slint với winit-software](https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backend_winit/) | Rust xử lý sự kiện, giao diện khai báo bằng Slint. Vẽ bằng CPU trên Windows, macOS và Linux. Phù hợp để thử trước với giao diện chủ yếu là danh sách và biểu mẫu. | Viết lại layout và theme. Đo CPU khi cuộn ảnh và cập nhật tiến độ. Kiểm tra điều kiện giấy phép trước khi phân phối. |
| [egui với eframe](https://github.com/emilk/egui/blob/main/crates/eframe/README.md) | Viết cả giao diện bằng Rust, dựng nhanh bản thử nghiệm. Có thể so sánh hai backend wgpu và glow. | Cần tùy biến để giữ diện mạo hiện tại và đo bộ nhớ đồ họa. Chỉ yêu cầu vẽ lại khi dữ liệu hoặc tương tác thay đổi. |
| Tự vẽ từ đầu với winit và thư viện đồ họa | Kiểm soát cách vẽ và bộ nhớ đệm. | Phải tự xử lý nhiều phần của ô nhập liệu, bộ gõ tiếng Việt, focus bàn phím, DPI và khả năng tiếp cận. Chi phí bảo trì cao cho một tiện ích clipboard. |

**Cách thử ít rủi ro** là thêm một ứng dụng mẫu độc lập trong workspace, dùng lại [clipnet-core](../crates/clipnet-core) và [clipnet-hub](../crates/clipnet-hub). Chạy lần lượt từng bản để tránh hai engine cùng theo dõi clipboard.

1. Dựng màn hình lịch sử 1080 × 720 bằng Slint, có 100 mục, thumbnail, tìm kiếm và sao chép. Thử `SLINT_BACKEND=winit-software` với renderer tương ứng đã bật khi build. Nếu yêu cầu toàn bộ UI viết bằng Rust, chọn egui cho cùng bài thử.
2. Giữ engine trên Tokio. Chuyển sự kiện cần thiết sang luồng UI qua kênh có giới hạn, gộp cập nhật tiến độ và chỉ nạp ảnh đang hiển thị. Tránh gọi tác vụ mạng hoặc giải mã ảnh trên luồng vẽ.
3. So sánh với Tauri hiện tại và Tauri hủy WebView khi ẩn theo quy trình trên. Đo thêm CPU lúc nghỉ, độ mượt khi cuộn, nhập tiếng Việt và thời gian mở từ tray. Ghi riêng các tính năng bản mẫu còn thiếu để tránh quy nhầm chênh lệch RAM cho renderer.
4. Chỉ chuyển toàn bộ sau khi đo được lợi ích. [commands.rs](../src-tauri/src/commands.rs) có 37 lệnh Tauri, nhiều lệnh chỉ bọc lời gọi engine. Có thể tái sử dụng logic này. Cần thay phần tích hợp tray, single-instance, tự khởi động, thông báo, hộp thoại, mở tệp, kéo thả, QR và quy trình đóng gói trong [ứng dụng desktop](../src-tauri/Cargo.toml).

Nếu app chủ yếu chạy dưới tray và phương án hủy WebView đã đạt mục tiêu RAM nền, giữ Tauri sẽ tránh chi phí viết lại UI. Nếu RAM lúc mở vẫn là vấn đề, dùng kết quả đo bản mẫu để quyết định chuyển.

### Chạy bản Slint

`clipnet-slint` dùng Slint 1.13.1, winit, software renderer và engine ClipboardNet hiện có. Giao diện gồm Clipboard, Devices, Connections và Settings. Lịch sử chỉ giải mã ảnh thu nhỏ của mục đang chọn và lấy văn bản đầy đủ khi mở mục. Các thao tác gọi engine Rust trực tiếp.

```powershell
cargo run --release --locked -p clipnet-slint --target-dir target/slint-build -- --demo
```

`--demo` tạo hồ sơ tạm có 100 mục, gồm 10 ảnh. Chế độ này tắt LAN và truy cập clipboard hệ điều hành. Hồ sơ tạm được dọn khi thoát bình thường. Thêm `--minimized` để đo khởi động ở tray với cùng bộ dữ liệu.

Để dùng Slint với clipboard thật, chạy `cargo run --release --locked -p clipnet-slint --target-dir target/slint-build`. Slint tạo hồ sơ và danh tính thiết bị riêng khi khởi động lần đầu. Khi bật đóng xuống tray, ứng dụng tiếp tục đồng bộ và giải phóng cửa sổ sau 30 giây ẩn liên tục. Mở lại từ tray hoặc chạy lần hai sẽ hiện cửa sổ ở tab trước đó. Nếu hệ thống không hỗ trợ tray, ứng dụng mở cửa sổ khi khởi động và thoát khi đóng cửa sổ.

### Build và cài hai bản độc lập

| | ClipboardNet (Tauri) | ClipboardNet Slint |
|---|---|---|
| Định danh bộ cài | `io.clipboardnet.app` | `io.clipboardnet.slint` |
| Tên tệp thực thi đã cài | `clipboard-net` | `clipboard-net-slint` |
| Hồ sơ, khóa tiến trình và thư mục tải xuống mặc định | ClipboardNet | ClipboardNet Slint |
| Cổng mặc định LAN TCP và Hub tích hợp | 48215 và 48220 | 48217 và 48221 |
| Khám phá LAN | UDP 48216 và mDNS | UDP 48216 và mDNS |

Chạy hai lệnh dưới đây ở hai terminal. Mỗi bản dùng thư mục build riêng nên Cargo có thể biên dịch đồng thời.

| Bản | Lệnh build |
|---|---|
| Tauri | `npm run tauri:build` |
| Slint | `cargo build --release --locked -p clipnet-slint --target-dir target/slint-build` |

Với `cargo-packager 0.11.8` đã cài, `./scripts/package-slint.ps1 -Target x86_64-pc-windows-msvc -Version 0.1.19` sẽ build Slint và tạo MSI/NSIS trong `target/slint-packages/standalone/x86_64-pc-windows-msvc/0.1.19/installers/`. Thay phiên bản khi cần. Dùng các gói trong `standalone` để cài cạnh Tauri. Các gói preview cũ từng dùng chung định danh của Tauri.

Workflow [ClipboardNet Slint](../.github/workflows/slint-preview.yml) chạy riêng với workflow Release của Tauri trên cùng tag `vX.Y.Z`. Mỗi workflow chạy kiểm thử cho bản mình đóng gói. Gói Slint nằm trong artifact có tiền tố `clipnet-slint-`. Có thể chạy workflow Slint thủ công với phiên bản bộ cài riêng.

### Tương thích và nghiệm thu

Hai bản dùng chung engine và giao thức. Có thể ghép đôi qua mục Devices, hoặc nhập `IP:48217` khi ghép với Slint bằng tay. Cấu hình kết nối có thể chia sẻ qua URI Hub/Relay. Lịch sử, thiết bị đã ghép và các tùy chọn cục bộ thuộc hồ sơ của từng bản. Khi mở cả hai bản trên cùng máy, hai ứng dụng vẫn cùng quan sát clipboard hệ điều hành. Tạm dừng đồng bộ một bản nếu muốn chỉ một ứng dụng gửi sự kiện ra mạng.

Trên Windows x64, hai build release đã chạy song song thành công. Đã tạo MSI và NSIS Slint riêng, đồng thời đọc trực tiếp metadata để xác nhận MSI dùng mã nâng cấp khác gói ClipboardNet trước đó. Các kiểm thử tích hợp LAN, Hub và Relay đều qua.

Khi nghiệm thu bộ cài, kiểm tra hai bản có cùng xuất hiện trong danh sách ứng dụng và gỡ được từng bản. Kiểm tra ghép đôi và đồng bộ text, HTML, ảnh và tệp trên hai thiết bị. Kiểm tra từng kiểu kết nối, tự khởi động, thông báo, kéo thả và mở lại từ tray. Đo lại RAM trên cùng tải sau 20 lần mở và đóng cửa sổ.

### Kết quả đo bản thử nghiệm

Build release bằng Rust 1.97.1 trên Windows x64. Đo trong lúc cửa sổ demo mở, với 100 mục và mục ảnh đầu tiên được chọn mặc định. Cả năm mẫu cách nhau 5 giây cho cùng kết quả ở độ chính xác hai chữ số thập phân.

| Bản và tải lúc đo | Working set (MiB) | Working set riêng (MiB) | Private bytes (MiB) |
|---|---:|---:|---:|
| Tauri 0.1.18 đã cài, mẫu đầu | 405,68 | 117,48 | 220,67 |
| Slint release, hồ sơ demo | 53,64 | 35,46 | 36,85 |
| Slint với bốn màn hình, trung vị 5 mẫu demo | 55,89 | 36,15 | 37,65 |
| Slint với bốn màn hình, khởi động ở tray, một mẫu | 15,22 | 2,62 | 3,68 |
| Cùng tiến trình Slint sau khi nhận tín hiệu mở cửa sổ | 56,14 | 35,57 | 36,86 |

Tiến trình Slint không sinh tiến trình con trong các lần đo. Phép đo ở tray dùng `--demo --minimized` nên chưa tính clipboard và kết nối thật. Bản Tauri đã cài và hai build Slint dùng hồ sơ và tải khác nhau. Cần đo trên cùng hồ sơ và kết nối để xác nhận mức giảm khi đồng bộ thực tế.
