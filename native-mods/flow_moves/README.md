# Flow Moves 0.2.0 · Horizon PE iOS

Bản tương thích Rust thử nghiệm cho nhánh `bikini` tại `a2b7153`. Mã mới, không phải bản phát hành của Punchy Guys Studios hoặc Crafto. Không kèm JAR, dữ liệu chuyển động hay tài nguyên gốc. `punchy` hiện có vẫn xử lý góc nhìn thứ nhất.

## Cài từ iPhone

1. Tải `repair-pocket.yml` và [upload vào `.github/workflows` của nhánh bikini](https://github.com/hnnguyenmanh046-stack/horizon-pocket-edition-ios/upload/bikini/.github/workflows). Giữ đúng tên, commit trực tiếp lên nhánh đó. Không cần upload ZIP mã nguồn, không sửa `install-lite.yml`.
2. Trong [Actions](https://github.com/hnnguyenmanh046-stack/horizon-pocket-edition-ios/actions), chờ **Repair Pocket and build iOS**, rồi mở lần chạy **ios** mới. Workflow đầu chỉ kiểm tra, cài mã và yêu cầu build; workflow thứ hai mới tạo IPA. Nếu nhánh bị bảo vệ hoặc Actions bị chặn quyền ghi, kiểm tra bước lỗi. Nếu mod đã cài, chạy lại workflow sẽ kiểm tra rồi gọi build lại. Không dùng force push.
3. Sau khi build thành công, ký và cài IPA như bình thường. Khởi chạy một lần để có thư mục game. Trong Options → Mods, kiểm tra `Flow Moves 0.2.0` đã bật.
4. Tải **[Fluid & Foolish 1.0.1 của Crafto](https://modrinth.com/resourcepack/fluid-foolish/version/UAp4jRDk)** từ Modrinth. Giữ nguyên ZIP, không giải nén, đổi tên `Fluid-Foolish.zip` (chỉ một lần `.zip`). Trong ứng dụng Tệp, chép vào `resourcepacks` cùng cấp với `saves` và `options.txt` của Horizon PE. Không đưa pack lên GitHub. Bản này cũng nhận tên gốc `Fluid & Foolish 1.0.1.zip`, ưu tiên tên ngắn nếu cả hai cùng tồn tại. Mod đọc tệp trực tiếp, không cần bật pack trong danh sách Resource Packs. Muốn ngừng đọc, tắt Pack animation hoặc gỡ ZIP và reload.
5. Vào thế giới, gõ `/moves reload`. Với ZIP 1.0.1 đã thử, kết quả mong đợi là `Flow Moves: 42 clips`. Gõ `/moves back`, đi bộ, chạy, nhảy. Đứng yên trên đất, gõ `/moves front`, `/moves dance 1`, sau đó `/moves stop`. Nếu chưa có ZIP, camera vẫn hoạt động và nhân vật dùng tư thế gốc.

## Điều khiển

| Lệnh | Chức năng |
|---|---|
| `/moves` hoặc `/moves menu` | Mở trang cài đặt native. Có thể tạo nút cảm ứng **+ Add Button → Keyboard Key → `[`**. |
| `/moves back`, `/moves front`, `/moves view` | Nhìn từ sau, nhìn từ trước, chuyển góc nhìn. |
| `/moves dance 1`, `/moves dance 2`, `/moves stop` | Hai emote cục bộ. Di chuyển hoặc dùng vật phẩm sẽ dừng. |
| `/moves status`, `/moves reload` | Xem số clip đã nạp hoặc đọc lại ZIP sau khi thay file. |

Cài đặt: bật/tắt animation, độ pha tư thế 50/80/100%, khoảng cách camera 75–150%, tự thay đổi khoảng cách theo hoạt động và FOV −5/0/+5/+10°. Không tự thay đổi camera lúc dùng ống nhòm. Muốn xoay camera độc lập, dùng `freelook` có sẵn trong repo (mặc định giữ X).

## Phạm vi và kiểm thử

Bản này đọc 42 clip chọn lọc trong `assets/punchy_moves/animations/creator/` của ZIP 1.0.1, nội suy các kênh số rồi ánh xạ vào sáu bộ phận của Horizon. Hỗ trợ các trạng thái đứng, đi, chạy, đi ngang, quay, cúi, nhảy/tiếp đất, rơi, bay, bơi, bò, một số động tác đào, ăn uống và hai điệu nhảy. Ưu tiên emote gốc. Chỉ tác động hình ảnh nhân vật của bạn, không đồng bộ emote cho người khác.

Không phải port 1:1 của [Punchy! Moves](https://modrinth.com/mod/punchymoves): chưa có editor Studio, biểu cảm khuôn mặt, hệ xương đầy đủ, biểu thức Molang, offset camera ngang/dọc hay toàn bộ hiệu ứng và chuyển động theo từng vật phẩm. Các tư thế có thể khác bản gốc. Chưa xác nhận tương thích với các bản pack khác.

Đã kiểm tra bộ đọc với ZIP 1.0.1 trên máy tính (Game mô phỏng). Chưa kiểm tra chuyển động trên iPhone.
