# Kiến trúc SemiDLP

Các mốc GĐ0-GĐ7 xem ROADMAP.md. Định dạng rule xem POLICY.md.

## Mô hình bảo vệ

### Nhãn
- Mức: `CÔNG KHAI < NỘI BỘ < MẬT < TỐI MẬT`, thêm trạng thái `CHƯA RÕ`. Trong code và policy lần lượt là `public`, `internal`, `confidential`, `secret` và cờ `unverified`.
- Loại: `OFFICE`, `PII`, `FINANCE`, `SOURCE`, `CREDENTIAL` (khóa, token, mật khẩu).
- Nguồn gán nhãn: nội dung, vị trí (share, thư mục, repo), app tạo ra file, nhãn Microsoft Purview có sẵn trong file, người dùng tự gán (chỉ được nâng; hạ nhãn phải có lý do và được ghi log).
- Nơi lưu: Full dùng NTFS extended attribute `$Kernel.*`, loại chỉ kernel ghi được. Lite dùng DB của agent theo volume + file ID + fingerprint. File trên share mạng dùng luật theo đường dẫn.

### Quy tắc lan truyền
1. Tiến trình đọc file có nhãn thì mang nhãn đó đến khi thoát; tiến trình con thừa kế.
2. File do tiến trình mang nhãn ghi ra sẽ thừa kế nhãn. Vì vậy đổi tên, nén, đặt mật khẩu, base64 hay cắt nhỏ đều không thoát.
3. Nhãn cũng lan qua clipboard, named pipe và kết nối loopback (chặn mẹo dùng proxy trên chính máy đó).
4. **Chống đảo thứ tự:** trước khi cho đọc dữ liệu MẬT, driver kiểm tra tiến trình có đang mở sẵn file ghi trên USB, vùng nhớ ánh xạ hay socket ra ngoài không. Nếu có thì từ chối đọc.
5. **Chống nhãn lan quá mức:** với app soạn thảo tin cậy, nếu file mới đọc được, sạch và không trùng fingerprint thì được hạ nhãn tự động. Không đọc được nội dung thì giữ nhãn.
6. File `CHƯA RÕ` được quét nền, và bắt buộc quét xong trước khi đi qua cửa ra.

### Lớp ứng dụng

| Lớp | Ví dụ | Xử lý |
|---|---|---|
| Soạn thảo tin cậy | Word, Excel, trình đọc PDF | Được đọc MẬT, áp dụng quy tắc 5 |
| Cửa ra có quản lý | Chrome, Edge, Firefox, Outlook | Chỉ mở được file MẬT sau khi connector duyệt đích đến, nên không bị mang nhãn vĩnh viễn. Trình duyệt không có connector (Chrome, và Edge trên máy không được quản lý) bị xếp vào nhóm "Còn lại" |
| Trung gian hệ thống | Explorer, Search Indexer, AV, backup | Không mang nhãn. Explorer được xét theo từng cặp nguồn → đích; không ghép được cặp thì chặn |
| Công cụ dev | git, IDE, compiler | Được đọc SOURCE, chỉ ra được host trong allowlist |
| Còn lại | app lạ, bản portable | Full: chạy và vào mạng bình thường, nhưng **không mở được file MẬT**; file `CHƯA RÕ` phải quét xong mới mở được. Lite: theo profile bên dưới |

Nhận diện app bằng chữ ký số + đường dẫn được bảo vệ, không dựa vào tên file.

### Hành động và khi có sự cố
- Hành động: `cho phép`, `ghi log`, `cảnh báo`, `chặn, cho vượt có lý do`, `chặn`. Khi triển khai luôn bắt đầu bằng chế độ chỉ ghi log.
- Agent treo hoặc quét quá giờ: file nhạy cảm và `CHƯA RÕ` bị **chặn ở cửa ra**; file đã xác nhận sạch và chưa đổi vẫn đi qua nhờ cache. Đọc/ghi trên ổ nội bộ cho qua để không treo máy, tiến trình vẫn mang nhãn. Agent tự khởi động lại trong vài giây.
- Mất kết nối server: dùng policy đã ký gần nhất, log xếp hàng chờ gửi.

### Cân bằng bảo mật và trải nghiệm

**Siết theo dữ liệu, không siết đều**

