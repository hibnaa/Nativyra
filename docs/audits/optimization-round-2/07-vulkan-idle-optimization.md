# 07 · Vulkan boşta çalışma

## Başlangıç durumu

Boşta Vulkan penceresi saniyede ~230 kez uyanıyordu. Uygulama kare çizmiyor. Uyanan iş parçacıkları sürücüye ait.

## Ölçümler (200 kontrol, 8 s)

| Durum | Tur 0 | Tur 1 | Tur 2 |
|---|---:|---:|---:|
| Vulkan görünür: uyanma/s | 245,5 | 227,7 | 227,9 |
| Vulkan görünür: CPU ms/s | 1,18 | 1,08 | 1,09 |
| DX12 görünür: uyanma/s | 88,7 | 86,9 | 87,7 |
| CPU görünür: uyanma/s | 0,1 | 0,1 | 0,1 |
| **`Adaptive` görünür** | – | – | **0,1** |
| **Vulkan simge durumunda** | 155,0 | 152,0 | **0,2** |
| **Vulkan gizli** | 152,9 | 152,3 | **0,2** |

## Çözüm

Aygıt ve swapchain yaşadığı sürece sürücünün iş parçacıkları uyanıyor. Tek etkili yol onları bırakmak. Gizli pencerede bu her zaman yapılıyor, görünür pencerede `Renderer::Adaptive` seçilirse.

`Adaptive` CPU ile başlar, çizim CPU'yu uzun süre meşgul edince GPU'yu yükler, 5–10 s sakinlikten sonra bırakır. Dokuz yoğunluk denemesinin dokuzunda VRAM 49,5 → 0 MiB oldu ve sonda saniyede 0 uyanma ölçüldü, pencere geçişte yalnızca kendi renklerini gösterdi.

## Çözülmeyen

`Auto` ile **görünür** pencere hâlâ ~228 kez uyanıyor. Seçenekler:

1. `Adaptive`'i varsayılan yapmak. Boşta maliyeti sıfırlar, ilk yoğun çizimde GPU'nun yüklenmesi sırasında CPU çizer. Davranış değişikliği olduğu için proje sahibine soruluyor.
2. Windows'ta DX12'yi öne almak: 88 uyanma, ama iki kat VRAM. Önerilmiyor.

## Doğrulanmayan

Başka sürücülerde (AMD, Intel) uyanma sayısı bilinmiyor.
