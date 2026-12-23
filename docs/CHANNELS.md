# Ma trận kênh rò rỉ

> Trạng thái: **thiết kế**, đã cập nhật theo kết quả spike S1-S4 ngày 2026-12-23 (xem `spikes/`). Chưa kênh nào được triển khai.

**X** = chặn theo nội dung/nhãn · **K** = khóa cả kênh, chỉ mở theo allowlist · **P** = phát hiện hoặc giảm thiểu · **Q** = cần quy trình

| # | Kênh | Lite | Full | Cách làm và phần còn hở |
|---|---|---|---|---|
| 1 | USB, ổ ngoài, thẻ nhớ | K | X | Lite: khóa ghi bằng policy Windows, xuất file qua công cụ `semidlp export` có quét. Full: minifilter, đã thử được với cả Explorer (S2) |
| 2 | Điện thoại (MTP/PTP) | K | K | Không đi qua file system nên luôn khóa bằng policy WPD |
| 3 | Bluetooth, Nearby Share, Phone Link | K | K | Policy + chặn app |
| 4 | CD/DVD, thiết bị USB lạ (HID, card mạng) | K | K | Device Installation Restrictions theo loại thiết bị |
| 5 | Upload web, kéo thả, dán vào web | X (Firefox), P (Chrome, Edge) | X | Firefox: Content Analysis connector, đã chạy được ở S1. **Chrome chỉ nhận connector từ cloud của Google; Edge bỏ qua connector trên máy không được quản lý** (chưa thử máy vào domain/MDM). Ở Lite, Chrome và Edge dùng bình thường; site rủi ro do dịch vụ DNS bên ngoài chặn theo tên miền, agent không tích hợp DNS. **Còn hở:** dữ liệu MẬT vẫn lên được site chưa bị chặn. Full: trình duyệt không có connector thì không mở được file MẬT |
| 6 | Trình duyệt khác, portable, ẩn danh, extension | K | K | App Control + chặn mạng theo app; policy trình duyệt khóa extension |
| 7 | Tài khoản cá nhân trên SaaS được phép | P | P | Luật theo URL, tenant restriction nếu dịch vụ hỗ trợ |
| 8 | Email desktop | K | X | Add-in Outlook kiểm tra lúc gửi (GĐ6); trước đó cấm đính kèm MẬT. Nên thêm luật ở mail server |
| 9 | Zalo, Telegram, Teams, Slack | K | X | Lite: chặn cả app. Full: app không mở được file MẬT |
| 10 | OneDrive, Dropbox, Google Drive client | K | X | Chỉ cho tenant công ty; chặn ghi file MẬT vào thư mục sync cá nhân |
| 11 | curl, rclone, PowerShell, FTP, SSH/SCP | K | X | WFP mặc định chặn theo app. Full: cắt mạng của tiến trình mang nhãn |
| 12 | Proxy trên chính máy, tunnel, VPN cá nhân | K | X | Chỉ app trong allowlist ra được mạng; nhãn lan qua loopback |
| 13 | DNS/ICMP tunnel | P | P | Ép DNS công ty, chặn port 53 trực tiếp và ICMP, cảnh báo truy vấn bất thường |
| 14 | Share SMB, WebDAV, NAS | K | X | Allowlist server |
| 15 | git push, gist, npm publish | K | X | Allowlist host. Phân biệt repo công ty và cá nhân trên cùng github.com cần proxy riêng cho git (GĐ6) |
| 16 | Trợ lý AI trong IDE | K | K | Allowlist extension và endpoint |
| 17 | Máy in, in ra PDF | X | X | Hàng đợi in tạm dừng mặc định, agent xét bản in rồi mới nhả. Phải siết quyền máy in, vì mặc định người dùng thường tự nhả được hàng đợi (S4). Máy in lạ bị khóa, chặn người dùng thêm máy in mới |
| 18 | Clipboard giữa các app | P | X | Lite có thể chậm hơn thao tác dán. Tắt đồng bộ clipboard lên cloud |
| 19 | Chụp/quay màn hình, share màn hình | P | P | Hạn chế công cụ chụp, PrintScreen và app quay: Full chỉ khi dữ liệu MẬT đang mở, Lite theo profile. Watermark tên người dùng (GĐ6). Không chặn tuyệt đối được |
| 20 | RDP, AnyDesk, TeamViewer | K | K | Tắt chuyển hướng clipboard/ổ đĩa/máy in; chặn app điều khiển từ xa |
| 21 | WSL, máy ảo, Windows Sandbox, Docker | K | K | Tắt với user thường; dev được cấp riêng và VM bị coi là tiến trình mang nhãn |
| 22 | ADS, hardlink, đổi tên, reparse point, ghi qua memory map | P | X | Minifilter xử lý từng loại thao tác, có test riêng |
| 23 | Ghi thẳng ổ đĩa (raw disk) | K | K | Cần admin; nhóm admin có policy riêng |
| 24 | COM, shared memory giữa app | P | P | Không theo dấu trọn vẹn được; bù bằng allowlist app + chặn mạng mặc định |
| 25 | Tắt, gỡ, sửa agent | P | P | Service khôi phục, ACL; Full thêm bảo vệ tiến trình/registry. **Admin quyết tâm vẫn vượt được**, nên server báo động khi mất tín hiệu |
| 26 | Boot USB, tháo ổ cứng, Safe Mode | K | K | BitLocker, Secure Boot, khóa BIOS, chặn Safe Mode với non-admin; agent kiểm tra và báo cáo |
| 27 | Chụp bằng điện thoại, chép tay, nói | Q | Q | Watermark để truy vết, phân quyền tối thiểu, đào tạo |

**Người dùng có quyền admin:** áp policy chặt hơn. Khuyến nghị không cấp TỐI MẬT cho máy nhóm này, và chỉ mở share/VPN khi server xác nhận agent khỏe (server có API trạng thái máy từ GĐ3; nối vào VPN/file server ở GĐ6).

