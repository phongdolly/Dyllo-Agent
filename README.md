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
- Luật tự động trước hoặc sau mỗi thao tác, đọc từ tệp cấu hình `rules.json` (xem mục “Luật tự động” bên dưới); thêm, sửa, bật/tắt, xoá và **thử luật** ngay trong **Cài đặt**
- Bảo mật: API Key được mã hoá bằng Windows DPAPI; lệnh shell nguy hiểm luôn bị chặn; lệnh rủi ro hoặc chạm đường dẫn ngoài dự án luôn hỏi lại (kể cả khi bật Tự chạy lệnh)
- Chống bị meoai chặn: giới hạn tốc độ (RPM) và số request đồng thời phía app; tự rút gọn lịch sử/ảnh/nén output công cụ khi body vượt giới hạn; tự chờ backoff (tôn trọng `Retry-After`) và thử lại khi gặp HTTP 413/429/block tạm thời; nén ảnh đính kèm lớn trước khi gửi
- Nhiều cuộc trò chuyện chạy song song, mỗi cuộc có nút dừng riêng và báo khi xong
- Đọc luồng chat khác: `list_chats` để xem danh sách, `read_chat` để đọc nội dung một cuộc trò chuyện đã lưu
- Tạo tài liệu: Word `.docx` (`create_document`), Excel `.xlsx` (`create_spreadsheet`), PDF (`create_pdf`) và slide PowerPoint `.pptx` (`create_slides`), có khung xem trước ngay trong app
- Gợi ý bước tiếp theo: sau mỗi câu trả lời có 3–4 nút gợi ý bấm nhanh, kèm nút đánh giá tốt/chưa tốt, trả lời lại và sao chép câu trả lời
- Tìm chữ trong mã (`search_code`) và tìm tệp theo mẫu (`find_files`)
- Đổi tên/di chuyển tệp (`move_path`), xoá tệp (`delete_path`, luôn hỏi xác nhận trước khi xoá)
- Hoàn tác thay đổi tệp của một lượt: nút **Hoàn tác thay đổi tệp** dưới câu trả lời; bản sao tệp gốc lưu trong `%APPDATA%\Dyllo Agent\backups`
- Tự nén lịch sử trò chuyện khi quá dài để tiết kiệm token
- Tự đọc hướng dẫn dự án trong `.dyllo/AGENTS.md` (hoặc `AGENTS.md`) và đưa vào lời nhắc
- Đọc nội dung tệp PDF, Word `.docx`, Excel `.xlsx`, PowerPoint `.pptx` gửi kèm tin nhắn
- Quản lý MCP ngay trong **Cài đặt**: bật/tắt, sửa, xoá server và thêm nhanh mẫu GitHub, trình duyệt (Playwright), tệp trong dự án
- Gửi input vào lệnh nền (`send_background_input`), hỏi bạn chọn đáp án (`ask_user`), lập kế hoạch việc cần làm (`update_plan`) hiện ở đầu khung chat
- Tìm toàn văn trong lịch sử chat: ô tìm ở thanh bên và công cụ `search_chats` cho agent
- Tạo ảnh từ mô tả (`create_image`), lưu tệp `.jpg`, xem trước ngay trong app
- Ước tính chi phí USD theo lượt và cả phiên từ bảng giá model trên máy chủ API; đặt giới hạn token mỗi phiên
- Tab **WEB** ở bảng bên phải: xem trực tiếp trang web đang chạy; tự mở khi agent gọi `browser_preview`
- Điều khiển Chrome có sẵn: agent tự mở trang, bấm, gõ, cuộn và chụp ảnh (`browser_navigate`, `browser_click`, `browser_type`, `browser_scroll`, `browser_screenshot`); ảnh chụp được gửi kèm để model tự nhìn
- Điều khiển chuột và bàn phím thật trên Windows: xem màn hình (`pc_screenshot`), di chuột, bấm, cuộn, kéo (`pc_mouse_move`, `pc_mouse_click`, `pc_mouse_scroll`, `pc_mouse_drag`), gõ chữ có dấu (`pc_type`), bấm phím và tổ hợp phím (`pc_key`). Mỗi thao tác (trừ chụp màn hình) luôn hỏi bạn cho phép trước
- Tạo dự án nhanh từ mẫu có sẵn: nút **Tạo dự án từ mẫu…** ở thanh bên hoặc công cụ `list_templates`, `create_project` (trang tĩnh, React + Vite, Tauri 2, Python)
- Đăng trang web tĩnh lên GitHub Pages bằng công cụ `publish_github_pages` (dùng tài khoản GitHub đã đăng nhập bằng `gh` CLI, luôn hỏi bạn trước khi đẩy)
- Trang HTML sống, chia sẻ link chỉ xem: `share_page`, `update_share`, `revoke_share`, `list_shares`; link có hạn dùng, thu hồi được trong **Cài đặt → TRANG ĐÃ CHIA SẺ**, xuất PDF bằng `export_pdf`
- Web điện thoại cài lên màn hình chính (PWA): có biểu tượng riêng, nút cài đặt và thông báo khi agent xong hoặc đang chờ duyệt; bấm duyệt ngay trên điện thoại
- Diff đỏ/xanh, chấp nhận/từ chối từng tệp: tab **THAY ĐỔI** hiện từng dòng thêm/xoá màu xanh/đỏ; bấm ✓ để chấp nhận hoặc ✕ để khôi phục tệp về trước khi sửa
- Duyệt trước khi ghi: bật trong **Cài đặt → DUYỆT THAY ĐỔI TỆP**, hộp thoại hiện diff đỏ/xanh trước khi ghi/sửa/đổi tên tệp (kể cả khi bật Tự chạy lệnh)
- Nhánh Git riêng cho từng chat (git worktree): nút **Nhánh riêng** tạo worktree/nhánh `dyllo/<mã chat>` để nhiều chat chạy song song không đụng nhau; bấm lại để gộp về nhánh chính (tự commit thay đổi trong nhánh trước, huỷ merge an toàn nếu xung đột) hoặc bỏ nhánh
- Công cụ Git cho agent: `git_status`, `git_diff`, `git_branch`, `git_commit`, `git_create_pr` (thao tác thay đổi nhánh/commit/push PR luôn hỏi xác nhận trước)
- Agent **reviewer** độc lập (`spawn_subagent(role="reviewer")`): tự rà bảo mật/lỗi kiến trúc/thay đổi sau khi sửa mã (mặc định bật **Tự rà soát** trong Cài đặt), chỉ đọc + chạy kiểm tra, không sửa tệp
- **Tác vụ định kỳ** (lịch cron/timer trong app): tạo/sửa/bật/tắt/chạy ngay/xoá trong **Cài đặt → TÁC VỤ ĐỊNH KỲ** hoặc công cụ `schedule_task`, `list_scheduled_tasks`, `cancel_scheduled_task`; chạy ngầm kể cả khi app ở khay
- **Index toàn repo** (`repo_index`): tổng quan cấu trúc, phân bố ngôn ngữ, tóm tắt tệp và liệt kê hàm/struct/class trong mã để agent nắm dự án nhanh
- **Sửa ảnh nâng cao**: `edit_image` thêm hiệu ứng `sharp` (làm nét), `blur`, `border`, `watermark` (chữ), `overlay` (phủ màu trong suốt) và action `ai` (sửa ảnh bằng AI qua dịch vụ miễn phí Pollinations, cần mạng)
- **Trình sửa tài liệu**: công cụ `edit_document` và nút **Sửa** trong khung xem trước để sửa trực tiếp Word/Excel/PowerPoint/PDF đã tạo (thay chữ, thêm nội dung, đổi tiêu đề, sửa ô Excel, thêm/sửa/xoá slide); tự tạo lại tệp và bản xem trước
- **OAuth hướng dẫn 1 nút**: nút **Hướng dẫn 1 nút / Đăng nhập 1 nút** mở trang tạo ứng dụng, chép sẵn Redirect URI, hướng dẫn từng bước và tự mở trang đăng nhập sau khi lưu Client ID/Secret
- **CLI `dyllo`**: gọi `Dyllo Agent.exe --help`, `--version`, `status`, `doctor`, `models`, `ask "<câu hỏi>"`, `chat-list`, `chat-delete <id>`, `open-config`, `ping`

