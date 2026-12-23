# S4: giữ bản in lại, xét nội dung rồi mới cho in được không?

Chỉ là một script PowerShell. Script tạo máy in tạm in ra file, tạm dừng hàng đợi, đọc nội dung bản in trong thư mục spool, xóa bản nhạy cảm và thả bản thường. Chỉ chạy trong máy ảo:

    powershell -ExecutionPolicy Bypass -File .\check.ps1

## Giới hạn đã biết

- Mới thử với driver kiểu XPS có sẵn của Windows. Driver khác có thể spool dạng EMF, PCL, PostScript hoặc dạng riêng của hãng; dạng nào không đọc được thì phải coi là nhạy cảm.
- Ảnh và bản scan không có chữ để đọc, cần OCR (GĐ6).
- Tạm dừng cả hàng đợi thì các bản in phải xét lần lượt. Bản thật có thể giữ theo từng bản in.
- Máy in mạng nhận lệnh in trực tiếp từ app (IPP, cổng 9100) không đi qua hàng đợi này; phần đó do S3 chặn.

## Kết quả

Chưa chạy trong máy ảo.
