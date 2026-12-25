# Sounds Lite 1.0.0 — hướng dẫn cài đặt (tiếng Việt)

Mod âm thanh cho Horizon PE: thay các âm vanilla bằng bộ SFX riêng và thêm âm cho UI,
chat, hotbar, màn hình. Cảm hứng từ mod Sounds của IMB11, viết lại hoàn toàn bằng Rust
(clean-room — không dùng tài nguyên của bản gốc).

## Cài vào repo

Giải nén ZIP ở **thư mục gốc repo** `horizon-pocket-edition-ios` (nhánh `bikini`) — tự vào
đúng chỗ `native-mods/sounds_lite/`.

Rồi build: **Actions → ios → Run workflow** → thêm `sounds_lite` vào ô **mods**:

```
accurate_placement appleskin ... sounds_lite
```

## Bật âm thanh trong game (1 lần duy nhất)

1. Vào game, vào **Options > Resource Packs**.
2. Chọn pack **"Sounds Lite"** (dạng `file/Sounds Lite`) → **Enable/Done**.
3. Reload xong là có âm — pack ở lại bật vĩnh viễn.

Mod tự chép pack vào `resourcepacks/Sounds Lite/` ngay lần đầu vào world. Nếu lỡ xóa,
vào **Options > Mods > Sounds Lite → Install sound pack now**, hoặc gõ `/sounds install`.

## Dùng

**Menu (Options > Mods > Sounds Lite)** — 9 nút:

```
Sounds: ON                        ← tổng công tắc các âm thêm
Replace vanilla sounds: ON        ← thay âm vanilla bằng âm mod
UI sounds: ON                     ← click/chuyển menu
Chat sounds: ON                   ← tin nhắn chat mới
Hotbar sounds: ON                 ← đổi ô hotbar
Screen sounds: ON                 ← mở/đóng màn hình
Volume: 100%                      ← bấm để đổi 50/75/100/125/150
Install sound pack now            ← viết lại sound pack
Play a test sound                 ← nghe thử
```

**Lệnh chat** — gõ `/sounds help` để xem đủ:

```
/sounds on|off                    ← bật/tắt nhanh
/sounds replace off               ← khỏi nghe âm mod cho vanilla
/sounds chat off                  ← tắt riêng tiếng chat
/sounds volume 125
/sounds test
/sounds status
```

## Những gì nghe được

- **Thay vanilla (~100 sự kiện):** nút bấm UI, cửa gỗ/sắt/cổng/cửa sập, rương/ba lô/shulker,
  nút đá/cần gạt/piston, bước chân theo từng chất liệu, đào/đập/đặt block, nhặt đồ, orb
  kinh nghiệm, lên cấp, ăn/uống, bắn tên, sét/nổ, vỡ kính…
- **Thêm mới:** mở/đóng màn hình, chuyển menu, tin nhắn chat tới, đổi ô hotbar.
- Âm lượng game gốc (Music/Sound slider) vẫn điều khiển được bình thường.

## Lưu ý

- Đổi cài đặt áp **ngay lập tức** (không cần vào lại world).
- Server multiplayer: mọi thứ chạy phía client, không gửi packet — an toàn anticheat.
- Nếu muốn nghe lại âm vanilla: `/sounds replace off`.
- Mod tự tổng hợp hết âm thanh (tham khảo ý tưởng từ Sounds của IMB11 — không sao chép
  file âm thanh Zapsplat của họ).
