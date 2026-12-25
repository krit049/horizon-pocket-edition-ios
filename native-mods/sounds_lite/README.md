# Sounds Lite

Âm thanh cho Horizon PE: thay các âm vanilla bằng bộ SFX tự tổng hợp của mod, và thêm
âm cho những chỗ game vốn im lặng — mở màn hình, tin nhắn chat, đổi ô hotbar, vào menu.

Cảm hứng từ mod [Sounds](https://github.com/IMB11-Mods/JavaEditionMods/tree/main/sounds)
của IMB11; viết lại hoàn toàn bằng Rust cho Horizon, **không dùng tài nguyên âm thanh nào
của bản gốc** (toàn bộ 38 file âm thanh do mod tự tổng hợp).

## Có gì

| Nhóm | Chi tiết |
| --- | --- |
| Thay âm vanilla | ~100 sự kiện vanilla chơi âm của mod: UI click, cửa gỗ/cửa sắt/cổng/cửa sập, rương/ender chest/barrel/shulker, nút bần/cần gạt/piston/repeater/comparator, tiếng bước chân theo chất liệu (cỏ, đất, đá, gỗ, cát, sỏi, tuyết, len, kim loại, kính…), đào/đập/đặt block, lấy đồ, orb kinh nghiệm, lên cấp, ăn/uống, bắn tên, sét nổ, vỡ kính |
| Âm thêm | Mở/đóng màn hình, chuyển menu, tin nhắn chat mới, đổi ô hotbar khi đang chơi |
| Sound pack | Mod tự chép 38 file `.ogg` + `sounds.json` vào `resourcepacks/Sounds Lite/` — bật pack một lần trong Options > Resource Packs là có âm |
| Cài đặt | Options > Mods > Sounds Lite: 7 nút bật/tắt theo nhóm + volume; lệnh `/sounds` đủ mọi thứ |

## Lệnh

```
/sounds on|off                  — tổng công tắc các âm thêm
/sounds replace on|off          — bật/tắt thay âm vanilla
/sounds ui|chat|hotbar|screens on|off
/sounds volume 50..150
/sounds install                 — viết lại sound pack
/sounds test                    — nghe thử
/sounds status                  — trạng thái pack + cài đặt
/sounds help
```

## Cách hoạt động

- Hook `play_sound` của sound engine: mỗi lần game định chơi một âm, bảng thay thế của mod
  (chạy trong `horizon_client_render::native_sounds_lite`) đổi sự kiện vanilla thành sự kiện
  của mod, giữ nguyên volume và pitch — tiếng cửa được hỏi thấp vẫn thấp.
- Âm thêm phát qua `play_local_sound` từ tick injection; cài đặt mirror sang phía engine
  mỗi tick nên bật/tắt ăn ngay, không cần vào lại world.
- Toàn bộ âm nhúng trong code (base64) vì native mod iOS không đọc file nào của mod lúc chạy;
  mod tự giải nén ra `resourcepacks/Sounds Lite/` ở tick đầu tiên.

## Ghi chú

- Âm thay vanilla và volume ăn ngay sau khi đổi cài đặt (hoặc vào lại world nếu chưa).
- Pack phải được bật trong Resource Packs đúng một lần; `/sounds install` để sửa pack nếu thiếu.
- Bản 1.0.0 clean-room: không copy file .ogg hay code Java từ upstream.
