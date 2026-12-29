# Dyllo Agent

<p align="center"><img src="assets/logo.png" alt="Dyllo Agent" width="420"></p>

Dyllo Agent là một AI agent chạy trên máy tính của bạn. Đây là app desktop riêng (Rust + WebView2), có bộ cài setup và giao diện tối kiểu Freebuff. App dùng API Key từ meoai.top hoặc bất kỳ API nào tương thích chuẩn OpenAI.

Dyllo Agent có thể:

- Xem danh sách thư mục, đọc tệp
- Tạo tệp mới, ghi đè tệp
- Sửa một đoạn nhỏ trong tệp
- Chạy lệnh shell (mặc định hỏi bạn trước)
- Gọi nhiều công cụ cùng lúc; chạy lệnh nền dài hạn (máy chủ web, theo dõi tệp) có mã `bg1`, `bg2`… để xem lại output và dừng
- Sửa mã xong thì tự xem lại thay đổi (`review_changes`), tự chạy kiểm tra (`run_checks`: build, kiểm kiểu, lint hoặc test) và thử lại khi kiểm tra lỗi
- Luật tự động trước hoặc sau mỗi thao tác, đọc từ tệp cấu hình `rules.json` (xem mục “Luật tự động” bên dưới)
- Đọc luồng chat khác: `list_chats` để xem danh sách, `read_chat` để đọc nội dung một cuộc trò chuyện đã lưu
- Tạo tài liệu: Word `.docx` (`create_document`), Excel `.xlsx` (`create_spreadsheet`), PDF (`create_pdf`) và slide PowerPoint `.pptx` (`create_slides`), có khung xem trước ngay trong app
- Gợi ý bước tiếp theo: sau mỗi câu trả lời có 3–4 nút gợi ý bấm nhanh, kèm nút đánh giá tốt/chưa tốt, trả lời lại và sao chép câu trả lời
- Tìm chữ trong mã (`search_code`) và tìm tệp theo mẫu (`find_files`)
- Đổi tên/di chuyển tệp (`move_path`), xoá tệp (`delete_path`, luôn hỏi xác nhận trước khi xoá)
- Hoàn tác thay đổi tệp của một lượt: nút **Hoàn tác thay đổi tệp** dưới câu trả lời; bản sao tệp gốc lưu trong `%APPDATA%\Dyllo Agent\backups`
- Tự nén lịch sử trò chuyện khi quá dài để tiết kiệm token
- Tự đọc hướng dẫn dự án trong `.dyllo/AGENTS.md` (hoặc `AGENTS.md`) và đưa vào lời nhắc
- Đọc nội dung tệp PDF, Word `.docx`, Excel `.xlsx`, PowerPoint `.pptx` gửi kèm tin nhắn

## Hướng dẫn dự án (`AGENTS.md`)

Mỗi lần chạy, Dyllo Agent đọc tệp hướng dẫn của dự án và đưa vào lời nhắc hệ thống:

- `<thư mục dự án>\.dyllo\AGENTS.md` (ưu tiên)
- `<thư mục dự án>\AGENTS.md` (nếu không có tệp trên)

Tệp là văn bản thuần (tối đa 12.000 ký tự). Ghi các quy ước của dự án vào đây, ví dụ cách đặt tên, lệnh kiểm tra, thư mục cần tránh. Sửa tệp là có hiệu lực ngay ở lượt sau.

## Hoàn tác thay đổi tệp

Trước khi ghi, sửa, tạo tài liệu, đổi tên hay xoá tệp, Dyllo Agent lưu bản sao tệp gốc vào `%APPDATA%\Dyllo Agent\backups`. Sau khi xong lượt, dưới câu trả lời có nút **Hoàn tác thay đổi tệp** để đưa các tệp về trạng thái trước lượt đó (tệp mới tạo sẽ bị xoá, tệp bị xoá được khôi phục). Nếu tệp đã bị sửa tiếp sau đó, app sẽ không hoàn tác để tránh ghi đè và báo rõ tệp nào. App giữ tối đa 80 bản hoàn tác gần nhất.

