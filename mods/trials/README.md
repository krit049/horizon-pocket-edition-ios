# Starling iOS · 2 bản port thử nghiệm cho 26.3

Giải nén ZIP ngoài, giữ nguyên hai tệp .hmod. Nhập từng tệp trong Launcher hoặc chép vào horizon-mods của hồ sơ, bật mod và khởi động lại. Thử trên thế giới đơn mới, không thử trên server vanilla. Không cần cài Fabric. Chưa thử trên iPhone.

* Fleshy Leather: đặt 4 thịt thối thành hình vuông 2×2 → Da thối. Nung trong lò thường (200 tick) hoặc lò hun khói (150 tick) → da thuộc.
* Craftable Elytra: P = màng da Phantom, C = quả điệp khúc đã nổ (popped chorus fruit), dấu chấm = ô trống. Chế tạo hai lần theo mẫu dưới hoặc mẫu đối xứng, sau đó đặt hai cánh cạnh nhau theo hàng ngang.

```
PP.
CPP
CPP
```

Kiểm tra vật phẩm: `/give @s fleshyleather:rotten_leather` và `/give @s craftelytra:elytra_wing` nếu đã bật lệnh.

## Nguồn công thức và texture

- MochaMagica, CC0-1.0: https://github.com/MochaMagica/fleshyleather/tree/3c9e9fbb4836f6c9aa85d1701e3ffc2a6225ebf9
- joshcangit, Unlicense: https://github.com/joshcangit/CraftableElytra-fabric/tree/380a7ed1abda93a5285853770f9bc9b7a77ecb4a

Tạo lại bằng `python3 build.py <thư mục nguồn Fleshy Leather> <thư mục nguồn Craftable Elytra>`. Chỉ chuyển vật phẩm và công thức, không kèm mã Java hay advancement mở khóa công thức.
