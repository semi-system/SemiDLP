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

- `explorer.exe` chỉ mang dấu trong lúc còn mở file nhạy cảm. Mã chạy trong Explorer mà đọc hết, đóng file rồi mới ghi thì lọt. Explorer được nhận ra bằng tên file, nên app khác đặt tên `explorer.exe` cũng được nới như vậy. Bản thật phải kiểm tra chữ ký và đường dẫn.
- Chưa xử lý trường hợp ánh xạ file đích vào bộ nhớ trước, đọc file nhạy cảm sau.
- Chưa theo dấu qua clipboard, named pipe, bộ nhớ dùng chung, mạng.
- Chưa xử lý ghi thẳng ổ đĩa và các lệnh FSCTL chép dữ liệu không qua đọc/ghi thường.
- Kiểm tra nhãn ở mỗi lần mở file để đọc, chưa có cache nên chưa đo hiệu năng.

## Kết quả

**Trả lời: được, kể cả với Explorer.** Máy ảo Windows 10 Enterprise LTSC 2021 (19044), không vào domain, ngày 2026-12-23. Ổ ảo FAT32 thay cho USB.

- `check.ps1`: 11/11 đạt. Nhãn còn nguyên qua sao chép, nén, đổi tên, base64 và hard link.
- Dán bằng Explorer sang ổ ngoài: file nhạy cảm bị chặn 2/2 lần, file thường xen kẽ đi qua 4/4 lần.
- Nạp và gỡ driver nhiều lần, không có màn hình xanh.

Ba lỗi chỉ lộ ra khi chạy thật, cần nhớ cho GĐ5:
1. `FltSetEaFile` báo thành công nhưng NTFS **lặng lẽ bỏ qua** nhãn `$KERNEL`. Phải dùng `FsRtlSetKernelEaFile`, rồi đọc lại nhãn; không gắn được thì chặn. [Tài liệu](https://learn.microsoft.com/en-us/windows-hardware/drivers/ifs/kernel-extended-attributes)
2. Chương trình có thể mở file đích trước khi đọc file nhạy cảm, nên phải gắn nhãn cả lúc ghi, không chỉ lúc mở.
3. Đánh dấu lâu dài theo luồng của Explorer làm mọi lần chép file thường sau đó bị chặn nhầm (4/4). Đã đổi sang đánh dấu trong lúc file nhạy cảm còn mở.

Trải nghiệm: Explorer hiện "You'll need to provide administrator permission", dễ gây hiểu lầm. Agent phải tự hiện thông báo đúng.

Chưa thử: Word và 7-Zip thật (đã thay bằng `cmd`, `tar`, `certutil`), USB thật, nút "Continue" với quyền admin trong hộp thoại của Explorer, kéo thả, Driver Verifier, chạy tải nặng, Windows 11.