| Dữ liệu | Người dùng thấy gì |
|---|---|
| CÔNG KHAI, NỘI BỘ | Không hỏi, không thông báo; chỉ ghi log ở kênh rủi ro |
| MẬT | Làm việc bình thường trong app và đích được phép. Ra ngoài thì bị chặn, kèm cách làm đúng. Vượt có lý do chỉ khi policy cho phép |
| TỐI MẬT | Chặn cứng, không có nút vượt, chỉ qua duyệt |

**Profile**

Profile là một gói policy đã ký: rule, allowlist và các thiết lập. Server quyết định, agent thi hành:

| Việc | Ở đâu |
|---|---|
| Soạn profile, phân quyền admin, chọn máy hoặc nhóm nào nhận profile nào | Server |
| Kiểm chữ ký và version, áp dụng, chặn tại chỗ, báo lại kết quả | Agent |

- Agent không biết nhóm hay vai trò, chỉ biết profile được giao. Mất mạng thì tiếp tục dùng profile gần nhất.
- Chuyển máy sang profile lỏng hơn cũng cần chữ ký của người duyệt. Nếu không, kẻ chiếm được server chỉ cần giao lại một profile lỏng đã ký từ trước.
- **Trước GĐ3 chỉ có một profile chung** đi kèm bản cài. Ở Lite, profile này chỉ chặn app rủi ro đã biết ở kênh 9-12 và 16, còn Chrome và Edge dùng bình thường. **Còn hở:** app chưa nằm trong danh sách, và Chrome, Edge, vẫn có thể gửi dữ liệu ra.
- Từ GĐ3, admin có thể tạo thêm profile chặt hơn cho máy xử lý MẬT, ví dụ app ngoài allowlist không có mạng.

**Giảm phiền mà không giảm an toàn**
- **Quét trước khi cần:** quét nền lúc máy rảnh và ngay khi lưu file, nên lúc upload hay copy thường đã có kết quả. Cache theo nội dung file; giảm tải khi dùng pin hoặc toàn màn hình.
- **Luôn chỉ ra lối đi đúng:** thông báo ghi rõ file nào, vì sao, và có nút dùng ngay: gửi qua kho công ty, xuất ra USB mã hóa, hoặc xin duyệt. Xuất USB nằm ngay trong menu chuột phải của Explorer.
- **Ít thông báo:** gộp thông báo trùng, không hiện khi đang trình chiếu, không bắt người dùng tự phán đoán rủi ro. Tiếng Việt và tiếng Anh.
- **Dán và chụp màn hình:** dán tự do giữa các app tin cậy; ở Full chỉ hạn chế chụp khi cửa sổ có dữ liệu MẬT đang mở.
- **Học trước khi chặn:** từ log chạy thử, console đề xuất allowlist; admin duyệt, không tự nới.
- **Không để lợi dụng:** cố tình gây nhiều lượt chặn chỉ làm dừng việc *phát policy mới*, không bao giờ tắt bảo vệ dữ liệu MẬT. Nút vượt có giới hạn số lần và báo về server.

## Thành phần

```
 Chrome/Edge/Firefox   Print Spooler   Clipboard    UI + tray (quyền user)
        | named pipe        |              |              | IPC có xác thực
 +------v-------------------v--------------v--------------v------+
 | semidlp-agent (service SYSTEM, Rust; mạng ở tiến trình riêng) |
 |  channels -> policy engine -> verdict -> audit (hash chain)   |
 +---+----------------------+---------------------------+--------+
     | job, không mạng      | filter port               | mTLS, agent gọi ra
 +---v--------------+  +----v-----------------+  +------v---------+
 | semidlp-scanner  |  | semidlp.sys (C)      |  | semidlp-server |
 | AppContainer     |  | minifilter, process, |  | gateway + API  |
 | đọc file lạ      |  | WFP callout, cache   |  | + console web  |
 +------------------+  +----------------------+  +---+--------+---+
                                                     |        |
                                                PostgreSQL   SIEM
```

Nguyên tắc:
- **Driver không phân tích nội dung.** Nó chỉ giữ cache nhãn, hỏi agent có giới hạn thời gian và thi hành.
- **Service SYSTEM không tự đọc file lạ.** Việc đó nằm trong `semidlp-scanner` bị nhốt, có giới hạn RAM, CPU, thời gian, độ sâu nén, và crash không ảnh hưởng agent.
- **Quyết định chặn luôn nằm ở máy trạm.** Server quản lý, không tham gia từng lần xét, nên mất mạng vẫn chặn đủ.
- Policy là file có version, ký Ed25519, có chống rollback. Bình thường nhận từ server; máy cô lập có thể nạp cùng file đó qua GPO/Intune.
- Log không chứa nội dung gốc, chỉ có mẫu đã che, hash, luật khớp, kênh và đích.

