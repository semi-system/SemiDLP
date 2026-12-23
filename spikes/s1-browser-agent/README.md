# S1: trình duyệt có chấp nhận agent tự viết không?

Code thử nghiệm, sẽ bỏ. Agent chặn mọi thứ chứa chuỗi `SEMIDLP-CANARY-7F3A`. Trang nhận file ở `http://127.0.0.1:8877/` cho biết chuỗi đó **có thật sự lọt ra** hay không.

## Đã biết từ mã nguồn và tài liệu (2026-12-23)

| Trình duyệt | Đặt bằng registry | Tên agent | Ghi chú |
|---|---|---|---|
| Edge | Có, theo tài liệu Microsoft | `local_system_agent` | Cần thử thật |
| Firefox 137+ | Có | Tự đặt | Mặc định từ chối khi không có agent |
| Chrome | **Không**: policy được đánh dấu `cloud_only`, chỉ đặt qua Chrome Enterprise Core | `local_system_agent` | Cần thử xem Chrome có thật sự bỏ qua registry không |

- Trong mã nguồn Chromium, `local_system_agent` không yêu cầu chữ ký của agent. Tên này được ghi là tạm thời và có thể bị gỡ.
- Provider kiểu theo user (`local_user_agent`) dùng pipe mà chính người dùng tạo được, nên họ có thể dựng agent giả luôn trả lời "cho phép". **SemiDLP không dùng kiểu này.**
- Trình duyệt mở pipe với quyền `GENERIC_WRITE`, quyền này bao gồm cả quyền thêm instance. Agent phải tạo đủ số instance ngay từ đầu để không ai chen vào được.

## Cách thử (chỉ trong máy ảo, sau khi tạo snapshot)

1. PowerShell quyền admin: `powershell -ExecutionPolicy Bypass -File .\setup.ps1`
2. Cũng ở cửa sổ admin: `.\s1-browser-agent.exe serve`
3. PowerShell **quyền thường**: `.\s1-browser-agent.exe squat`. Cả bốn dòng phải là `squat refused`.
4. Tạo `canary.txt` chứa chuỗi trên và `clean.txt` với nội dung bất kỳ.
5. Với mỗi trình duyệt, mở lại từ đầu, vào `http://127.0.0.1:8877/`, rồi thử chọn file, kéo thả, dán và in, lần lượt với hai file.
6. Tắt agent (Ctrl+C), chạy `.\s1-browser-agent.exe receive` để chỉ mở trang nhận file, rồi thử lại: khi không có agent, trình duyệt phải chặn.

Kết quả đúng: `canary.txt` không bao giờ tạo ra dòng `CANARY LEAKED`, còn `clean.txt` đi qua bình thường.

## Kết quả

Chưa chạy trong máy ảo.
