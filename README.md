# Dyllo Agent

Dyllo Agent là một AI agent chạy ngay trên máy tính của bạn. Nó dùng API Key từ meoai.top (hoặc bất kỳ API nào tương thích chuẩn OpenAI).

Dyllo Agent có thể:

- Xem danh sách thư mục, đọc tệp
- Tạo tệp mới, ghi đè tệp
- Sửa một đoạn nhỏ trong tệp
- Chạy lệnh shell (mặc định sẽ hỏi bạn trước)

Dyllo Agent chỉ dùng thư viện chuẩn của Python, không cần cài thêm gói nào.

## Yêu cầu

- Python 3.10 trở lên (máy Windows đã cài Python 3.12 thì dùng được ngay)

## Cài đặt

1. Tải thư mục này về máy.
2. Mở terminal trong thư mục Dyllo-Agent.
3. Chạy:

```bat
python dyllo.py setup
```

Bạn sẽ nhập:

- **API Key**: lấy trong mục API Keys của dashboard meoai.top. Key hiện trên màn hình khi dán, nên hãy nhìn màn hình khi nhập.
- **Base URL**: mặc định `https://meoai.top/api/v1`. Nếu dashboard ghi địa chỉ khác thì nhập theo đó.
- **Model**: chọn một model trong danh sách Dyllo Agent in ra. Nhập số thứ tự hoặc tên model.

Lệnh setup lưu key vào tệp `config.json`. Tệp này đã có trong `.gitignore`, nên không bị đưa lên GitHub. **Không sửa `.gitignore` để bỏ dòng này, và không chia sẻ `config.json`.**

Bạn cũng có thể cấu hình bằng biến môi trường thay vì `config.json`:

- `DYLLO_API_KEY`
- `DYLLO_BASE_URL`
- `DYLLO_MODEL`

## Dùng giao diện cửa sổ (app)

Nhấp đúp tệp `Dyllo-Agent.cmd` trong thư mục Dyllo-Agent, hoặc nhấp đúp biểu tượng **Dyllo Agent** trên Desktop. App có giao diện tối kiểu Freebuff: thanh bên, khung chat ở giữa và bảng tệp bên phải.

**Thanh bên**

- **＋ Cuộc trò chuyện mới**: mở cuộc trò chuyện trống (phím tắt `Ctrl+N`).
- **▸ Mở thư mục làm việc…**: chọn thư mục Dyllo Agent được phép đọc và ghi.
- **Tìm cuộc trò chuyện**: gõ để lọc danh sách bên dưới (phím tắt `Ctrl+F`).
- Danh sách cuộc trò chuyện nhóm theo thư mục. Bấm để mở lại. Bấm chuột phải để **Đổi tên** hoặc **Xoá**.
- **⚙ Cài đặt**: mở cửa sổ nhập Base URL, API Key, model.

**Thanh trên**

- Nút **☰**: ẩn hoặc hiện thanh bên (`Ctrl+B`).
- Nút tên thư mục: đổi thư mục làm việc.
- Tên cuộc trò chuyện đang mở.
- Nút **▤ Tệp**: ẩn hoặc hiện bảng bên phải (`Ctrl+Shift+E`). Nút **⚙** mở cài đặt (`Ctrl+,`).

**Khung chat**

- Nhập việc cần làm vào ô dưới cùng rồi nhấn **Enter**. `Shift+Enter` để xuống dòng.
- Trong ô nhập có nút chọn **model** nhanh (bấm để đổi model) và ô **Tự chạy lệnh**. Nếu bật ô này, Dyllo Agent chạy lệnh shell mà không hỏi. Mặc định là hỏi trước.
- Khi Dyllo Agent làm việc, nút gửi thành nút **■** để dừng giữa chừng.
- Mỗi bước công cụ hiện thành thẻ có biểu tượng (Xem thư mục, Đọc tệp, Ghi tệp, Sửa tệp, Chạy lệnh). Bấm vào thẻ để xem tham số và kết quả.
- Thẻ **Suy nghĩ của Dyllo Agent** hiện phần suy nghĩ của model (thu gọn sẵn). Bấm để mở.
- Câu trả lời có tên **Dyllo Agent**, chữ markdown, khối mã tô màu và nút **Sao chép**.
- Cuối câu trả lời có thời gian chạy và nút **Xem thay đổi →** mở bảng thay đổi bên phải.
- Màn hình chào có ô giới thiệu và 6 gợi ý việc mẫu. Bấm để gửi ngay.

**Bảng bên phải**