## Hướng dẫn dự án (`AGENTS.md`)

Mỗi lần chạy, Dyllo Agent đọc tệp hướng dẫn của dự án và đưa vào lời nhắc hệ thống:

- `<thư mục dự án>\.dyllo\AGENTS.md` (ưu tiên)
- `<thư mục dự án>\AGENTS.md` (nếu không có tệp trên)

Tệp là văn bản thuần (tối đa 12.000 ký tự). Ghi các quy ước của dự án vào đây, ví dụ cách đặt tên, lệnh kiểm tra, thư mục cần tránh. Sửa tệp là có hiệu lực ngay ở lượt sau.

## Hoàn tác thay đổi tệp

Trước khi ghi, sửa, tạo tài liệu, đổi tên hay xoá tệp, Dyllo Agent lưu bản sao tệp gốc vào `%APPDATA%\Dyllo Agent\backups`. Sau khi xong lượt, dưới câu trả lời có nút **Hoàn tác thay đổi tệp** để đưa các tệp về trạng thái trước lượt đó (tệp mới tạo sẽ bị xoá, tệp bị xoá được khôi phục). Nếu tệp đã bị sửa tiếp sau đó, app sẽ không hoàn tác để tránh ghi đè và báo rõ tệp nào. App giữ tối đa 80 bản hoàn tác gần nhất.

## Diff đỏ/xanh, chấp nhận và duyệt thay đổi tệp

- Mở tab **THAY ĐỔI** ở bảng bên phải để xem danh sách tệp agent đã sửa/tạo trong cuộc trò chuyện, kèm `+`/`−`. Bấm vào tệp để xem diff đỏ/xanh từng dòng (số dòng cũ/mới, dòng thêm màu xanh, dòng xoá màu đỏ, dấu `...` cho đoạn giữa được lược).
- Mỗi tệp có nút ✓ **Chấp nhận** (giữ thay đổi, xoá khỏi danh sách chờ) và ✕ **Từ chối** (khôi phục tệp về trước khi sửa, hoặc xoá nếu là tệp mới tạo). Nút **Xem tệp** mở nội dung đầy đủ; nếu tệp đã bị sửa tiếp sau đó, app báo rõ trên tệp đó.
- Bật **Cài đặt → DUYỆT THAY ĐỔI TỆP** để mỗi lần agent gọi `write_file`, `replace_in_file`, `move_path` sẽ hiện hộp thoại **Dyllo Agent hỏi** kèm diff đỏ/xanh trước khi ghi lên đĩa (kể cả khi đã bật **Tự chạy lệnh**). Bỏ qua sẽ từ chối thao tác đó.