### Bảo mật của chính SemiDLP

Agent chạy quyền cao trên mọi máy và mã nguồn công khai, nên giả định kẻ tấn công đã đọc hết code.

- **Tách quyền:** service SYSTEM chỉ giữ policy và thi hành. Kết nối mạng chạy ở tiến trình riêng quyền thấp; đọc file ở AppContainer; giao diện bị coi là không tin cậy. Chữ ký policy và lệnh do service lõi tự kiểm, không tin tiến trình mạng.
- **Chống bị lợi dụng để leo quyền:** mở file thay người dùng bằng quyền của chính họ, không đi theo symlink trong thư mục user ghi được, kiểm tra danh tính phía gọi trên mọi kênh IPC.
- **Code:** `unsafe` chỉ được phép trong `semidlp-platform`. Driver tương thích HVCI, kiểm tra mọi độ dài và kiểu dữ liệu từ user-mode, chỉ agent mở được cổng giao tiếp.
- **Chuỗi cung ứng:** khóa version dependency, `cargo-deny` và `cargo-vet`, SBOM, build có chứng thực nguồn gốc. Khóa ký bản cập nhật khác khóa ký policy.
- **Dữ liệu:** khóa nằm trong TPM/DPAPI, hàng đợi và policy trên máy được mã hóa, chỉ thu thập mức tối thiểu.
- **Quy trình:** threat model cập nhật ở mỗi giai đoạn, `SECURITY.md` để nhận báo lỗi, đánh giá bảo mật độc lập trước v1.0.

### Kết nối server và quản lý tập trung

**Kết nối**
- Agent luôn là bên gọi ra, qua HTTPS 443 (TLS 1.3, mTLS); máy trạm không mở cổng nào. Dùng WebSocket để nhận thay đổi ngay, tự chuyển sang hỏi định kỳ nếu proxy công ty chặn WebSocket.
- Hỗ trợ proxy hệ thống và nhiều địa chỉ server dự phòng. Kết nối lại có độ trễ ngẫu nhiên để hàng loạt máy không dồn vào cùng lúc.
- Gateway cho agent tách khỏi API/console: gateway có thể mở ra Internet cho máy làm việc từ xa, console chỉ ở mạng nội bộ.
- Agent chỉ tin CA của SemiDLP. Hệ thống giải mã TLS của công ty phải bỏ qua địa chỉ này.

**Đăng ký máy**
1. Admin tạo token ngắn hạn, giới hạn số lần dùng, gắn sẵn nhóm máy. Token và địa chỉ server đi kèm lệnh cài MSI.
2. Agent sinh khóa trong TPM (không có TPM thì dùng kho khóa Windows, và ghi rõ trên console), gửi yêu cầu cấp chứng chỉ.
3. Server cấp chứng chỉ ngắn hạn, tự gia hạn, thu hồi được theo từng máy. Hai máy cùng danh tính (do nhân bản ổ đĩa) bị phát hiện và phải đăng ký lại.

**Dữ liệu qua lại**

| Chiều | Nội dung | Bảo đảm |
|---|---|---|
| Server → agent | Profile được giao, từ điển, fingerprint, allowlist | Agent kiểm chữ ký và version, báo lại đã áp dụng hay lỗi; phát hành theo từng nhóm nhỏ trước |
| Server → agent | Lệnh: cập nhật policy, quét, lấy log chẩn đoán, cô lập mạng, cấp ngoại lệ tạm, cập nhật agent, cho phép gỡ | Danh sách cố định, có ký, hạn dùng và chống phát lại. **Không có lệnh chạy script tùy ý** |
| Agent → server | Sự kiện vi phạm | Hàng đợi mã hóa trên đĩa, gửi theo lô, ID chống trùng, số thứ tự + hash chain để phát hiện log bị xóa; sự kiện chặn được ưu tiên khi đầy |
| Agent → server | Tín hiệu sống mỗi 60 giây: version, policy, driver, BitLocker, Secure Boot, dấu hiệu can thiệp | Quá hạn thì cảnh báo; phân biệt tắt máy bình thường với mất tín hiệu đột ngột |

