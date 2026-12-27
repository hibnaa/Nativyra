# Yönetici özeti

Ölçümler: 27 Aralık 2026, Windows 11 Pro 26300, Ryzen 5 5600, RTX 4060 (621.47), 1080p 240 Hz.
Üç durum aynı makinede sırayla ve tekrarlanarak ölçüldü: **tur 0** = `082bcc0`, **tur 1** = `9aa89f0`, **tur 2** = `feature/data-grid`.

## En önemli sonuçlar

| Ölçüm | Tur 0 | Tur 1 | Tur 2 | Tur 1 → 2 |
|---|---:|---:|---:|---:|
| GPU penceresinde ilk doğru içerik, p50 | 495 ms | 481 ms | 308 ms | −%36 |
| Gizli veya simge durumunda VRAM (5 s sonra) | 32,4 MiB | 23,1 MiB | 0 | −%100 |
| Gizli veya simge durumunda uyanma | 153/s | 152/s | 0,2/s | −%99,9 |
| Aynı durumda özel bellek | 150 MiB | 137 MiB | 46 MiB | −%66 |
| 1600 etiketli sahne, p50 | 23,6 ms | 0,266 ms | 0,212 ms | −%20 |
| Aynı sahnede tahsis | 54.535 | 1.621 | 12 | −%99 |
| CPU'da 1000 etiket boyama, 1080p | 18,0 ms | 2,66 ms | 1,28 ms | −%52 |
| Kısaltılan 140 etiket (sığdırma) | 1.804 µs | 46,6 µs | 27,4 µs | −%41 |
| Tuş → ekran p50 / p99, Vulkan | 4,51 / 4,71 ms | 4,52 / 4,73 ms | 4,50 / 4,71 ms | değişmedi |

## Eklenenler

- **Tablo:** çoklu seçim, yatay kaydırma, sütun genişletme, yerinde düzenleme, değişken satır yüksekliği. 1 milyon satırda bir satır kaydırmak 5,5 µs.
- **`Renderer::Adaptive`:** az şey değişirken CPU, yoğun çizimde GPU. Boşta 4,8 MiB özel bellek, 0 VRAM, neredeyse 0 uyanma. Seçmeli, varsayılan `Auto` kaldı.
- **Araçlar:** arayüz inspector'ı, 8 proje şablonu, tek komutluk benchmark, CI'da tahsis kapısı, görsel gerileme testi, başka bilgisayarlar için taşınabilir grafik denetimi.

## Düzeltilen hatalar

- Aygıt kaybından sonra CPU'ya geçen pencere donuk bir resim gösteriyordu. Windows, flip model swapchain sunulmuş pencerede GDI çizimini bir daha göstermiyor. Artık GPU ayrı bir alt pencereye çiziyor.
- Metin boyama döngüsü benchmark'ta vektörleşiyor, pencereli programlarda vektörleşmiyordu (1000 etiket: 2,59 ms).

## Bedeller

- Liste kaydırma 1,6 µs yerine 1,9–2,1 µs, 2 yerine 7 tahsis.
- 1.000–10.000 kontrollü ağacı kurmak ve tek tek silmek yaklaşık %10 yavaşladı.
- GPU'yu geri isteyen pencere sürücünün bıraktığı belleği tamamen geri vermiyor. Ayrıntı [25](25-remaining-problems.md).

## Çözülmeyen en önemli konu

**Görünür** bir Vulkan penceresi boşta hâlâ saniyede ~228 kez uyanıyor. Uyanan iş parçacıkları NVIDIA sürücüsünün. `Adaptive` bunu çözüyor ama varsayılan değil: davranış değişikliği olduğu için karar proje sahibinin.