## Trình sửa tài liệu và sửa ảnh AI (Đợt 3)

- **Sửa tài liệu `edit_document`**: mở tệp `.docx`/`.xlsx`/`.pptx`/`.pdf` đã tạo bằng Dyllo rồi gửi `op` thích hợp:
  - Word/PDF: `replace` (`find`, `replace`), `append`/`prepend` (`text`), `set_title` (`title`), `set_content` (`content`).
  - Excel: `set_cell` (`sheet?`, `row`, `col` từ 1, `value`), `add_sheet` (`sheet`, `rows`), `replace`.
  - PowerPoint: `replace`, `set_slide` (`slide` từ 1, `title`/`bullets`/`content`), `add_slide`, `delete_slide`, `set_title`.
  - Trong khung xem trước của app còn có nút **Sửa** để nhập JSON nhanh. Mỗi lần sửa tệp và bản xem trước được tạo lại; hỗ trợ hoàn tác như các tệp khác.
- **Sửa ảnh `edit_image`**: ngoài `resize`, `crop`, `rotate`, `grayscale`, có thêm `sharp` (width = mức 10..30), `blur` (width = bán kính 1..40), `border` (width, height = mã màu hex), `watermark` (`text`), `overlay` (width = độ đục 1..100, height = mã màu) và `ai` (`prompt`, gọi dịch vụ Pollinations miễn phí, cần internet).
- **OAuth 1 nút**: trong **Cài đặt → KẾT NỐI ỨNG DỤNG (OAUTH)**, bấm **Hướng dẫn 1 nút** để mở trang tạo ứng dụng + hiện Redirect URI (có nút sao chép) + các bước; sau khi dán Client ID/Secret bấm **Lưu & Kết nối** để tự mở trang đăng nhập ngay.
- **CLI**: chạy `"Dyllo Agent.exe" --help` từ terminal (PowerShell/cmd). Lệnh `ask` gọi agent một lượt trong thư mục hiện tại, hỗ trợ `--cwd`, `--model`, `--max-iter`, `--json`; các thao tác cần giao diện/đồng ý (xóa tệp, lệnh shell, chuột/bàn phím, đăng web) sẽ tự chặn và báo rõ trong CLI.

## Agent reviewer và tác vụ định kỳ (Đợt 2)

### Reviewer độc lập
- Bật/tắt trong **Cài đặt → DUYỆT THAY ĐỔI & TỰ RÀ SOÁT** (`auto_self_review`, mặc định bật). Sau khi agent sửa mã, tự xem lại (`review_changes`), chạy kiểm tra (`run_checks`) và đạt, app tự gọi agent con **reviewer** (vai trò `reviewer`) để rà lỗi logic, bảo mật, mất dữ liệu, race condition, kiến trúc. Reviewer chỉ đọc + chạy kiểm tra, không sửa tệp; kết quả hiện trong thẻ **Rà soát độc lập (reviewer)** dưới câu trả lời và agent chính tự sửa lỗi nghiêm trọng.
- Agent cần biết cũng có thể chủ động gọi `spawn_subagent(task, role="reviewer")` bất cứ lúc nào.

### Tác vụ định kỳ
- **Cài đặt → TÁC VỤ ĐỊNH KỲ**: bật/tắt lịch chạy ngầm (`enable_schedules`), thêm tác vụ theo chu kỳ phút (`interval_minutes`) hoặc mỗi ngày `HH:MM`, bật/tắt/xoá/chạy ngay từng tác vụ. Lưu trong `%APPDATA%\Dyllo Agent\scheduled_tasks.json`.
- Mỗi lần chạy, app tạo một cuộc trò chuyện mới (tiêu đề = tên tác vụ) và chạy agent ngầm (vòng lặp kiểm tra mỗi 20 giây, chạy kể cả khi app thu khay). Kết quả xem trong lịch sử chat bình thường.
- Công cụ cho agent: `schedule_task`, `list_scheduled_tasks`, `cancel_scheduled_task`.

### Index toàn repo
- Công cụ `repo_index` (`detail: "summary" | "symbols"`, `path?`, `max_files?`) quét tối đa 4000 tệp (bỏ qua `node_modules`, `.git`, `target`, `dist`, `build`, ...), trả về tổng số tệp/dung lượng, phân bố đuôi tệp, thư mục nhiều tệp, tệp gốc và tóm tắt các tệp mã kèm danh sách hàm/struct/class. Dùng ở đầu việc lớn để agent nắm cấu trúc dự án nhanh hơn.

## Nhánh Git riêng cho từng chat (worktree)

