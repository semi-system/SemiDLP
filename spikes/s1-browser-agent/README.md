# S1: trình duyệt có chấp nhận agent tự viết không?

Code thử nghiệm, sẽ bỏ. Agent chặn mọi thứ chứa chuỗi `SEMIDLP-CANARY-7F3A`. Trang nhận file ở `http://127.0.0.1:8877/` cho biết chuỗi đó **có thật sự lọt ra** hay không.

## Đã biết từ mã nguồn và tài liệu (2026-12-23)

| Trình duyệt | Đặt bằng registry | Tên agent | Ghi chú |
|---|---|---|---|
| Edge | Theo tài liệu Microsoft là có, nhưng máy không được quản lý thì bị bỏ qua (xem Kết quả) | `local_system_agent` | |
| Firefox 137+ | Có | Tự đặt | Mặc định từ chối khi không có agent |
| Chrome | **Không**: policy được đánh dấu `cloud_only`, chỉ đặt qua Chrome Enterprise Core | `local_system_agent` | Đã thử, đúng là bỏ qua registry |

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

**Trả lời: chỉ Firefox.** Máy ảo Windows 10 Enterprise LTSC 2021 (19044), không vào domain, ngày 2026-12-23.

| Thao tác | Firefox 162 | Chrome 159 | Edge 159 |
|---|---|---|---|
| Chọn file có canary | Chặn | **Lọt** | **Lọt** |
| Kéo thả file có canary | Chặn | **Lọt** | **Lọt** |
| Dán canary | Chặn | **Lọt** | **Lọt** |
| In | Chặn | Chưa thử | Chưa thử |
| File và chữ bình thường | Đi qua | Không áp dụng | Không áp dụng |
| Agent đã tắt | Chặn, báo "Unable to connect to SemiDLP" | Không áp dụng | Không áp dụng |
| Agent chạy lại | Tự kết nối lại | Không áp dụng | Không áp dụng |

Kéo thả và dán ở Chrome, Edge được thử khi đã tắt hộp chọn file (xem bên dưới); connector vẫn đang bật.

Vì sao Chrome và Edge không hỏi agent (theo trang `chrome://policy` và `edge://policy`):
- Chrome: "Ignored because the policy is not set by a cloud source". Không có cách nào đặt bằng registry hay GPO.
- Edge: "This policy is blocked, its value will be ignored". Chromium có một nhóm policy chỉ nhận trên máy được quản lý (vào domain hoặc MDM), nên nhiều khả năng đây là lý do. **Chưa thử Edge trên máy đã vào domain hoặc MDM.**

Người dùng thường không chen được vào pipe của agent: cả bốn lần thử đều bị từ chối.

### Phương án thay thế cho Chrome và Edge

| Biện pháp | Kết quả trên máy không được quản lý |
|---|---|
| `AllowFileSelectionDialogs = 0` | Chặn hộp chọn file, nhưng kéo thả và dán vẫn lọt. Không đủ dùng một mình |
| `URLBlocklist = *` cùng `URLAllowlist` | Có hiệu lực: site trong danh sách mở được, site khác bị chặn |
| Extension cài bằng policy | Chưa thử. Theo mã nguồn Chromium, máy không được quản lý chỉ nhận extension từ Web Store |

Quyết định ngày 2026-12-23: Chrome và Edge dùng bình thường, dịch vụ DNS bên ngoài chặn site rủi ro (agent không tích hợp DNS), chấp nhận chỗ hở về nội dung. `URLAllowlist` để dành cho profile chặt hơn sau này. Extension là việc cần thử để lấp chỗ hở.
