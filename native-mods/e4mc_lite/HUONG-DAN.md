# e4mc Lite — Hướng dẫn cài đặt (IPA iOS)

Mod này chia sẻ thế giới LAN của bạn ra **internet** qua relay e4mc.link: mở
Open to LAN là có ngay domain kiểu `word-word-123.e4mc.link`, bạn bè ở bất kỳ đâu
nối vào địa chỉ đó như một server thường (Multiplayer → Direct Connection / Add
Server). **Không cần cùng mạng, không cần port forward, không cần tài khoản.**
Tài khoản offline chơi với nhau bình thường.

## 1. Cài vào repo (một lần)

1. Tải `e4mc-lite-1.0.0.zip`, giải nén **ở thư mục gốc repo**
   `horizon-pocket-edition-ios` (nhánh `bikini`). ZIP tự đặt đúng chỗ:
   - `third_party/e4mc-client/` — client QUIC cho relay (mới)
   - `Cargo.toml` (gốc) — thêm 1 member workspace
   - `crates/horizon-client/Cargo.toml` — thêm 1 dependency
   - `Cargo.lock` — đã cập nhật sẵn (quinn/rustls/e4mc-client)
   - `native-mods/e4mc_lite/` — bundle mod
2. Commit + push.

## 2. Build IPA

Actions → **ios** → Run workflow, ô **mods** thêm tên `e4mc_lite` vào cuối
danh sách bạn vẫn dùng (ví dụ:

```
accurate_placement appleskin ... sounds_lite litematica_lite e4mc_lite
```

). Lưu ý: lần build đầu sẽ chậm hơn một chút vì CI phải biên dịch thêm quinn +
ring (một lần duy nhất, các lần sau dùng cache).

## 3. Chơi chung

1. Vào thế giới → **Pause menu → Open to LAN** (mặc định của game).
2. Mod tự nối relay và hiện trong chat:
   `[e4mc] The world is now reachable from the internet! Friends join 'xxx-yyy.e4mc.link:25565'`
3. Gửi địa chỉ đó cho bạn bè:
   - **Máy tính vanilla 26.3**: Multiplayer → Direct Connection (hoặc Add Server)
     → dán `xxx-yyy.e4mc.link` → Join. Không cần cài gì.
   - **Horizon iOS khác**: cùng địa chỉ, qua Direct Connection.
4. Dừng chia sẻ: `/e4mc stop` (thế giới LAN vẫn mở cho mạng nội bộ), hoặc tắt
   world là tự dừng.

## 4. Lệnh trong chat

| Lệnh | Tác dụng |
|---|---|
| `/e4mc` | xem domain + trạng thái |
| `/e4mc stop` | dừng chia sẻ (LAN vẫn mở) |
| `/e4mc on` / `off` | bật/tắt tự chia sẻ khi mở LAN |
| `/e4mc broker` | đổi cách chọn relay (broker tự chọn ↔ relay cố định) |
| `/e4mc status` | trạng thái cài đặt |

Settings nằm ở **Options → Mods → e4mc Lite** (2 nút gạt).

## 5. Nếu lỗi

- **"Could not share the world: broker: ..."** — không tới được broker.e4mc.link;
  thử lại, hoặc dùng relay cố định: `/e4mc broker` (tắt broker), hoặc đặt
  `HORIZON_E4MC_RELAY=host:port` nếu bạn tự chạy relay
  ([e4mc-quiclime](https://github.com/vgskye/e4mc-quiclime)).
- **Bạn bè không vào được** — host phải đang mở world (Open to LAN). Mỗi domain
  chỉ sống trong phiên chia sẻ hiện tại; mở lại LAN sẽ có domain mới.
- **Join bị "outdated client"** — bạn của bạn phải là Minecraft 26.3 (cùng bản
  protocol với Horizon), như khi join LAN thường.
- Báo lỗi build: gửi log CI; lỗi mod thường bị CI chặn ngay ở bước horizon-mixins.

## 6. Ghi chú

- Relay chỉ thấy địa chỉ IP hai bên và bytes đã mã hoá của game — không đọc được
  thế giới/chat (thiết kế gốc của e4mc, giữ nguyên).
- Tên domain mỗi lần chia sẻ là mới; domain cũ hết ngay khi dừng.
- Mod viết lại sạch từ đầu cho Horizon (Rust), chỉ dùng protocol của e4mc
  (MIT). Không copy code Java.