- Nút **Nhánh riêng** ở thanh trên tạo một git worktree + nhánh `dyllo/<mã chat>` riêng cho cuộc trò chuyện đang mở (lưu ở `%LOCALAPPDATA%\Dyllo Agent\worktrees\...`, thông tin trong `%APPDATA%\Dyllo Agent\worktrees.json`). Các chat song song có thể làm trên nhánh riêng, không đè lên thư mục chính.
- Bấm lại nút **Nhánh: ...** để **Gộp về nhánh chính** (tự commit thay đổi chưa commit trong nhánh riêng, kiểm tra repo chính sạch, gộp `--no-ff`; nếu xung đột sẽ tự huỷ merge an toàn và giữ nguyên nhánh để bạn xử lý) hoặc bỏ nhánh. Xoá cuộc trò chuyện sẽ tự dọn worktree/nhánh liên quan.
- Công cụ Git cho agent: `git_status` (xem trạng thái nhánh/tệp), `git_diff` (xem diff chưa commit), `git_branch` (liệt kê/tạo/chuyển nhánh), `git_commit` (stage tất cả và commit), `git_create_pr` (push nhánh và mở Pull Request bằng `gh`). Các thao tác tạo/chuyển nhánh, commit, push/PR luôn hỏi bạn xác nhận trước; agent con không được dùng các công cụ Git thay đổi.

## MCP trong Cài đặt

Mở **Cài đặt → MCP (CÔNG CỤ NGOÀI)** để quản lý server MCP (stdio) mà không cần sửa tệp bằng tay:

- Mỗi server có ô bật/tắt (tự lưu ngay), nút **Sửa** để đưa cấu hình vào biểu mẫu và nút **Xoá**. Server đang tắt có `"disabled": true` trong `%APPDATA%\Dyllo Agent\mcp.json` và không được khởi động.
- Thêm nhanh bằng nút mẫu: **GitHub** (`npx -y @modelcontextprotocol/server-github`, cần token trong biến `GITHUB_PERSONAL_ACCESS_TOKEN`), **Trình duyệt (Playwright)** (`npx -y @playwright/mcp@latest`) và **Tệp trong dự án** (`npx -y @modelcontextprotocol/server-filesystem` kèm thư mục dự án). Bấm mẫu để điền sẵn, sửa nếu cần rồi bấm **Thêm / cập nhật server**.
- Các mẫu dùng `npx` nên cần cài Node.js trên máy. Sau khi lưu, server tự khởi động lại ở lượt chat sau; công cụ MCP hiện với agent tên `mcp__<server>__<tool>`.

## Hỏi đáp, kế hoạch và lệnh nền

- **Hỏi bạn chọn (`ask_user`)**: khi cần quyết định, agent gọi `ask_user` với 2–6 lựa chọn. App hiện hộp thoại **Dyllo Agent hỏi**: bấm một lựa chọn, hoặc nhập câu trả lời khác rồi bấm **Gửi**, hoặc **Bỏ qua**. Trên giao diện web, câu hỏi hiện dạng hộp thoại chọn/nhập.
- **Kế hoạch việc cần làm (`update_plan`)**: với việc nhiều bước, agent gửi danh sách việc (đang chờ, đang làm, xong). App hiện thẻ **Kế hoạch** ở đầu khung chat và cập nhật theo từng bước.
- **Gửi input vào lệnh nền (`send_background_input`)**: lệnh nền nhận được dòng chữ gửi vào stdin (tự thêm Enter), dùng cho chương trình hỏi đáp, REPL hay script tương tác. Đọc phản hồi bằng `read_background_output`.

## Tìm trong lịch sử chat

- Ô tìm kiếm ở thanh bên lọc theo toàn bộ nội dung: tiêu đề, tin nhắn của bạn và câu trả lời của agent (không chỉ tiêu đề).
- Agent có công cụ `search_chats(query)` để tìm trong mọi cuộc trò chuyện đã lưu và trả về đoạn trích kèm mã cuộc trò chuyện; sau đó có thể gọi `read_chat` để đọc thêm.

## Tạo ảnh

meoai.top không có API tạo ảnh, nên công cụ `create_image` dùng dịch vụ ảnh miễn phí Pollinations (`image.pollinations.ai`). Agent gọi `create_image(path, prompt, width?, height?)` với đường dẫn `.jpg`; ảnh được lưu trong thư mục làm việc, hiện trong bảng bên phải và có thể hoàn tác như các tệp khác. Ảnh do AI tạo bằng dịch vụ bên ngoài (miễn phí, không cần tài khoản); kết nối internet là cần thiết.

## Chi phí và giới hạn token

- App lấy bảng giá model từ `GET /models` của máy chủ API (USD trên 1 triệu token vào/ra) rồi ước tính chi phí từng lượt theo token thực tế. Dưới mỗi câu trả lời hiện token vào/ra và chi phí ước tính; thẻ **TOKEN ĐÃ DÙNG** ở thanh bên hiện tổng của cả cuộc trò chuyện kèm chi phí.
- **Cài đặt → CHI PHÍ & GIỚI HẠN TOKEN**: đặt **Giới hạn token mỗi phiên** (`max_chat_tokens`, 0 = không giới hạn). Khi tổng token vào + ra của cuộc trò chuyện đạt giới hạn, app báo và không gửi tin nhắn mới cho tới khi bạn tăng giới hạn hoặc mở cuộc trò chuyện mới.
- **Cài đặt → CHỐNG CHẶN & GIỚI HẠN API (MEOAI)**: đặt `max_requests_per_minute` (mặc định 120 RPM), `max_concurrent_requests` (4), `max_requests_per_retry` (4), `max_request_body_bytes` (1.500.000 byte ≈ 1500 KB), bật/tắt tự rút gọn (`enable_context_trim`) và `context_trim_percent` (70%). Khi bật, trước mỗi lượt gửi lên meoai app kiểm tra kích thước body JSON; nếu vượt giới hạn hoặc meoai trả HTTP 413, app tự bỏ ảnh base64 cũ, rút gọn output công cụ, nén lịch sử rồi thử lại. Gặp HTTP 429 hoặc 403 (block tạm thời), app tự chờ theo backoff có jitter (tôn trọng header `Retry-After`) rồi thử lại. Ảnh đính kèm lớn hơn 2 MB được nén tự động trước khi gửi.
- Nếu máy chủ API không trả bảng giá cho model đang dùng, app chỉ hiện số token, không hiện chi phí.