**Khi mất kết nối:** agent chạy bằng policy gần nhất. Quá số ngày cho phép (cấu hình được) thì siết riêng dữ liệu MẬT trở lên, có báo trước cho người dùng; việc khác không đổi. Người dùng đang offline có thể xin ngoại lệ bằng mã hỏi-đáp đọc qua điện thoại, có hạn dùng.

**Console web**
- Tổng quan · Máy và nhóm · Policy (soạn, thử trên sự kiện cũ, so sánh version, phát hành) · Sự cố · Duyệt ngoại lệ · Báo cáo · Nhật ký quản trị.
- Đăng nhập SSO (OIDC) hoặc tài khoản nội bộ có MFA. Đồng bộ người dùng/nhóm từ AD/Entra ID.
- Vai trò: quản trị hệ thống, soạn policy, xử lý sự cố, kiểm toán chỉ xem. Nới lỏng policy, cho gỡ agent hoặc cấp ngoại lệ diện rộng cần **hai người duyệt**; tổ chức nhỏ có thể tắt yêu cầu này.

**Nếu server bị chiếm:** khóa ký policy đặt ngoài server (máy của người duyệt hoặc HSM), nên kẻ tấn công không tự phát hành được policy tắt bảo vệ. Lệnh nới lỏng cũng cần khóa này. Bản lab được phép để khóa trên server, console hiện cảnh báo.

**Triển khai:** tự host, một file `docker compose` gồm server + PostgreSQL, có sao lưu/khôi phục và thời hạn lưu log. Mốc kiểm thử đầu là 1.000 agent giả lập trên một server. Nhiều server và multi-tenant để sau v1.0.

### Cấu trúc repo

```
crates/
  semidlp-types/      nhãn, sự kiện, verdict, giao thức IPC
  semidlp-policy/     parse, kiểm chữ ký, đánh giá luật
  semidlp-extract/    docx/xlsx/pptx, doc/xls, pdf, rtf, odf, eml/msg, zip/7z/rar, text
  semidlp-detect/     regex + checksum, từ điển, secret, source code, fingerprint, EDM
  semidlp-platform/   trait cho OS, kèm windows/ và linux/
  semidlp-channels/   browser, removable, print, clipboard, network, export
  semidlp-protocol/   thông điệp agent <-> server, có version, dùng chung hai phía
  semidlp-connect/    đăng ký, mTLS, hàng đợi sự kiện, đồng bộ policy, lệnh
  semidlp-agent/  semidlp-scanner/  semidlp-cli/  semidlp-ui/  semidlp-server/
console/              web quản trị (TypeScript)
deploy/               docker compose, MSI, mẫu GPO/Intune
driver/windows/       semidlp.sys (C, WDK)
policies/             policy mẫu và bộ luật Việt Nam
tests/leaklab/        bộ test rò rỉ tự động theo CHANNELS.md
docs/                 ARCHITECTURE, THREAT-MODEL, CHANNELS, PRIVACY
```

**Điểm mở rộng:** bốn trait `Extractor`, `Detector`, `Channel`, `PlatformBackend`. Module chính thức bật/tắt bằng Cargo feature. Detector của bên thứ ba chạy dạng **WASM** trong scanner; không nạp DLL lạ vào tiến trình SYSTEM.

**License:** Apache-2.0 cho toàn bộ, dùng `cargo-deny` để chặn dependency không tương thích.

## Nhận diện dữ liệu

- **Việt Nam:** CCCD (cấu trúc mã tỉnh, giới tính, năm sinh), mã số thuế (checksum), BHXH, hộ chiếu, điện thoại, số tài khoản theo ngữ cảnh. Chuẩn hóa Unicode dựng sẵn/tổ hợp, không dấu, và mã cũ TCVN3/VNI.
- **Tài chính:** thẻ (Luhn), IBAN, từ khóa lương/hợp đồng/báo giá, kèm ngưỡng số lượng để giảm báo nhầm.
- **Mã nguồn và secret:** vị trí repo, cú pháp ngôn ngữ, private key, token theo mẫu + entropy.
- **Khớp chính xác (GĐ6):** fingerprint tài liệu để bắt bản chép một phần; EDM so với DB khách hàng qua HMAC, không lưu dữ liệu gốc.
- **Không đọc được** (có mật khẩu, định dạng lạ, vượt giới hạn): coi là nhạy cảm tại cửa ra.

