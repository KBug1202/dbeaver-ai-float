# Gemini SQL Chat for DBeaver (`com.dbeaver.gemini.chat`)

Minimalist native DBeaver plugin that adds a compact AI SQL prompt bar directly inside DBeaver, backed by your local **Antigravity CLI (`agy`)** session — no API key or extra login required.

## Tính năng chính

- **Gắn thẳng trong DBeaver**: Panel gọn nhẹ (`Window → Show View → Other → Gemini SQL`), phím tắt **`Ctrl+Alt+A`** để mở & focus ngay vào ô nhập prompt.
- **Không cần prompt đi prompt lại**:
  - Tự động đọc loại DB (MySQL, PostgreSQL, SQL Server, Oracle, SQLite...) và cấu trúc bảng/cột/khóa chính/khóa ngoại (schema) từ Connection đang mở.
  - Giữ sẵn 1 phiên hội thoại liên tục cho từng Connection (lưu qua các lần tắt/mở DBeaver), kèm nút `New Chat` và bộ lọc chọn bảng (`DB: ...`).
  - Tự động gửi kèm đoạn SQL đang bôi đen trong SQL Editor làm ngữ cảnh ẩn.
- **Ghi thẳng SQL sạch lên Editor (không có khung bong bóng trả lời)**:
  - **Mặc định**: Chỉ trả về **100% câu lệnh SQL thuần** chuẩn dialect DB đang mở, không giải thích rườm rà, không markdown thừa.
  - **Chế độ hỏi đáp (`question ...`)**: Bắt đầu câu bằng `question ` hoặc `question:` (không phân biệt hoa thường) để nhận câu trả lời ngắn gọn, ghi trực tiếp lên SQL Editor dưới dạng comment SQL (`-- ...`) mà không làm lỗi cú pháp khi chạy script.
- **An toàn tuyệt đối**:
  - Mặc định nối xuống cuối Editor (`Append`, cách 1 dòng trống) + công tắc chuyển nhanh sang `Replace`.
  - Không bao giờ tự chạy lệnh (`Execute`) — bạn tự xem và bấm `Ctrl+Enter`. Hỗ trợ hoàn tác 1 bước bằng `Ctrl+Z`.
- **Tiện ích nhập liệu**: `Enter` gửi, `Shift+Enter` xuống dòng, `↑` / `↓` gọi lại các prompt đã gửi.

## Cài đặt & Đăng nhập lần đầu

### 1. Yêu cầu
Máy đã cài và đăng nhập sẵn **Antigravity CLI (`agy`)** (kiểm tra bằng `agy --version`). Không cần đăng nhập lại hay tạo API key.

### 2. Build & Cài đặt vào DBeaver

**Linux (không cần `sudo`):**
```bash
./scripts/install.sh
```
*(Đăng ký plugin trực tiếp vào `~/.eclipse/org.jkiss.dbeaver.product_*/configuration/org.eclipse.equinox.simpleconfigurator/bundles.info`. Nếu sau này hệ thống nâng cấp DBeaver, chỉ cần chạy lại `./scripts/install.sh`. Gỡ cài đặt: `./scripts/install.sh --uninstall`.)*

**Windows (PowerShell):**
```powershell
.\scripts\install.ps1
```
*(Hoặc cài thủ công trong DBeaver: `Help → Install New Software → Add → Local...` trỏ tới thư mục `build/p2-repo`.)*

### 3. Mở trong DBeaver
Khởi động lại DBeaver, mở một tab SQL Editor rồi bấm **`Ctrl+Alt+A`** (hoặc `Window → Show View → Other → Gemini SQL → Gemini SQL`).