## Xem trước trang web (tab WEB)

- Bảng bên phải có thêm tab **WEB**. Nhập địa chỉ trang đang chạy (ví dụ `http://127.0.0.1:3000`) rồi bấm **Mở** để xem trực tiếp trong app; nút **↻** tải lại trang.
- Khi agent gọi `browser_preview`, app tự chuyển sang tab **WEB** và mở địa chỉ đó. Địa chỉ được nhớ cho lần mở sau.
- Một số trang chặn nhúng trong khung (tiêu đề `X-Frame-Options`/`CSP`) sẽ không hiện được trong tab WEB; khi đó hãy dùng `browser_open` để mở bằng trình duyệt.

## Điều khiển Chrome có sẵn

Dyllo Agent dùng Google Chrome (hoặc Microsoft Edge) đã cài trên máy, chạy ẩn, không cần Node và không cần Playwright. Agent điều khiển trình duyệt qua cổng gỡ lỗi chỉ mở trên `127.0.0.1`:

- `browser_navigate(url, width?, height?)`: mở trang, giữ phiên Chrome cho các bước sau. Gọi lại để chuyển sang trang khác trong cùng phiên.
- `browser_click(selector?, text?)`: bấm theo selector CSS hoặc theo chữ hiển thị trên nút/liên kết. Nếu bấm mở tab mới, phiên tự chuyển sang tab đó.
- `browser_type(selector?, text, clear?, press_enter?)`: gõ chữ (kể cả tiếng Việt) vào ô nhập; `selector` bỏ trống thì gõ vào ô đang chọn. `clear` mặc định `true`; `press_enter` mặc định `false`.
- `browser_scroll(direction?, amount?)`: cuộn bằng bánh xe chuột (mặc định xuống 600px) và tự dùng lệnh cuộn của trang nếu bánh xe không làm trang dịch chuyển.
- `browser_screenshot()`: chụp khung nhìn hiện tại thành PNG, lưu ở `%APPDATA%\Dyllo Agent\screenshots\web-<thời gian>.png`, rồi gửi ảnh cho model ở lượt kế tiếp để model tự nhìn.
- `browser_close()`: đóng phiên Chrome ẩn. App cũng tự đóng khi thoát.

Agent nên làm mỗi lượt một thao tác rồi gọi `browser_screenshot` để xem kết quả. Nếu đang dùng model **Tự động (router)**, app tự chọn model nhìn ảnh khi có ảnh chụp; nếu đang chọn một model không nhận ảnh, app gửi đường dẫn ảnh dạng chữ thay vì ảnh. `browser_preview` vẫn dùng cho kiểm tra nhanh một lần; `browser_open` mở trang trong trình duyệt thường để bạn xem.

## Điều khiển chuột và bàn phím máy tính

Dyllo Agent điều khiển được chuột và bàn phím thật trên Windows (không chỉ trong trình duyệt):

- `pc_screenshot()`: chụp màn hình chính thành PNG, lưu ở `%APPDATA%\Dyllo Agent\screenshots\pc-<thời gian>.png` và gửi ảnh cho model tự nhìn.
- `pc_mouse_move(x, y)`: di chuyển con trỏ tới tọa độ pixel trên màn hình chính.
- `pc_mouse_click(x?, y?, button?, clicks?)`: bấm trái/phải/giữa, bấm đúp với `clicks: 2`; bỏ tọa độ thì bấm tại chỗ đang đứng.
- `pc_mouse_scroll(direction?, amount?)`: cuộn xuống/lên/trái/phải.
- `pc_mouse_drag(from_x, from_y, to_x, to_y, button?)`: kéo chuột (kéo cửa sổ, thanh trượt, bôi đen chữ).
- `pc_type(text)`: gõ chữ Unicode (kể cả tiếng Việt có dấu) vào cửa sổ đang được chọn.
- `pc_key(keys, times?)`: bấm phím hoặc tổ hợp phím như `enter`, `esc`, `tab`, `f5`, `ctrl+s`, `alt+tab`, `ctrl+shift+t`, `win`.

Mỗi thao tác chuột/bàn phím (trừ `pc_screenshot`) **luôn hỏi bạn cho phép** trước khi làm, kể cả khi bật Tự chạy lệnh. Agent con không được dùng các công cụ này. Cách dùng hiệu quả: chụp màn hình → xem vị trí → làm một thao tác → chụp lại để kiểm tra.

## Mẫu dự án

