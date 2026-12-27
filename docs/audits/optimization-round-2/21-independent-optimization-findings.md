# 21 · Listede olmayan bulgular

| # | Bulgu | Durum |
|---|---|---|
| 1 | Flip model sunumdan sonra GDI çizimi görünmüyor, CPU'ya dönüş donuk resim veriyordu | Düzeltildi, `3416a22` |
| 2 | Metin boyama yalnızca bazı programlarda vektörleşiyordu | Düzeltildi, `e2d0e19` |
| 3 | Winit, Windows'ta gizlenen pencereyi bildirmiyor. Bildirim alanına inen uygulama GPU'yu tutuyordu | Düzeltildi, `8a73449` |
| 4 | Hiçbir grafik API'si olmadan derleme lint'ten geçmiyordu | Düzeltildi, CI denetliyor |
| 5 | Sinyal yayını 1. turda tur 0'a göre yavaşlamıştı (290 → 414 µs) | Düzeltildi (283 µs) |
| 6 | Seçim satır konumuna bağlıydı, sıralama başka satırı seçili yapıyordu | Düzeltildi, `a73ec2c` |
| 7 | Boşluk tuşu ve yerleşim olayları uygulamaya geç veya hiç ulaşmıyordu | Düzeltildi, `262e720` |
| 8 | Boşta ölçen betik bırakma süresinden kısa bekliyor, simge durumunu yanlış ölçüyordu | Düzeltildi |
| 9 | Art arda bırakmada handle artışı | Çoğu NVIDIA kayıt kitaplığından, bkz. [25](25-remaining-problems.md) |
| 10 | Gölge satır içinde ebeveyn sınırında kesiliyor | Açık |

## Ölçerek elenenler

- 1. turda boyutlandırma gerilemesi: gürültü.
- Metni sürekli değişen pencerede sızıntı: dolan ve sabitlenen önbellek.
- Şablonların örneklerden 25 MiB fazla bellek kullanması: ilk koşunun yan etkisi. Tek tek ve ters sırada ölçünce ikisi de ~137 MiB.
