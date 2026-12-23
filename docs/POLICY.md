# Định dạng rule

> Trạng thái: **bản thiết kế**. Bộ đánh giá rule được viết ở GĐ1; tên trường còn có thể thay đổi.

Rule là **dữ liệu, không phải code**. Có ba lớp:

| Lớp | Trả lời câu hỏi | Dạng |
|---|---|---|
| Nhận diện | Đây là loại dữ liệu gì, nhạy cảm mức nào? | Rule khai báo, gọi được các bộ kiểm tra viết sẵn (Luhn, mã số thuế, CCCD) |
| Quyết định | Dữ liệu mức này đi qua kênh này thì làm gì? | Rule khai báo |
| Mở rộng | Trường hợp hai lớp trên không diễn tả được | Module WASM, chỉ trả về nhãn, không quyết định chặn |

## Lớp nhận diện

```toml
[[detector]]
id         = "vn-cccd"
category   = "pii"
pattern    = '\b\d{12}\b'
validator  = "vn_cccd"                       # mã tỉnh, giới tính/thế kỷ, năm sinh
context    = ["cccd", "căn cước", "số định danh"]
context_within = 60                          # số ký tự tính từ chỗ khớp

[[detector.level]]
min_matches = 1
level       = "internal"

[[detector.level]]
min_matches = 10                             # danh sách nhiều người
level       = "confidential"
```

- Biểu thức chính quy dùng engine chạy trong thời gian tuyến tính, nên một file cố tình làm khó không thể treo máy quét.
- Từ khóa được so sau khi chuẩn hóa Unicode và bỏ dấu.

## Lớp quyết định

```toml
profile = "ke-toan"
version = 12                                 # chỉ được tăng

[[rule]]
id       = "mat-khong-ra-usb"
level    = "confidential"                    # từ mức này trở lên
channels = ["removable"]
action   = "block"
message  = "Dùng 'Xuất ra USB mã hóa' trong menu chuột phải."

[[rule]]
id       = "ma-nguon-chi-len-git-cong-ty"
category = ["source"]
channels = ["browser_upload", "git"]
except_destinations = ["git.example.com"]
action   = "block"

[[exception]]
id       = "ke-toan-gui-kiem-toan"
rule     = "mat-khong-ra-usb"                # phải chỉ đích danh rule được nới
expires  = 2027-01-31T17:00:00+07:00         # bắt buộc
action   = "warn"
reason   = "Nộp hồ sơ kiểm toán năm 2026"
```

### Cách đánh giá

1. Lấy mọi rule khớp với nhãn, kênh, đích và app.
2. Áp dụng ngoại lệ còn hạn cho **đúng rule được chỉ tên**; rule khác không bị ảnh hưởng.
3. Chọn hành động **chặt nhất**: `block` > `override` > `warn` > `log` > `allow`. Thứ tự rule trong file không có ý nghĩa.
4. Không rule nào khớp: `confidential` trở lên thì `block`, còn lại thì `log`.

Hai giới hạn nằm trong code, policy không đổi được:
- `secret` không nhận hành động `override`.
- Dữ liệu chưa quét hoặc không đọc được bị coi ít nhất là `confidential` tại cửa ra.

### Profile

Mỗi file policy là một profile. Rule không ghi nhóm hay vai trò: server chọn máy nào nhận profile nào, agent chỉ thi hành profile được giao. Muốn nới cho riêng phòng kế toán thì đặt ngoại lệ trong profile của phòng đó. Trước GĐ3 chỉ có một profile chung.

### Phát hành

Người soạn viết TOML hoặc dùng form trên console. Khi phát hành, policy được kiểm tra và đóng gói thành một dạng chuẩn duy nhất rồi ký Ed25519. Agent từ chối cả gói nếu chữ ký sai, version không tăng, có trường lạ hoặc rule không hợp lệ, và tiếp tục dùng gói cũ.

## Những dạng không dùng

- **Script (Lua, Python, PowerShell):** ai sửa được policy sẽ chạy được code quyền cao trên mọi máy.
- **OPA/Rego, Cedar:** mạnh, nhưng khó sửa bằng form và quá phức tạp cho dạng quyết định này.
- **AI tự quyết định chặn:** khó giải thích, khó kiểm thử lại. Có thể dùng để gợi ý nhãn cho người duyệt.
