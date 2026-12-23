# S3: chặn mạng theo ứng dụng mà không cần driver

Code thử nghiệm, sẽ bỏ. Dùng Windows Filtering Platform từ user-mode: chặn mọi kết nối ra, trừ loopback, app trong danh sách, và DNS/DHCP của Windows. Chương trình từ chối đổi mạng nếu không chạy trong máy ảo.

## Cách thử (chỉ trong máy ảo, PowerShell quyền admin)

Tạm thời, tự mất khi nhấn Enter hoặc khi chương trình bị tắt:

    .\s3-app-firewall.exe run "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"

Lâu dài, còn hiệu lực sau khi khởi động lại, kể cả lúc Windows chưa chạy xong:

    .\s3-app-firewall.exe install "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
    .\s3-app-firewall.exe remove

Tự động kiểm tra phần lớn bảng dưới: chạy `.\check.ps1`, khởi động lại, rồi chạy `.\check.ps1 -AfterRestart`.

## Cần kiểm tra

| # | Thao tác | Kết quả đúng |
|---|---|---|
| 1 | `curl.exe -m 5 http://example.com` trước khi bật | Thành công |
| 2 | Lệnh đó sau khi bật | Bị chặn |
| 3 | Edge mở `http://example.com` | Thành công |
| 4 | Chép `curl.exe` thành `msedge.exe` ở thư mục khác rồi chạy | Bị chặn, vì so theo đường dẫn đầy đủ |
| 5 | `ping`, `Test-NetConnection -Port 443`, `\\máy-khác\share` | Bị chặn |
| 6 | `install`, khởi động lại, chạy lại bước 2 ngay khi đăng nhập | Bị chặn |
| 7 | PowerShell quyền thường chạy `remove` | Bị từ chối |
| 8 | `remove` bằng quyền admin, chạy lại bước 1 | Thành công |

## Giới hạn đã biết

- So theo đường dẫn, không theo chữ ký. Chỉ an toàn khi app nằm ở thư mục mà người dùng không ghi được.
- `svchost.exe` chỉ được mở DNS và DHCP, nên Windows Update và nhiều dịch vụ khác sẽ không chạy. Bản thật phải mở theo từng service, và vẫn khóa BITS vì app khác có thể nhờ BITS gửi file hộ.
- App được phép vẫn gửi được mọi thứ. Kênh trình duyệt do S1 lo.

## Kết quả

**Trả lời: được.** Máy ảo Windows 10 Enterprise LTSC 2021 (19044), không vào domain, ngày 2026-12-23.

- `check.ps1`: 8/8 đạt.
- Sau khi khởi động lại (kiểm tra 17 giây sau khi máy lên): vẫn chặn. Gỡ xong thì mạng trở lại bình thường.

Chưa thử: khoảng thời gian trước khi Windows chạy xong (bộ lọc lúc khởi động có được cài nhưng không kiểm tra riêng), VPN, Windows 11.
