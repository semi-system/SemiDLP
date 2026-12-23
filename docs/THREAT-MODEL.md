# Threat model

Cập nhật ở mỗi giai đoạn. Mã nguồn công khai, nên luôn giả định kẻ tấn công đã đọc hết code và tài liệu này.

## Tài sản cần bảo vệ

1. Dữ liệu nhạy cảm trên máy trạm.
2. Quyền SYSTEM/kernel của agent và driver.
3. Khóa ký policy, khóa ký bản cập nhật, CA cấp chứng chỉ cho agent.
4. Log sự kiện: tính toàn vẹn và quyền riêng tư của nhân viên.

## Đối tượng

| Đối tượng | Khả năng | Mục tiêu bảo vệ |
|---|---|---|
| A1. Người dùng sơ ý | Gửi nhầm file, dán nhầm vào web | Ngăn được |
| A2. Người dùng thường cố ý | Đổi tên, nén có mật khẩu, app portable, tìm kênh lạ | Ngăn ở các kênh X và K trong CHANNELS.md |
| A3. Người dùng có quyền admin, cố ý | Dừng service, gỡ driver, ghi raw disk, sửa registry | **Không ngăn được chắc chắn.** Làm khó, phát hiện, báo về server |
| A4. Malware chạy quyền user | Như A2, thêm tấn công IPC và scanner để leo quyền | Không được dùng SemiDLP để leo quyền |
| A5. File độc hại | Khai thác lỗi khi đọc docx, pdf, zip | Giam trong scanner không có mạng, quyền tối thiểu |
| A6. Kẻ tấn công trên mạng | Nghe lén, giả server, phát lại lệnh | Ngăn được bằng mTLS, chữ ký, hạn dùng |
| A7. Server bị chiếm | Phát policy hoặc lệnh giả cho mọi máy | Không tắt được bảo vệ nếu khóa ký nằm ngoài server |
| A8. Người có vật lý | Boot USB, tháo ổ, Safe Mode, chụp bằng điện thoại | BitLocker + Secure Boot; chụp ảnh thì chỉ truy vết |

## Ranh giới tin cậy

| Ranh giới | Bên không tin | Kiểm soát |
|---|---|---|
| App, tray → agent | Phía user | Xác thực phía gọi, giới hạn kích thước, mở file bằng quyền của người dùng |
| File → scanner | Nội dung file | AppContainer, giới hạn RAM/CPU/thời gian/độ sâu nén |
| Scanner → agent | Scanner, vì có thể đã bị khai thác | Kết quả theo schema chặt; lỗi hoặc quá giờ thì giữ trạng thái chưa rõ |
| Tiến trình mạng → agent | Tiến trình mạng | Service lõi tự kiểm chữ ký |
| Server → agent | Server | Policy và lệnh nới lỏng ký bằng khóa ngoài server; version chỉ tăng |
| Agent → driver | Mọi tiến trình khác | ACL trên cổng giao tiếp, kiểm tra mọi độ dài |

**Hệ quả cần nhớ:** scanner bị khai thác có thể khai một file nhạy cảm là sạch. Vì vậy nhãn từ vị trí và từ theo dấu không bao giờ bị kết quả quét tự ý hạ, trừ trường hợp app soạn thảo tin cậy mô tả trong ARCHITECTURE.md.

## Ngoài phạm vi

- Kẻ tấn công đã có quyền kernel, firmware hoặc hypervisor.
- Chụp màn hình bằng thiết bị khác, chép tay, nói miệng.
- Dữ liệu trên máy không cài agent.