## Luật tự động (`rules.json`)

Dyllo Agent đọc luật từ 2 tệp (gộp chung, tệp nào cũng được):

- `%APPDATA%\Dyllo Agent\rules.json` — dùng cho mọi dự án (app tự tạo tệp mẫu khi chạy lần đầu).
- `<thư mục dự án>\.dyllo\rules.json` — chỉ dùng cho dự án đó.

Luật được đọc lại mỗi lần chạy công cụ, nên sửa tệp là có hiệu lực ngay, không cần khởi động lại app. Mỗi luật là một mục trong mảng `rules`:

| Trường | Ý nghĩa |
|---|---|
| `name` | Tên luật (hiện trong thông báo). |
| `when` | `before` (trước thao tác), `after` (sau thao tác) hoặc `both`. Mặc định `before`. |
| `tool` | Tên công cụ (`run_command`, `write_file`, `replace_in_file`, `read_file`, `run_checks`, …), `*` cho mọi công cụ, hoặc mảng nhiều tên. Mặc định `*`. |
| `match` | Tùy chọn. Chỉ áp dụng khi tham số công cụ (lệnh, đường dẫn, nội dung…) có chứa chuỗi này (không phân biệt hoa thường). |
| `action` | `block` (chặn thao tác), `run` (chạy lệnh shell) hoặc `note` (thêm lời nhắc vào kết quả). |
| `run` | Lệnh shell cho `action: run`. Với `before`: lệnh thoát khác 0 thì thao tác bị chặn, kèm output lỗi. Với `after`: output được nối vào kết quả công cụ. |
| `message` | Lời nhắc hiện khi luật chặn hoặc ghi chú. |
| `timeout_seconds` | Tùy chọn. Thời gian chờ tối đa cho lệnh `run` (mặc định 60, tối đa 300). |

Ví dụ `rules.json`:

```json
{
  "rules": [
    {
      "name": "Chan xoa manh",
      "when": "before",
      "tool": "run_command",
      "match": "rm -rf",
      "action": "block",
      "message": "Khong duoc dung rm -rf trong du an nay."
    },
    {
      "name": "Dinh dang sau khi sua",
      "when": "after",
      "tool": ["write_file", "replace_in_file"],
      "match": ".rs",
      "action": "run",
      "run": "cargo fmt",
      "timeout_seconds": 60
    },
    {
      "name": "Kiem tra truoc khi push",
      "when": "before",
      "tool": "run_command",
      "match": "git push",
      "action": "run",
      "run": "cargo check --all-targets",
      "message": "Kiem tra phai dat truoc khi push."
    }
  ]
}
```

Ghi chú: lệnh `run` của luật chạy không hỏi xác nhận (vì bạn tự đặt trong tệp cấu hình); hãy chỉ thêm luật bạn tin tưởng.
- Hiển thị thay đổi tệp, xem trước nội dung tệp, lưu lịch sử trò chuyện
- Dán ảnh từ bộ nhớ tạm vào tin nhắn, gửi kèm tệp hoặc thư mục
- Tìm kiếm web, đọc trang web, mở trình duyệt và chụp ảnh xem thử trang web
- Kỹ năng (skill), công cụ MCP, agent con
- Bộ định tuyến tự chọn model theo việc
- Máy chủ web nội bộ: xem và nhắn việc từ điện thoại hoặc trình duyệt, kể cả khi đóng cửa sổ app

## Tải và cài đặt

1. Vào mục **Releases** của repo: https://github.com/phongdolly/Dyllo-Agent/releases/latest
2. Tải tệp **Dyllo.Agent_1.15.0_x64-setup.exe**.
3. Chạy tệp setup, làm theo hướng dẫn. App cài cho tài khoản hiện tại (không cần quyền admin), tạo lối tắt Desktop và Start Menu.
4. Mở **Dyllo Agent** từ Desktop hoặc Start Menu.
5. Lần đầu mở, cửa sổ **Cài đặt** hiện ra. Nhập:
   - **Base URL**: mặc định `https://meoai.top/api/v1`.
   - **API Key**: lấy trong mục API Keys của dashboard meoai.top.
   - **Model**: bấm **Lấy danh sách model** rồi chọn một model.
