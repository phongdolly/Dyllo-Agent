# Dyllo

Dyllo là một AI agent chạy ngay trên máy tính của bạn. Nó dùng API Key từ meoai.top (hoặc bất kỳ API nào tương thích chuẩn OpenAI).

Dyllo có thể:

- Xem danh sách thư mục, đọc tệp
- Tạo tệp mới, ghi đè tệp
- Sửa một đoạn nhỏ trong tệp
- Chạy lệnh shell (mặc định sẽ hỏi bạn trước)

Dyllo chỉ dùng thư viện chuẩn của Python, không cần cài thêm gói nào.

## Yêu cầu

- Python 3.10 trở lên (máy Windows đã cài Python 3.12 thì dùng được ngay)

## Cài đặt

1. Tải thư mục này về máy.
2. Mở terminal trong thư mục Dyllo.
3. Chạy:

```bat
python dyllo.py setup
```

Bạn sẽ nhập:

- **API Key**: lấy trong mục API Keys của dashboard meoai.top. Key hiện trên màn hình khi dán, nên hãy nhìn màn hình khi nhập.
- **Base URL**: mặc định `https://meoai.top/api/v1`. Nếu dashboard ghi địa chỉ khác thì nhập theo đó.
- **Model**: chọn một model trong danh sách Dyllo in ra. Nhập số thứ tự hoặc tên model.

Lệnh setup lưu key vào tệp `config.json`. Tệp này đã có trong `.gitignore`, nên không bị đưa lên GitHub. **Không sửa `.gitignore` để bỏ dòng này, và không chia sẻ `config.json`.**

Bạn cũng có thể cấu hình bằng biến môi trường thay vì `config.json`:

- `DYLLO_API_KEY`
- `DYLLO_BASE_URL`
- `DYLLO_MODEL`

## Dùng giao diện cửa sổ (app)

Nhấp đúp tệp `Dyllo-App.cmd` trong thư mục Dyllo. Một cửa sổ chat sẽ mở ra.

- Nhập việc cần làm vào ô dưới cùng rồi nhấn **Enter** (hoặc nút **Gửi**).
- **Thư mục...**: chọn thư mục Dyllo được phép đọc và ghi.
- **Model...**: nhập API Key, Base URL, model. Nhấn **Lưu** để lưu vào `config.json`.
- **Cuộc trò chuyện mới**: xoá lịch sử chat.
- Ô **Tự chạy lệnh**: nếu bật, Dyllo chạy lệnh shell mà không hỏi. Mặc định là hỏi trước.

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

- Dyllo chỉ đọc và ghi tệp bên trong thư mục làm việc. Đường dẫn ra ngoài sẽ bị từ chối.
- Lệnh shell luôn hỏi bạn trước rồi mới chạy. Chỉ dùng `-y` khi bạn tin tưởng nhiệm vụ.
- Agent có thể sửa hoặc ghi đè tệp. Nên commit hoặc sao lưu trước khi giao việc lớn.
- Dyllo không gửi gì đi đâu ngoài API của bạn. Key chỉ nằm trong `config.json` trên máy.

## Cấu trúc

```text
Dyllo/
├─ dyllo.py            chương trình chính (dòng lệnh)
├─ dyllo_app.py        giao diện cửa sổ (app)
├─ dyllo.cmd           chạy dòng lệnh nhanh cho Windows
├─ Dyllo-App.cmd       mở app cửa sổ
├─ config.example.json mẫu cấu hình
├─ config.json         cấu hình thật (tự tạo khi setup, đã bị git bỏ qua)
├─ .gitignore
└─ README.md
```

## Giấy phép

MIT. Xem tệp `LICENSE`.
