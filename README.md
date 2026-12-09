# DBeaver AI Float (`antigravity-float` + `dbeaver-gemini-chat`)

Cross-platform (Linux + Windows) always-on-top Tauri v2 AI floating bar with a zero-UI headless DBeaver bridge plugin, supporting both **Google Gemini API Key** and **Antigravity CLI (`agy`)**.

## Cấu trúc dự án

- `antigravity-float/`: Ứng dụng nổi Tauri v2 (Rust + HTML/CSS/JS) — nhẹ RAM, luôn nổi trên cùng, chống quay màn hình (`no_screen_share` trên Hyprland / `WDA_EXCLUDEFROMCAPTURE` trên Windows), kiến trúc `TargetAdapter` dễ mở rộng sang nhiều ứng dụng khác.
- `dbeaver-gemini-chat/`: Plugin cầu nối chạy ngầm không giao diện cho DBeaver (Java 21 OSGi) — tự động đọc loại DB, schema bảng/cột/PK/FK (hỗ trợ cả MySQL nhiều database), đoạn SQL đang bôi đen, và ghi SQL trực tiếp vào SQL Editor với **Guided Typing** hoặc **Auto-Type chậm** + hoàn tác 1 bước `Ctrl+Z`.

## Tính năng chính

- **2 nguồn AI linh hoạt**:
  - **Google Gemini API Key**: gõ `/apikey` (mở hộp thoại nhập key ẩn mật khẩu) hoặc `/apikey <YOUR_KEY>` (mặc định dùng `gemini-2.5-flash`, có thể đổi sang `gemini-2.5-pro` bằng `/model`). API Key được lưu cục bộ trong thư mục config người dùng, không bao giờ commit lên Git.
  - **Antigravity CLI (`agy`)**: dùng sẵn phiên đăng nhập `agy` cục bộ (`/provider agy`).
- **3 chế độ hiển thị không nút bấm**:
  - `Super + Shift + A` (`--toggle`): Popup siêu gọn (`560×108`).
  - `Super + Shift + S` (`--ghost`): Chữ trong suốt không khung không nền, chỉ hiện đúng từ đang gõ, tự co giãn theo độ dài từ.
  - `Super + Shift + D` (`--invisible`): Nhập trong suốt 100% (`opacity: 0`).
  - `Esc`: ẩn ngay lập tức ở bất kỳ đâu.
- **2 chế độ gõ vào DBeaver**:
  - **Guided Typing (`/guided`, mặc định)**: nạp ngầm SQL vào DBeaver, bạn tự gõ phím bất kỳ trong SQL Editor và chữ sai tự chỉnh thành đúng (xử lý mượt xuống dòng + thụt lề, Backspace, tiếng Việt UTF-8, chặn auto-indent/auto-close ngoặc của DBeaver).
  - **Auto-Type chậm (`/auto` & mặc định cho `/question ...`)**: tự động gõ chậm theo nhịp người thật.

## Lệnh nhanh (Slash Commands)

| Lệnh | Tác dụng |
|---|---|
| `/apikey` hoặc `/apikey <key>` | Nhập Google Gemini API Key (hoặc `/apikey clear` để xoá) |
| `/provider gemini` \| `/provider agy` | Chuyển giữa Google Gemini API và Antigravity CLI |
| `/question <câu hỏi>` | Hỏi đáp ngắn, tự gõ chậm thành comment `-- ...` trong SQL Editor |
| `/guided` \| `/auto` | Chuyển giữa Guided Typing và Auto-Type chậm |
| `/append` \| `/replace` | Nối xuống cuối hoặc ghi đè tab SQL Editor |
| `/new` | Tạo phiên hội thoại mới cho Connection hiện tại |
| `/tables` | Chọn lọc bảng Schema |
| `/model <tên\|default>` | Xem hoặc đổi model AI |
| `/speed <fast\|normal\|slow\|ms>` | Chỉnh tốc độ Auto-Type |
| `/cancel` | Huỷ request đang chạy và tắt chế độ gõ trong DBeaver |
| `/help` | Hiện danh sách lệnh |

## Cài đặt & Build

### 1. Cài DBeaver Headless Bridge
**Linux:**
```bash
cd dbeaver-gemini-chat
./scripts/install.sh
```
**Windows (PowerShell):**
```powershell
cd dbeaver-gemini-chat
.\scripts\install.ps1
```

### 2. Build & Chạy Antigravity Float (Tauri v2)
**Linux (Arch/Hyprland) & Windows (Rust + WebView2):**
```bash
cd antigravity-float/src-tauri
cargo test
cargo build --release
```
Binary xuất ra tại `antigravity-float/src-tauri/target/release/antigravity-float` (hoặc `.exe` trên Windows).

## Theme Sync

Gõ `/theme <giá trị>` để đồng bộ giao diện thanh nổi với IDE:
`auto` | `dbeaver-dark` | `dbeaver-light` | `datagrip` | `vscode` | `pgadmin` | `bg <màu>` | `border <màu>` | `radius <px>` | `reset`.

## Chấm chỉ báo đơn sắc (góc trên bên phải)

Ở chế độ **Ghost** và **Invisible**, một chấm đơn sắc nhỏ ở góc trên bên phải cho biết thanh nổi đang hoạt động.

## Phím tắt

| Chế độ | Linux (Hyprland) | Windows (tích hợp sẵn) |
|---|---|---|
| Popup (`--toggle`) | `Super+Shift+A` | `Ctrl+Alt+1` |
| Ghost (`--ghost`) | `Super+Shift+S` | `Ctrl+Alt+2` |
| Invisible (`--invisible`) | `Super+Shift+D` | `Ctrl+Alt+3` |

## Tải về & build

- Tải `antigravity-float-windows-x64.exe`, bộ cài `*-setup.exe`, binary Linux `antigravity-float-linux-x86_64` / `.deb` và `dbeaver-bridge-plugin.zip` từ trang **GitHub Releases**.
- Build local trên Windows: `.\scripts\build-windows.ps1` (kết quả trong `dist/windows/`).