Bấm **Tạo dự án từ mẫu…** ở thanh bên: chọn mẫu, đặt tên thư mục, chọn thư mục cha rồi bấm **Tạo dự án**. App tạo sẵn các tệp rồi mở luôn dự án mới. Có 4 mẫu: **Trang web tĩnh** (HTML/CSS/JS), **React + Vite**, **Ứng dụng Tauri 2**, **Python**. Agent cũng gọi được `list_templates` và `create_project(template, name, parent?)`.

## Đăng web tĩnh lên GitHub Pages

Công cụ `publish_github_pages(folder?, repo?, description?)` đẩy thư mục tĩnh (phải có `index.html`) lên nhánh `gh-pages` của GitHub Pages. App dùng GitHub CLI (`gh`) đã đăng nhập trên máy; nếu kho chưa có thì tự tạo kho **công khai** (tên kho mặc định theo tên thư mục) rồi bật Pages. **Mỗi lần đăng đều hỏi bạn cho phép trước khi đẩy** — kể cả khi bật Tự chạy lệnh. Cần cài `gh` (https://cli.github.com) và chạy `gh auth login` một lần. Sau khi đẩy, GitHub cần 1–2 phút để trang lên sóng.

## Trang HTML sống, chia sẻ link chỉ xem

Agent dùng `share_page(title, html, expires_in?, refresh_seconds?)` để tạo trang HTML (bảng điều khiển, sơ đồ, bảng trắng, báo cáo) và trả về link công khai dạng `/s/<id>`:

- Chỉ xem, không cần mã truy cập. `expires_in` nhận `30m`, `12h`, `7d`, `2w` hoặc `never`; `refresh_seconds` cho trang tự tải lại.
- `update_share(id, title?, html?, expires_in?, refresh_seconds?)` cập nhật nội dung, giữ nguyên link cũ.
- `revoke_share(id)` thu hồi ngay; link cũ báo không tồn tại. Trong **Cài đặt → TRANG ĐÃ CHIA SẺ** có thể chép link hoặc thu hồi.
- Link dùng địa chỉ tunnel nếu đang bật **Truy cập từ xa**, không thì dùng `localhost` (chỉ mở trên máy này).
- `export_pdf(path, share_id? | html? | url?)` xuất trang hoặc HTML thành tệp PDF trong dự án bằng Chrome/Edge chạy ẩn.

## Web điện thoại trên màn hình chính (PWA)

Mở trang web của Dyllo Agent trên điện thoại rồi bấm nút **cài lên màn hình chính** (biểu tượng mũi tên xuống ở thanh trên; trên iPhone dùng Chia sẻ → Thêm vào MH chính). App có tên **Dyllo**, biểu tượng riêng và mở toàn màn hình. Bấm chuông ở thanh trên để bật thông báo: khi agent xong, đang chờ duyệt hoặc đang hỏi bạn, điện thoại báo để bạn mở và bấm **Cho phép / Từ chối** ngay. Thông báo web cần HTTPS (tunnel) hoặc localhost và quyền của trình duyệt.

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
- Kỹ năng (skill), công cụ MCP (stdio hoặc Streamable HTTP qua URL), agent con
- Xem trực tiếp phiên Chrome ẩn và lỗi trang (JS, console, HTTP 4xx/5xx) trong bảng WEB
- Đăng nhập GitHub 1 chạm bằng `gh`, gọi GitHub API (đọc repo, issue, PR; ghi luôn hỏi)
- Kết nối ứng dụng OAuth: Notion, Slack, Gmail (công cụ tìm đọc, gửi/tạo luôn hỏi)
- Giọng đọc Windows (`text_to_speech`), sửa ảnh cơ bản (`edit_image`), video từ ảnh (`create_video`, cần ffmpeg)
- Điều khiển ứng dụng Windows bằng cây nút/ô nhập (UI Automation): `ui_windows`, `ui_tree`, `ui_click`, `ui_set_text`, `ui_activate` — bấm đúng nút, nhập chữ không cần tọa độ (luôn hỏi trước)
- Chạy lệnh quyền quản trị: `run_as_admin` (luôn hỏi trước, Windows hiện cửa sổ UAC)
- Danh mục dịch vụ bên thứ ba: `find_service`, `service_guide` (Supabase, Neon, Vercel, Netlify, Cloudflare, Railway, Render, Stripe, Resend, Upstash, Firebase, Google Cloud) kèm hướng dẫn đăng ký và biến môi trường
- Đăng web nhanh: `publish_site`, `list_sites`, `unpublish_site` — phục vụ thử mục tĩnh tại `/site/<id>/` qua máy chủ web/tunnel
- Đồng bộ kỹ năng giữa các máy qua GitHub Gist bí mật: nút **Đẩy lên GitHub** / **Kéo về máy** trong Cài đặt hoặc công cụ `sync_skills`
- Âm thanh: `create_sound` (hiệu ứng), `create_music` (nhạc nền đơn giản, không phải AI); dựng video: `edit_video` (cắt, đổi cỡ, đổi tốc độ, tắt tiếng, ghép giọng đọc, đốt phụ đề .srt)
- Bộ định tuyến tự chọn model theo việc
- Máy chủ web nội bộ: xem và nhắn việc từ điện thoại hoặc trình duyệt, kể cả khi đóng cửa sổ app

## Tải và cài đặt

1. Vào mục **Releases** của repo: https://github.com/phongdolly/Dyllo-Agent/releases/latest
2. Tải tệp **Dyllo.Agent_1.25.0_x64-setup.exe**.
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
- **Tìm trong lịch sử chat**: gõ để lọc theo tiêu đề và toàn bộ nội dung tin nhắn/câu trả lời (`Ctrl+F`).
- Danh sách cuộc trò chuyện nhóm theo thư mục. Bấm để mở lại. Bấm chuột phải để **Đổi tên** hoặc **Xoá**.
- Thẻ **TOKEN ĐÃ DÙNG** hiện số token của cuộc trò chuyện đang mở.
- **⚙ Cài đặt**: mở cửa sổ nhập Base URL, API Key, model, mức suy luận, giới hạn token và quản lý MCP (`Ctrl+,`).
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
- Ô **Tự chạy lệnh**: nếu bật, Dyllo Agent tự chạy lệnh shell thường mà không hỏi. Lệnh **rủi ro** (xoá đệ quy, sửa registry, đổi quyền, `git reset --hard`, `git push --force`, đăng gói, tải và chạy script từ mạng…) và lệnh **chạm đường dẫn ngoài thư mục dự án** luôn hiện hộp thoại **Dyllo Agent hỏi** kèm lý do, kể cả khi đã bật Tự chạy lệnh. Lệnh **nguy hiểm** (định dạng ổ đĩa, tắt máy, xoá toàn bộ ổ C, `reg delete HKLM`, fork bomb…) luôn bị chặn và agent được báo lý do.
- **Nhiều chat chạy song song**: mỗi cuộc trò chuyện có trạng thái chạy riêng. Bạn có thể chuyển sang chat khác hoặc tạo chat mới trong lúc chat cũ đang chạy. Chat đang chạy có chấm xanh và nút dừng nhỏ trong thanh bên; nút gửi đổi thành nút dừng cho chat đang mở. Khi một chat chạy nền xong, app hiện toast và thông báo Windows. Hộp thoại xác nhận / câu hỏi ghi rõ đến từ cuộc trò chuyện nào; nhiều yêu cầu được xếp hàng lần lượt.
- Khi Dyllo Agent làm việc, nút gửi thành nút **■** để dừng giữa chừng.
- Mỗi bước công cụ hiện thành thẻ (Xem thư mục, Đọc tệp, Ghi tệp, Sửa tệp, Chạy lệnh). Bấm để xem tham số và kết quả.
- Thẻ **Suy nghĩ của Dyllo Agent** hiện phần suy nghĩ của model (thu gọn sẵn). Bấm để mở.
- Câu trả lời hiện chữ markdown, bảng, khối mã tô màu và nút **Sao chép**.
- Cuối câu trả lời có thời gian chạy và nút **Xem thay đổi →**.
- Màn hình chào có ô giới thiệu và 6 gợi ý việc mẫu. Bấm để gửi ngay.

**Bảng bên phải**

- Tab **TỆP**: cây tệp của thư mục làm việc. Bấm mũi tên để mở thư mục con, bấm tên tệp để xem trước nội dung. Có nút **↻** để tải lại và nút **✕** để đóng bảng.
- Tab **THAY ĐỔI**: danh sách tệp Dyllo Agent đã ghi hoặc sửa trong cuộc trò chuyện, kèm số dòng thêm (+), bớt (−). Bấm vào tệp để xem nội dung hiện tại.
- Tab **WEB**: nhập địa chỉ trang web đang chạy rồi bấm **Mở** để xem trực tiếp trong bảng; agent gọi `browser_preview` thì tab này tự mở theo trang.
- Màn xem trước có nút **‹** để quay lại và nút **Sao chép** nội dung tệp. Ảnh `.jpg/.png/.gif/.webp` hiện trực tiếp trong khung xem trước.

**Lịch sử trò chuyện**

App lưu lịch sử trong `%APPDATA%\Dyllo Agent\chats.json`. Lịch sử dùng chung giữa app và giao diện web. Xoá một cuộc trò chuyện bằng chuột phải trong thanh bên.

**Web, điện thoại và chạy nền**

- App tự chạy máy chủ web nội bộ ở cổng `4870` (cấu hình `web_port`). Mở **Cài đặt → MÁY CHỦ WEB & ĐIỆN THOẠI** để xem liên kết trên máy, liên kết cùng Wi-Fi cho điện thoại và mã truy cập.
- Bấm **Bật truy cập từ xa (miễn phí)** để tạo liên kết công khai qua SSH (serveo.net, dự phòng localhost.run). App dùng `ssh.exe` có sẵn trong Windows 10/11. Chỉ cần token của bạn ở meoai.top; không cần thẻ. Liên kết có dạng `https://…/t/<mã>`: mở là vào ngay, không phải nhập mã. Điện thoại tự nhớ mã cho lần sau. Khi tắt app hẳn, liên kết tắt theo. App nhớ trạng thái đang bật trong `config.json` (`tunnel_on`): mở lại app hoặc cài bản mới thì tự bật lại truy cập từ xa, giữ nguyên liên kết cố định. Bấm tắt trong Cài đặt thì app mới thôi tự bật. App tự bật lại liên kết khi Serveo hết hạn (khoảng 10 phút chưa đăng ký khóa, khoảng 30 phút có khóa): cùng tên cố định nếu có khóa. Nếu Serveo từ chối hoặc phải đổi liên kết, app báo bằng thông báo Windows và dòng lỗi trong Cài đặt, rồi tự thử lại. Bấm **Đăng ký Serveo (nhanh, tên cố định)** để có tên cố định: đăng nhập Google/GitHub một lần để thêm khóa tự tạo, rồi tắt và bật lại truy cập từ xa. Serveo miễn phí có trang cảnh báo của Serveo, bấm “Continue to Site” là vào. Bật **Tự chạy cùng Windows** trong Cài đặt (mục TỰ CHẠY & CẬP NHẬT) để app tự chạy ẩn ở khay khi mở máy. Cũng trong mục đó, app tự kiểm tra bản mới trên GitHub và báo khi có bản mới; bấm **Tải và cài bản mới** để app tải, cài rồi tự mở lại.
- Giao diện web có thêm hộp thoại hỏi đáp của `ask_user` (nhập số thứ tự hoặc câu trả lời).
- Đóng cửa sổ app: app thu xuống khay hệ thống, agent và máy chủ web vẫn chạy. Bấm đúp biểu tượng khay để mở lại. Chọn **Thoát hẳn** trong menu chuột phải của biểu tượng khay để tắt hẳn.
- Giao diện web có đủ: danh sách dự án, chat, gửi tin, dừng, duyệt lệnh, đổi model `auto`.

**Kỹ năng, MCP, agent con, bộ định tuyến model**

- **Kỹ năng**: quản lý ngay trong **Cài đặt → KỸ NĂNG (SKILLS)**: thêm, sửa, bật/tắt, xoá cho **Mọi dự án** (`%APPDATA%\Dyllo Agent\skills\`) hoặc **Chỉ dự án này** (`<dự án>\.dyllo\skills\`). Vẫn có thể sửa tệp `.md` trực tiếp: phần đầu giữa hai dòng `---` có `name:`, `description:` và `enabled: false` (tuỳ chọn, để tắt), sau đó là hướng dẫn. Chỉ kỹ năng đang bật được đưa cho agent; agent gọi `use_skill` khi việc khớp mô tả.
- **Luật tự động**: quản lý ngay trong **Cài đặt → LUẬT TỰ ĐỘNG (RULES)**: thêm, sửa, bật/tắt, xoá luật cho mọi dự án hoặc riêng dự án; mục **THỬ LUẬT** cho nhập tên công cụ và tham số JSON để xem luật có khớp không và sẽ làm gì, không cần chạy agent. Tệp luật có thêm trường `enabled` (hoặc `disabled`). Lệnh `run` của luật vẫn bị chặn nếu nguy hiểm và hỏi lại nếu rủi ro/ra ngoài dự án.
- **MCP**: quản lý trong **Cài đặt → MCP** (bật/tắt, sửa, xoá, mẫu nhanh) hoặc sửa trực tiếp `%APPDATA%\Dyllo Agent\mcp.json`, mục `servers` gồm `command`, `args`, `env`, `disabled` (tuỳ chọn). Công cụ MCP hiện với agent dưới tên `mcp__<server>__<tool>`.
- **Agent con**: agent gọi `spawn_subagent(task, role)` với vai trò `general` (mọi công cụ), `researcher` (chỉ nghiên cứu web, không sửa tệp/chạy lệnh), `tester` (đọc và chạy kiểm tra, không sửa tệp), `reader` (chỉ đọc tệp dự án). Tối đa 4 agent con chạy song song trong một cuộc trò chuyện. Mỗi agent con hiện thẻ tiến độ trong chat (vai trò, việc đang làm, nút dừng riêng); dừng cuộc trò chuyện sẽ dừng tất cả agent con của nó.
- **Bộ định tuyến**: chọn model **Tự động (router)** trong bảng model hoặc nhập `auto` trong Cài đặt. Agent tự chọn model rẻ/nhanh cho việc thường, model mạnh cho việc khó, model nhìn ảnh khi có ảnh, và tự thử model khác khi lỗi.

## Cấu hình và bảo mật

- Cấu hình nằm ở `%APPDATA%\Dyllo Agent\config.json` trên máy bạn. Key không bị đưa lên GitHub.
- Có thể cấu hình bằng biến môi trường thay vì tệp: `DYLLO_API_KEY`, `DYLLO_BASE_URL`, `DYLLO_MODEL`.
- Dyllo Agent chỉ đọc và ghi tệp bên trong thư mục làm việc. Đường dẫn ra ngoài sẽ bị từ chối.
- Lệnh shell thường hỏi trước, trừ khi bạn bật **Tự chạy lệnh**. Lệnh rủi ro hoặc chạm đường dẫn ngoài dự án luôn hỏi lại kèm lý do; lệnh nguy hiểm luôn bị chặn.
- API Key được mã hoá khi lưu bằng Windows DPAPI (`dpapi:` + dữ liệu mã hoá trong `config.json`), chỉ tài khoản Windows hiện tại giải mã được. Key cũ dạng chữ thường tự được mã hoá lại khi app khởi động. App không in key ra chat hay nhật ký.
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
- App dùng thêm dịch vụ ảnh miễn phí Pollinations khi tạo ảnh (chỉ gửi câu lệnh mô tả ảnh tới `image.pollinations.ai`)
- `app/src-tauri/target/release/bundle/nsis/Dyllo Agent_1.25.0_x64-setup.exe`: bộ cài setup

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