6. Bấm **Lưu**.

Gỡ app: **Settings → Apps → Dyllo Agent → Uninstall**, hoặc chạy lại tệp setup và chọn gỡ.

App cần WebView2. Windows 11 đã có sẵn. Windows 10 thường cũng có; nếu thiếu, bộ cài sẽ tự tải WebView2.

## Dùng app

**Thanh bên**

- **＋ Cuộc trò chuyện mới**: mở cuộc trò chuyện trống (`Ctrl+N`).
- **Thư mục làm việc**: bấm để chọn thư mục Dyllo Agent được phép đọc và ghi.
- **Tìm cuộc trò chuyện**: gõ để lọc danh sách (`Ctrl+F`).
- Danh sách cuộc trò chuyện nhóm theo thư mục. Bấm để mở lại. Bấm chuột phải để **Đổi tên** hoặc **Xoá**.
- Thẻ **TOKEN ĐÃ DÙNG** hiện số token của cuộc trò chuyện đang mở.
- **⚙ Cài đặt**: mở cửa sổ nhập Base URL, API Key, model, mức suy luận (`Ctrl+,`).
- **Mức suy luận**: bấm nút model ở thanh chat để mở bảng chọn mức ngay trên thanh chat. Bảng có tên mức hiện tại, tên model và thanh trượt 5 nấc: Mặc định, Tắt, Thấp, Cao, Tối đa. Nút model hiện mức đang chọn. Cũng chọn được trong Cài đặt. App gửi kèm `reasoning_effort` (`none`, `low`, `high`, `max`) khi gọi API. Mục này chỉ có tác dụng khi API key trên meoai.top đặt chế độ **Chỉ khi client không truyền**; nếu đặt **Ép áp dụng (ghi đè client)** thì meoai.top luôn dùng mức trên dashboard.

**Thanh trên**

- Nút **☰**: ẩn hoặc hiện thanh bên (`Ctrl+B`).
- Nút tên thư mục: đổi thư mục làm việc.
- Tên cuộc trò chuyện đang mở.
- Nút **Tệp**: ẩn hoặc hiện bảng bên phải (`Ctrl+Shift+E`).

**Khung chat**

- Nhập việc cần làm vào ô dưới cùng rồi nhấn **Enter**. `Shift+Enter` để xuống dòng.
- Nút chọn **model** trong ô nhập: bấm để đổi model nhanh.
- Nút **kẹp giấy**: mở menu **Tải tệp lên** hoặc **Tải thư mục lên** để gửi kèm tệp, ảnh hoặc cả thư mục cho Dyllo Agent. Tệp chữ được đọc nội dung và gửi kèm; thư mục được gửi cây thư mục và nội dung các tệp chữ (bỏ qua `node_modules`, `.git`, `target`...).
- **Dán ảnh**: sao chép ảnh (ví dụ chụp màn hình), bấm vào ô nhập rồi nhấn `Ctrl+V`. Ảnh hiện thành thẻ nhỏ trong ô nhập; bấm **×** để bỏ. Ảnh được lưu ở `%APPDATA%\Dyllo Agent\attachments` và gửi cho model dưới dạng ảnh; nếu model không nhận ảnh, Dyllo Agent tự gửi đường dẫn ảnh dạng chữ.
- Ô **Tự chạy lệnh**: nếu bật, Dyllo Agent chạy lệnh shell mà không hỏi. Mặc định là hỏi trước: app hiện hộp thoại **Dyllo Agent hỏi** để bạn **Cho phép chạy** hoặc **Từ chối**.
- Khi Dyllo Agent làm việc, nút gửi thành nút **■** để dừng giữa chừng.
- Mỗi bước công cụ hiện thành thẻ (Xem thư mục, Đọc tệp, Ghi tệp, Sửa tệp, Chạy lệnh). Bấm để xem tham số và kết quả.
- Thẻ **Suy nghĩ của Dyllo Agent** hiện phần suy nghĩ của model (thu gọn sẵn). Bấm để mở.
- Câu trả lời hiện chữ markdown, bảng, khối mã tô màu và nút **Sao chép**.
- Cuối câu trả lời có thời gian chạy và nút **Xem thay đổi →**.
- Màn hình chào có ô giới thiệu và 6 gợi ý việc mẫu. Bấm để gửi ngay.

