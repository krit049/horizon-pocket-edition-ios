# Meteor Lite 0.8.0 • Horizon PE

Mở trong thế giới bằng **Shift phải** (RSHIFT), `/meteor`, `/mt`, `/meteor menu` hoặc `/meteor gui`. Đây là ClickGUI kiểu Meteor: thanh danh mục phía trên (Combat, Player, Movement, Render, World, Misc, HUD), mỗi danh mục là một cửa sổ nút module. Bấm để bật/tắt module, bấm `...` hoặc chuột phải để mở bảng cài đặt của module (công tắc, lựa chọn, thanh trượt, ô chữ), ô **Search** lọc module theo tên. Shift phải hoặc Escape đóng menu. Trên iPhone chọn **+ Add Button → Keyboard Key → RSHIFT** trong trình sửa điều khiển; không cần bàn phím vật lý. Trang cũ vẫn còn ở Options → Mods → Meteor Lite → Settings (và đổi được phím menu ở đó).

Mới trong 0.9.0:

- **ClickGUI** (Shift phải) như trên; 7 danh mục, 73 module, cài đặt riêng cho từng module, tìm kiếm.
- **KillAura** (đã sửa): chọn mục tiêu gần nhất trong tầm (mặc định 4,5 khối), tự xoay người về phía nó và đánh thẳng vào thực thể nên khối chắn đường không còn biến thành đào block. Chỉ đánh khi vũ khí đã hồi (hoặc theo Hit delay), có thể chọn đánh qua tường. Cài đặt: Range, Target players / hostile mobs / passive mobs, Rotate (Always / On hit / None), Through walls, Hit delay.
- **Flying boat** (đã sửa): đẩy chính con thuyền (trước đây là cơ thể người chơi nên thuyền không bay). Giữ nhảy để bay lên, Shift để xuống, không giữ thì lơ lửng. Cài đặt: Speed.
- **Criticals**: KillAura nhảy nhẹ (Mini jump) hoặc nhảy thường (Jump) rồi đánh lúc đang rơi.
- **Timer**: tăng tốc game theo Multiplier (0,1–10).
- **Spider**: leo tường. **Strafe**: giữ tốc độ trên không.
- **Auto eat**: tự ăn đồ ăn trong hotbar khi đói (Eat below). **Anti AFK**: nhảy/vung tay định kỳ (Mode).
- **Mob ESP**: viền người chơi và mob nhìn xuyên tường.
- **City ESP**: viền obsidian/crying obsidian trong vùng gần người chơi khác.
- **Hole ESP**: viền hốc kín cao hai block; màu xanh lam là hốc có mặt bên bằng obsidian/bedrock, màu cam là hốc thường.
- **Tunnel ESP**: đánh dấu khoang cao hai block có nền, mái và ít nhất một vách bên trong vùng quét.

Lệnh:

- `/meteor list` liệt kê; `/mt toggle coords`, `/mt on auto-tool`, `/mt disable fly`. Dùng `toggle` khi tên trùng lệnh như `coords` hoặc `waypoint`.
- `/mt kill-aura`, `/mt flying-boat`, `/mt timer`, `/mt spider`, `/mt strafe`, `/mt criticals`, `/mt auto-eat`, `/mt anti-afk`, `/mt mob-esp` bật/tắt. `/mt jesus`, `/mt high-jump`, `/mt air-jump`, `/mt fast-climb`, `/mt anti-void` từ 0.7.0 vẫn còn.
- `/mt speed` bật/tắt Speed; `/mt speed 1.6`, `/mt fly-speed 3` (1–20), `/mt esp-radius 16` (4–40), `/mt ka-range 5`, `/mt timer-multiplier 2`, `/mt boat-speed 0.5`. Bán kính lớn có thể giảm FPS.
- `/mt ka-walls` bật/tắt đánh qua tường; `/mt ka-rotate` xoay vòng Always / On hit / None; `/mt search-block glass` đặt block cần tìm.
- `/mt search glass`, `/mt waypoint set`, `/mt waypoint clear`. Điểm chết chỉ ghi khi bật Death point. Mốc mới tách theo thế giới và chiều không gian. Mốc cũ không có thông tin thế giới nên cần đặt lại.
- `/mt preset cave`, `explore`, `travel`, `loot` bật thêm một nhóm; `/mt reset` tắt mọi công tắc. `/mt coords`, `/mt nether`, `/mt face north`, `/mt look level`, `/mt fullbright`.
- Các công tắc cũ vẫn như trước: **Auto tool**, **Health and food**, **FPS lows**, **Held item**, **Player tracers** (0.7.0) và các module ESP, HUD, di chuyển của 0.6.0. Khoảng trễ cập nhật hiển thị cài đặt tối đa khoảng 200 ms.

Ưu tiên thế giới riêng/LAN được phép. Fly, Speed, Noclip, Timer, KillAura có thể bị server chỉnh lại hoặc phạt. Tránh bật Auto walk, Auto jump, Auto mine, Auto attack và Fly khi Baritone điều khiển. Xem `LITE-IOS.md` ở gốc repo để build và kiểm thử.
