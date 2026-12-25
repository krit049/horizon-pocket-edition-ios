# Baritone Lite 0.4.1 • Horizon PE

Mở trong thế giới bằng `/bt`, `/bt menu`, `/baritone` hoặc phím **]**. Trên iPhone thêm nút **+ Add Button → Keyboard Key → ]**. Có thể mở bằng Options → Mods → Baritone Lite → Settings. Đóng menu để bắt đầu chạy. Dòng trạng thái cập nhật khi mở lại hoặc bấm nút.

| Lệnh | Chức năng |
|---|---|
| `/bt goto 100 64 -50` hoặc `/bt goto ~20 ~` | Đi ngay đến XYZ hoặc cột XZ. Mục tiêu XYZ chấp nhận chênh 1 block theo Y. |
| `/bt goal 100 -50` rồi `/bt path` | Lưu đích trong bộ nhớ rồi đi. `goto` cũng lưu đích. |
| `/bt thisway 32` | Đi 1–4096 block theo hướng nhìn ngang. |
| `/bt follow Alex` | Bám theo người chơi đang được tải, dừng gần họ, hủy nếu mất dấu. |
| `/bt sethome` và `/bt home` | Một nhà cho mỗi thế giới và chiều không gian. |
| `/bt waypoint` hoặc `/bt death` | Đọc mốc tương ứng do Meteor Lite 0.5.0 lưu trong cùng thế giới và chiều. |
| `/bt find diamond_ore` | Báo tối đa ba tọa độ gần nhất, không đảm bảo có đường đến. |
| `/bt mine iron_ore 8` | Tìm cả deepslate; số lượng 1–1000, mặc định 32. Đếm block biến mất. Sau mỗi block mục tiêu, bot tự đi vào chỗ vừa đào, đứng nhặt đồ rơi ra rồi mới đào block kế tiếp. |
| `/bt blacklist` | Bỏ qua block đang nhắm trong nhiệm vụ đào hiện tại. |
| `/bt pause`, `/bt resume`, `/bt repath`, `/bt status`, `/bt stop` | Tạm dừng, tiếp tục, tính lại, xem trạng thái, hủy. |

**Menu:** bật/tắt đường dẫn (xanh: đường hoàn chỉnh, cam: đường từng phần), Sprint, Auto tool, Short scan (12 thay vì 24 block mỗi phía). Nút đào nhanh dùng số lượng ghi trên nút. Chỉ chọn dụng cụ trong hotbar, không tự chế tạo. Tránh đào khi không có dụng cụ phù hợp.

A* chỉ đi ở địa hình được tải, nhảy 1 block, xuống tối đa 3, tránh một số chướng ngại và chất nguy hiểm. Giới hạn quét và số lần thử đường giúp giảm tải, nên có thể bỏ sót mục tiêu. Khi bật Tunnel to selected blocks (mặc định), lệnh mine có thể đào đá/đất để tiếp cận khối trong vùng đã tải. Có thể phá công trình làm từ các khối này, nên sao lưu thế giới. Không bắc cầu, không tự né mob. WASD bàn phím hoặc phím di chuyển tay cầm được ánh xạ sẽ hủy tác vụ. Dùng `/bt stop` khi cần. Dành cho thế giới riêng/LAN được phép.

## Đào theo loại khối (0.4.0)

- `/bt mine look 1`: phá khối đang ngắm trước. Dùng `look 32` để tìm thêm khối cùng loại. Nếu nhắm ngay dưới chân, bot từ chối.
- `/bt mine minecraft:obsidian 8`, `/bt mine stone,dirt,gravel 64`: dùng tên khối hoặc tối đa 12 ID ngăn bằng dấu phẩy, không cách. `logs`, `leaves`, `planks`, `ores` là bộ lọc nhóm. `ores` gồm cả ancient_debris. `/bt find logs` để kiểm tra trước.
- `/bt mine all 16`: tối đa 16 khối, không phân biệt loại, trong bán kính ngang 5 khối tính từ lúc bắt đầu, từ tầng chân đến 3 tầng trên. Bắt buộc chỉ định 1–324. Không đào hầm phụ trong chế độ này. Bỏ qua một số khối nhạy cảm, không đảm bảo bảo vệ công trình. Không dùng gần nhà hoặc kho đồ. Dùng `/bt stop` để hủy.
- Tên cụ thể và nhóm có thể đào đường qua đá/đất, khác với `all`. Số khối đào đường không thuộc nhóm không tính vào số mục tiêu. Phải có đường đến, trong tầm với và được phép phá. Sau khi phá xong, bot tự đi chỗ vừa đào để nhặt đồ; đồ rơi nơi không tới được (hẻm sâu, dung nham) vẫn có thể mất. Dùng trong thế giới cho phép và sao lưu trước.