**Bảng bên phải**

- Tab **TỆP**: cây tệp của thư mục làm việc. Bấm mũi tên để mở thư mục con, bấm tên tệp để xem trước nội dung. Có nút **↻** để tải lại và nút **✕** để đóng bảng.
- Tab **THAY ĐỔI**: danh sách tệp Dyllo Agent đã ghi hoặc sửa trong cuộc trò chuyện, kèm số dòng thêm (+), bớt (−). Bấm vào tệp để xem nội dung hiện tại.
- Màn xem trước có nút **‹** để quay lại và nút **Sao chép** nội dung tệp.

**Lịch sử trò chuyện**

App lưu lịch sử trong `%APPDATA%\Dyllo Agent\chats.json`. Lịch sử dùng chung giữa app và giao diện web. Xoá một cuộc trò chuyện bằng chuột phải trong thanh bên.

**Web, điện thoại và chạy nền**

- App tự chạy máy chủ web nội bộ ở cổng `4870` (cấu hình `web_port`). Mở **Cài đặt → MÁY CHỦ WEB & ĐIỆN THOẠI** để xem liên kết trên máy, liên kết cùng Wi-Fi cho điện thoại và mã truy cập.
- Bấm **Bật truy cập từ xa (miễn phí)** để tạo liên kết công khai qua SSH (serveo.net, dự phòng localhost.run). App dùng `ssh.exe` có sẵn trong Windows 10/11. Chỉ cần token của bạn ở meoai.top; không cần thẻ. Liên kết có dạng `https://…/t/<mã>`: mở là vào ngay, không phải nhập mã. Điện thoại tự nhớ mã cho lần sau. Khi tắt app hẳn, liên kết tắt theo. App nhớ trạng thái đang bật trong `config.json` (`tunnel_on`): mở lại app hoặc cài bản mới thì tự bật lại truy cập từ xa, giữ nguyên liên kết cố định. Bấm tắt trong Cài đặt thì app mới thôi tự bật. App tự bật lại liên kết khi Serveo hết hạn (khoảng 10 phút chưa đăng ký khóa, khoảng 30 phút có khóa): cùng tên cố định nếu có khóa. Nếu Serveo từ chối hoặc phải đổi liên kết, app báo bằng thông báo Windows và dòng lỗi trong Cài đặt, rồi tự thử lại. Bấm **Đăng ký Serveo (nhanh, tên cố định)** để có tên cố định: đăng nhập Google/GitHub một lần để thêm khóa tự tạo, rồi tắt và bật lại truy cập từ xa. Serveo miễn phí có trang cảnh báo của Serveo, bấm “Continue to Site” là vào. Bật **Tự chạy cùng Windows** trong Cài đặt (mục TỰ CHẠY & CẬP NHẬT) để app tự chạy ẩn ở khay khi mở máy. Cũng trong mục đó, app tự kiểm tra bản mới trên GitHub và báo khi có bản mới; bấm **Tải và cài bản mới** để app tải, cài rồi tự mở lại.
- Đóng cửa sổ app: app thu xuống khay hệ thống, agent và máy chủ web vẫn chạy. Bấm đúp biểu tượng khay để mở lại. Chọn **Thoát hẳn** trong menu chuột phải của biểu tượng khay để tắt hẳn.
- Giao diện web có đủ: danh sách dự án, chat, gửi tin, dừng, duyệt lệnh, đổi model `auto`.

**Kỹ năng, MCP, agent con, bộ định tuyến model**

