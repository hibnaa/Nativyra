# 09 · Bileşen denetimi

Her bileşenin çizim, girdi ve bellek yolu kod üzerinden incelendi, ölçülebilenler ölçüldü. "Kod" yalnızca statik inceleme demektir.

| Bileşen | Kanıt | Sonuç |
|---|---|---|
| DataGrid / Table | Ölçüm, 14 test, rastgele test | Görünen hücre kadar iş. Bkz. [02](02-datagrid-improvements.md) |
| ListView (`VirtualList`) | Ölçüm | 100.000 başka kontrolle 1,9 µs. Kimlik koruma için 5 tahsis eklendi |
| TreeView (`Outline`) | Kod, test | Yalnızca görünen düğümler. Harfle arama artık metni kopyalamıyor |
| ScrollView | Kod, test | İçerik ekran dışındaysa sahneye girmiyor |
| TextBox | Ölçüm | 512 karakterde değişmeyen kare 3,2 → 2,6 µs |
| TextEditor | Kod, 12 test | 1 MiB sınırı var. Uzun metnin her tuşta maliyeti bu turda ölçülmedi |
| RichText | Kod | Parçalar satır metnine bağlı önbellekte. Aramada satır kopyası kalktı |
| ComboBox, Menu, Popup | Kod, test | Harfle aramada kopya kalktı. Uzun menü kayıyor |
| TabView | Kod | Seçili sekme dışındakiler çizilmiyor |
| Image | Ölçüm | Tam ekran 1080p CPU 1,23 → 1,10 ms. Aynı görüntü bir kez yükleniyor |
| Canvas (çizilen içerik) | GPU testi | Değişmeyen çokgen bir kez yükleniyor |
| Slider, ilerleme | Kod | Yalnızca kendi alanını kirletiyor |
| Dialog | Pencere testi | Modal açılışı arkadaki vurguyu yeniden boyuyor |
| Window | Ölçüm | İlk içerik 308 ms, gizliyken 0 VRAM |

## Değişiklikler

`Outline`, `overlay`, `state`, `list` ve `table`. Dosyalar [crates/ui/src](../../../crates/ui/src).

## Kalanlar

TextEditor için 1 MiB belgede tuş başına maliyet ölçen bir benchmark grubu yok. Eklenmesi [26](26-future-roadmap.md) içinde.
