# Lộ trình

Mỗi giai đoạn dùng được độc lập, và có plan chi tiết riêng trước khi code. Chưa đạt tiêu chí thì chưa sang giai đoạn sau. Từ GĐ2, ngoài tiêu chí riêng, mọi giai đoạn phải qua **cả hai cổng**: LeakLab (bảo mật) và ngưỡng trải nghiệm ở phần Kiểm thử.

### GĐ0: Nền móng và thử rủi ro
1. `git init`, Cargo workspace, license, CI Windows + Linux, `docs/` với threat model và ma trận kênh.
2. Build chéo sang Windows từ Linux/WSL bằng target `x86_64-pc-windows-gnu`; bản MSVC và driver (WDK) build trên GitHub Actions. Thử nghiệm trong máy ảo Windows 10 21H2 và Windows 11 có snapshot (VMware hoặc Hyper-V). **Không bao giờ nạp driver trên máy thật.**
3. Bốn spike, code bỏ đi, mỗi cái trả lời một câu:

| Spike | Câu hỏi | Nếu thất bại | Kết quả (Windows 10) |
|---|---|---|---|
| S1 | Chrome, Edge, Firefox có chấp nhận agent tự viết chỉ bằng registry policy không? | Extension cài bằng policy + tắt hộp chọn file ngoài URL cho phép; Full chặn mở file | **Chỉ Firefox.** Chrome và Edge dùng bình thường, chặn site bằng dịch vụ DNS bên ngoài; extension chưa thử |
| S2 | Minifilter theo dấu được Word → 7-Zip → USB và Explorer copy trên Win10 không? | Thu hẹp: chặn ghi USB, chỉ cho qua `semidlp export` | **Được**, kể cả Explorer. Chưa thử Word và 7-Zip thật |
| S3 | WFP từ user-mode chặn mạng theo app ổn định, kể cả lúc khởi động? | Dùng Windows Firewall policy | **Được** |
| S4 | Tạm dừng hàng đợi in và đọc file spool được với máy in phổ biến? | Khóa theo allowlist máy in | **Được**, nếu siết quyền máy in. Chưa thử máy in thật |

**Xong khi:** có kết quả ghi lại cho cả 4 spike và ma trận CHANNELS.md được cập nhật theo đó. **Đã đạt trên Windows 10 ngày 2026-12-23.** Còn nợ: chạy lại trên Windows 11, và thử Edge trên máy vào domain/MDM.

### GĐ1: Lõi nhận diện + CLI → v0.1
`types`, `policy`, `extract`, `detect`, `scanner`, `cli`. Lệnh `semidlp scan <đường dẫn>` chạy trên cả Windows và Linux.
**Xong khi:** đạt precision/recall đã đặt trên bộ mẫu tổng hợp; fuzz mọi extractor không crash; zip bomb bị chặn.

### GĐ2: Agent Lite, USB và trình duyệt → v0.2
Service tách quyền, IPC, policy đã ký, log, tray, installer MSI; quét nền + cache, thông báo có lối đi đúng, một profile chung; kênh 1-6 và `semidlp export` kèm menu chuột phải. Việc đầu tiên: thử extension từ Web Store cho Chrome và Edge.
**Xong khi:** user thường trên VM sạch không đưa được file mẫu ra bằng các kênh này, trừ upload qua Chrome và Edge (chỗ hở đã biết của kênh 5); gỡ cài đặt trả lại nguyên cấu hình cũ.

### GĐ3: Server và quản lý tập trung → v0.3
Làm theo thứ tự, mỗi bước chạy được từ đầu đến cuối:
1. `semidlp-protocol`, đăng ký máy, mTLS, tín hiệu sống, danh sách máy trên console.
2. Profile: soạn và giao theo máy hoặc nhóm máy, agent tự đồng bộ, ký ngoài server, phát hành từng đợt, báo đã áp dụng.
3. Nhận sự kiện, màn hình sự cố, cảnh báo email/webhook, xuất SIEM (syslog/JSON).
4. SSO, vai trò, hai người duyệt, nhật ký quản trị.
5. Ngoại lệ online/offline, lệnh từ xa, cập nhật agent từng đợt và tự lùi version khi lỗi.

Công nghệ: Axum + PostgreSQL, console TypeScript.
**Xong khi:** đổi policy trên console thì máy đang online áp dụng trong 60 giây; rút mạng rồi cắm lại không mất hay trùng sự kiện; tắt agent trên máy admin thì có cảnh báo trong thời gian cấu hình; policy sửa trái phép ngay trên server bị agent từ chối; 1.000 agent giả lập chạy ổn định.