- **Kỹ năng**: đặt tệp `.md` trong `<dự án>\.dyllo\skills\` hoặc `%APPDATA%\Dyllo Agent\skills\`. Phần đầu tệp có `name:` và `description:` giữa hai dòng `---`, sau đó là hướng dẫn. Agent gọi `use_skill` khi việc khớp mô tả.
- **MCP**: sửa `%APPDATA%\Dyllo Agent\mcp.json`, mục `servers` gồm `command`, `args`, `env`. Công cụ MCP hiện với agent dưới tên `mcp__<server>__<tool>`.
- **Agent con**: agent gọi `spawn_subagent(task)` để tách việc tìm kiếm/đọc nhiều tệp sang ngữ cảnh riêng.
- **Bộ định tuyến**: chọn model **Tự động (router)** trong bảng model hoặc nhập `auto` trong Cài đặt. Agent tự chọn model rẻ/nhanh cho việc thường, model mạnh cho việc khó, model nhìn ảnh khi có ảnh, và tự thử model khác khi lỗi.

## Cấu hình và bảo mật

- Cấu hình nằm ở `%APPDATA%\Dyllo Agent\config.json` trên máy bạn. Key không bị đưa lên GitHub.
- Có thể cấu hình bằng biến môi trường thay vì tệp: `DYLLO_API_KEY`, `DYLLO_BASE_URL`, `DYLLO_MODEL`.
- Dyllo Agent chỉ đọc và ghi tệp bên trong thư mục làm việc. Đường dẫn ra ngoài sẽ bị từ chối.
- Lệnh shell luôn hỏi trước, trừ khi bạn bật **Tự chạy lệnh**.
- Agent có thể sửa hoặc ghi đè tệp. Nên commit hoặc sao lưu trước khi giao việc lớn.
- App chỉ gửi dữ liệu tới API bạn đã cấu hình. Không gửi đi nơi nào khác.

## Tự build từ mã nguồn

Cần:

- Windows 10/11 x64, WebView2 (có sẵn trên Windows 11)
- Rust (bản `x86_64-pc-windows-msvc`) và Visual Studio Build Tools 2022
- Tauri CLI 2: `cargo install tauri-cli --version "^2"`

Build:

```bash
cd app
cargo tauri build
```

Kết quả:

- `app/src-tauri/target/release/Dyllo Agent.exe`: tệp chạy chính
- `app/src-tauri/target/release/bundle/nsis/Dyllo Agent_1.15.0_x64-setup.exe`: bộ cài setup

## Cấu trúc

```text
Dyllo-Agent/
├─ app/
│  ├─ ui/                    giao diện (HTML, CSS, JS, không cần mạng)
│  │  ├─ index.html
│  │  ├─ styles.css
│  │  ├─ app.js              logic giao diện
│  │  ├─ webui.html          giao diện web cho điện thoại/trình duyệt
│  │  └─ markdown.js         hiển thị markdown và tô màu mã
│  └─ src-tauri/             lõi app (Rust)
│     ├─ src/lib.rs          agent, công cụ, gọi API, bộ định tuyến
│     ├─ src/artifacts.rs    tạo Word/Excel/PDF/slide và bản xem trước
│     ├─ src/docread.rs      đọc chữ trong PDF/Word/Excel/PowerPoint đính kèm
│     ├─ src/net.rs          tìm web, đọc trang, chụp ảnh trang web
│     ├─ src/mcp.rs          MCP client (stdio)
│     ├─ src/server.rs       máy chủ web nội bộ và truy cập từ xa (SSH)
│     ├─ src/main.rs         mở cửa sổ app
│     ├─ tauri.conf.json     cấu hình app và bộ cài
│     ├─ capabilities/       quyền cửa sổ
│     ├─ icons/              biểu tượng app
│     ├─ Cargo.toml
│     └─ build.rs
├─ .gitignore
├─ LICENSE
└─ README.md
```

## Giấy phép

MIT. Xem tệp `LICENSE`.