- Tab **TỆP**: cây tệp của thư mục làm việc. Bấm mũi tên để mở thư mục con, bấm tên tệp để xem trước nội dung. Có nút **↻** để tải lại và nút **✕** để đóng bảng.
- Tab **THAY ĐỔI**: danh sách tệp Dyllo Agent đã ghi hoặc sửa trong cuộc trò chuyện, kèm số dòng thêm (+), bớt (−). Bấm vào tệp để xem nội dung hiện tại.
- Màn xem trước có nút **‹ Quay lại** và **Sao chép** nội dung tệp.

**Lịch sử trò chuyện**

App tự lưu mỗi cuộc trò chuyện vào thư mục `chats/` (tệp JSON). Thư mục này đã có trong `.gitignore`, nên không bị đưa lên GitHub. Lịch sử vẫn còn khi mở lại app. Xoá một cuộc trò chuyện bằng chuột phải trong thanh bên, hoặc xoá tệp trong `chats/`.

**Cài đặt**

- **Base URL**: mặc định `https://meoai.top/api/v1`.
- **API Key**: nút **Hiện/Ẩn** để xem hoặc che key.
- **Model**: chọn trong danh sách, hoặc bấm **Lấy danh sách model** để tải lại.
- Bấm **Lưu** để ghi vào `config.json`.

## Cách dùng dòng lệnh

Chạy một nhiệm vụ rồi thoát:

```bat
python dyllo.py "tạo tệp hello.py in ra hello"
```

Chế độ trò chuyện (giữ ngữ cảnh cho nhiều câu hỏi):

```bat
python dyllo.py
```

Một số tùy chọn:

| Lệnh | Ý nghĩa |
| --- | --- |
| `python dyllo.py setup` | Nhập API Key, Base URL, model |
| `python dyllo.py models` | Xem danh sách model của tài khoản |
| `-C duong_dan` | Đặt thư mục làm việc (mặc định là thư mục hiện tại) |
| `-y` | Không hỏi trước khi chạy lệnh shell |
| `-m ten_model` | Đổi model cho lần chạy này |
| `--max-steps N` | Số bước tối đa cho một nhiệm vụ (mặc định 40) |
| `--show-reasoning` | In phần suy nghĩ của model nếu có |

Trong chế độ trò chuyện có các lệnh:

- `/help`: xem trợ giúp
- `/clear`: xoá lịch sử trò chuyện
- `/model [tên]`: xem hoặc đổi model
- `/yes`: bật/tắt tự chạy lệnh shell không hỏi
- `/exit`: thoát

Trên Windows, bạn có thể dùng `dyllo.cmd` thay cho `python dyllo.py`, ví dụ:

```bat
dyllo "liệt kê các tệp trong thư mục này"
```

## Lưu ý an toàn

- Dyllo Agent chỉ đọc và ghi tệp bên trong thư mục làm việc. Đường dẫn ra ngoài sẽ bị từ chối.
- Lệnh shell luôn hỏi bạn trước rồi mới chạy. Chỉ dùng `-y` khi bạn tin tưởng nhiệm vụ.
- Agent có thể sửa hoặc ghi đè tệp. Nên commit hoặc sao lưu trước khi giao việc lớn.
- Dyllo Agent không gửi gì đi đâu ngoài API của bạn. Key chỉ nằm trong `config.json` trên máy.

## Cấu trúc

```text
Dyllo-Agent/
├─ dyllo.py            lõi agent và dòng lệnh
├─ dyllo_app.py        điểm mở app cửa sổ
├─ dyllo_gui.py        giao diện chính (thanh bên, chat, cài đặt)
├─ dyllo_theme.py      màu sắc, phông chữ, hàm dùng chung
├─ dyllo_widgets.py    vùng cuộn, nút bo góc, hiển thị markdown
├─ dyllo_cards.py      thẻ công cụ, thẻ suy nghĩ, hộp thoại
├─ dyllo_panel.py      bảng bên phải: cây tệp, thay đổi, xem trước tệp
├─ dyllo.cmd           chạy dòng lệnh nhanh cho Windows
├─ Dyllo-Agent.cmd     mở app cửa sổ
├─ chats/              lịch sử trò chuyện (tự tạo, đã bị git bỏ qua)
├─ config.example.json mẫu cấu hình
├─ config.json         cấu hình thật (tự tạo khi setup, đã bị git bỏ qua)
├─ .gitignore
└─ README.md
```

## Giấy phép

MIT. Xem tệp `LICENSE`.
