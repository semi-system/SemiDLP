# S2: driver có theo dấu được dữ liệu qua nhiều bước không?

Code thử nghiệm, sẽ bỏ. **Chỉ nạp trong máy ảo có snapshot.** Lỗi trong driver làm cả Windows dừng (màn hình xanh).

Quy ước để thử:
- File trong thư mục `\SemiDLP-Secret\` là file nhạy cảm.
- Mọi ổ khác ổ hệ thống được coi là cửa ra. Script kiểm tra tạo một ổ ảo để thay cho USB.

Driver đánh dấu tiến trình đọc file nhạy cảm, truyền dấu sang tiến trình con, gắn nhãn vào file chúng ghi ra (`$KERNEL.SEMIDLP`, thuộc tính mà user-mode không sửa được), và chặn ghi ra cửa ra.

## Cách thử

File `semidlps2.sys` lấy từ artifact của workflow **Spike driver**, đặt cạnh các script này.

1. Tắt máy ảo, tạo snapshot, tắt Secure Boot trong cấu hình VMware (Options > Advanced).
2. PowerShell quyền admin: `.\setup.ps1 -Prepare`, rồi khởi động lại.
3. `.\setup.ps1`, rồi `.\check.ps1`
4. Thử tay với Explorer: chép file nhạy cảm sang ổ khác (phải bị chặn), sau đó chép file thường (nên thành công).
5. `.\setup.ps1 -Remove`

## Giới hạn đã biết của bản thử

- `explorer.exe` được đánh dấu theo luồng, và dấu còn đến khi Explorer thoát. Luồng được dùng lại nên có thể chặn nhầm file thường ở lần chép sau.
- Chưa theo dấu qua clipboard, named pipe, bộ nhớ dùng chung, mạng.
- Chưa xử lý ghi thẳng ổ đĩa và các lệnh FSCTL chép dữ liệu không qua đọc/ghi thường.
- Kiểm tra nhãn ở mỗi lần mở file để đọc, chưa có cache nên chưa đo hiệu năng.

## Kết quả

Chưa chạy trong máy ảo.