### GĐ4: Mạng, in, clipboard, màn hình → v0.4
Kênh 9-21 ở mức Lite, mẫu App Control, kiểm tra BitLocker/Secure Boot/Safe Mode.
**Xong khi:** mọi ô mức Lite có test đạt, trừ kênh 8 và phần nâng cao của kênh 15 (GĐ6).

### GĐ5: Driver, chế độ Full → v0.5 (lab)
Theo thứ tự: minifilter chỉ ghi log → nhãn trên file → theo dấu tiến trình → chặn → WFP callout → tự bảo vệ. Xin Microsoft cấp altitude chính thức cho minifilter.
**Xong khi:** quy tắc 1-6 trong ARCHITECTURE.md đều có test; Driver Verifier và stress test dài không lỗi; agent chết giữa chừng không treo máy.

### GĐ6: Nâng cao → v1.0
Add-in Outlook, proxy cho git, OCR, fingerprint, EDM, watermark, detector WASM, quét dữ liệu tồn trên ổ đĩa, nối trạng thái máy vào VPN/file server.

### GĐ7: Linux
Dùng lại toàn bộ lõi, chỉ viết `platform/linux`: fanotify permission event, eBPF LSM + cgroup cho theo dấu và mạng, USBGuard, CUPS, portal Wayland. Không cần kernel module nên không vướng việc ký driver Windows. Root vẫn vượt được, giống admin.

### Song song: phát hành driver
Khi có pháp nhân tài trợ: chứng chỉ EV → Hardware Dev Center → HLK → WHCP. Trước đó ghi rõ trong README rằng Full là bản lab hoặc tự ký. Binary Lite cần chứng chỉ ký code thường; sẽ hỏi các chương trình ký miễn phí cho open source.

## Kiểm thử

- **LeakLab** (`tests/leaklab/`): mỗi dòng trong CHANNELS.md có ít nhất một kịch bản tự động chạy trong VM, dùng file mẫu giả và server nhận nội bộ. Test đạt khi **server nhận hoặc USB không có dữ liệu mẫu**, không chỉ khi agent báo đã chặn. Kênh Q và phần còn hở được liệt kê là giới hạn đã biết.
- **Kịch bản né tránh bắt buộc:** đổi đuôi, zip có mật khẩu, base64, cắt nhỏ, ADS, hardlink, memory map, mở USB trước rồi mới đọc MẬT, tiến trình con, proxy loopback, app portable, WSL, kill agent, rollback policy, Safe Mode.
- **Unit/property test** cho policy và detector; **cargo-fuzz** cho extractor, giao thức IPC và thông điệp từ driver.
- **Server:** test tích hợp với PostgreSQL thật; agent giả lập để đo tải; kịch bản mất mạng, chứng chỉ hết hạn/bị thu hồi, token dùng lại, máy nhân bản, lệnh phát lại, một máy giả danh máy khác, sai vai trò; agent cũ chạy với server mới.
- **Driver:** Static Driver Verifier/CodeQL, Driver Verifier, stress I/O, chạy cùng Microsoft Defender.
- **Báo nhầm:** kịch bản làm việc bình thường (Office, build code, họp online) không được bị chặn sai.
- **Tấn công chính SemiDLP:** symlink/junction, giả mạo IPC, thông điệp driver sai định dạng, tiến trình mạng bị chiếm, thay file cập nhật, spam lượt chặn để tắt bảo vệ.
- **Ngưỡng trải nghiệm** (mục tiêu ban đầu, chỉnh sau khi đo ở GĐ0-GĐ2; ngưỡng bảo mật thì không được nới để đạt):

| Chỉ số | Ngưỡng |
|---|---|
| Mở file nội bộ đã có kết quả, Full | thêm dưới 1 ms (p95) |
| Upload/copy file đã quét sẵn | thêm dưới 100 ms (p95) |
| Quét mới file 10 MB, không OCR | dưới 300 ms (p95); quá 1 giây thì hiện tiến độ |
| Nhả bản in tài liệu thường | dưới 2 giây (p95) |
| CPU nền / RAM của agent | dưới 3% / dưới 200 MB lúc rảnh |
| Build code ở Full | chậm thêm không quá 10% |
| Chặn nhầm | không quá 1 lần/người/tháng sau giai đoạn chạy thử |

