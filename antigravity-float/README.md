# Antigravity Float (`agy-float`)

Zero-button, always-on-top, screen-capture-protected Tauri v2 floating bar backed by your local **Antigravity CLI (`agy`)**, paired with the zero-UI headless **DBeaver Bridge** plugin.

## Tính năng chính
- **Không nút bấm — mở/ẩn bằng `Super + Shift + A`** (Popup) hoặc **`Super + Shift + S`** (Ghost trong suốt), `Esc` để ẩn, kéo thả tự do bằng chuột.
- **Chụp ảnh màn hình gửi ngay cho `agy` (không tối đen phần bao quanh, không cần chuyển tab)**:
  - **`Super + Shift + X`** (hoặc `/ss [câu hỏi]`): kéo chọn vùng với nền **trong suốt 100%** (không làm tối màn hình xung quanh, chỉ có viền mảnh), chụp xong gửi thẳng cho `agy` lập tức (`Esc` hoặc chuột phải để huỷ im lặng).
  - **`Super + Shift + Z`** (hoặc `/full [câu hỏi]`): chụp tức thì toàn màn hình đang focus (0% overlay) và gửi thẳng cho `agy`.
  - **Định tuyến kết quả thông minh (`/output auto|dbeaver|inline`)**:
    - Nếu DBeaver đang mở SQL Editor và đang focus → tự sinh SQL/comment đẩy thẳng vào DBeaver như bình thường.
    - Nếu đang ở app khác hoặc DBeaver tắt (hoặc bật `/inline`) → hiển thị câu trả lời gọn **ngay bên dưới thanh nổi** (theo đúng chế độ Popup có thanh cuộn + nút Copy hoặc Ghost trong suốt có bóng đổ, bấm `Ctrl+Shift+C` để copy, `Esc` để ẩn).
- **Ẩn khỏi quay video / chia sẻ màn hình**:
  - **Linux Hyprland**: `no_screen_share = true` (ẩn hoàn toàn khỏi OBS, quay màn hình, chia sẻ màn hình nhưng bạn vẫn nhìn thấy bình thường).
  - **Windows / macOS**: Tauri `contentProtected: true` (`WDA_EXCLUDEFROMCAPTURE` / `NSWindowSharingNone`).
- **2 chế độ gõ thông minh trong DBeaver**:
  - **Guided Typing (mặc định)**: Antigravity sinh SQL xong sẽ tự ẩn cửa sổ nổi và nạp ngầm vào DBeaver; bạn tự gõ phím bất kỳ trong SQL Editor → từng ký tự đúng sẽ hiện ra (gõ sai tự sửa thành đúng, tự xuống dòng + thụt lề mượt, chặn lỗi auto-indent/auto-close ngoặc của DBeaver, `Backspace` lùi sạch, `Esc` huỷ).
  - **Auto-Type chậm (`/auto`)**: máy tự gõ chậm từng ký tự theo nhịp người thật (`45–95ms`, nghỉ nhẹ khi xuống dòng / `;`).
- **Lệnh nhanh (Slash commands)** ngay trong ô nhập:
  - `/ss [câu hỏi]` (hoặc `/shot`) — chụp chọn vùng trong suốt không tối nền và gửi ngay.
  - `/full [câu hỏi]` — chụp tức thì toàn màn hình đang focus và gửi ngay.
  - `/inline` | `/dbeaver` | `/output [auto|dbeaver|inline]` — chọn nơi hiển thị câu trả lời.
  - `/question <câu hỏi>` — hỏi đáp ngắn, tự động gõ chậm dưới dạng comment `-- ...` vào SQL Editor.
  - `/guided` | `/auto` — chuyển giữa Guided Typing và Auto-Type chậm.
  - `/append` | `/replace` — chuyển nối tiếp / ghi đè.
  - `/new` — tạo phiên chat mới.
  - `/tables` — chọn lọc bảng Schema.
  - `/model [tên|default]` — xem/đổi model `agy`.
  - `/speed <fast|normal|slow|ms>` — chỉnh tốc độ Auto-Type.
  - `/cancel` — huỷ request đang chạy và tắt Guided Typing / Auto-Type.
  - `/help` — hiện danh sách lệnh.
