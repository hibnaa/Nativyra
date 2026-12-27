# 05 · GPU

## Ölçümler (1080p, 300 kare, 3 koşunun medyanı)

| Yük | Ölçüm | Tur 0 | Tur 1 | Tur 2 |
|---|---|---:|---:|---:|
| Vulkan, 200 kontrol | Kare/s | 243 | 243 | 242 |
| | Aralık p95 / p99 / maks, ms | 4,21 / 4,35 / 4,45 | 4,21 / 4,38 / 4,41 | 4,21 / 4,25 / 4,35 |
| | İş parçacığı CPU, ms | 0,320 | 0,309 | 0,299 |
| Vulkan, kaydırma | İş parçacığı CPU, ms | 1,19 | 0,486 | 0,467 |
| | Yükleme, bayt/kare | 1,02 M | 5.860 | 5.860 |
| Vulkan, boyutlandırma | Kare/s | 117 | 126 | 126 |
| DX12, kaydırma | Kare/s | 212 | 241 | 241 |
| | İş parçacığı CPU, ms | 3,54 | 0,695 | 0,677 |

240 Hz ekranda hız zaten ekranla sınırlı. Bu turda GPU çiziminin kendisi değişmedi, küçük CPU farkları sahneden geliyor.

## Sorun ve kök neden

Aygıt kaybında veya sahne sınırında CPU'ya geçilince ekran donuyordu. Ekran pikseli okuyan bir program, Vulkan ve DX12'de flip model swapchain sunulmuş pencerede GDI çiziminin bir daha görünmediğini gösterdi. Swapchain'i silmek yetmiyor.

## Değişiklik

GPU, [canvas.rs](../../../crates/platform/src/canvas.rs) içindeki alt pencereye çiziyor. Alt pencere kaldırılınca CPU resmi görünüyor. Bu aynı zamanda şunları mümkün kıldı:

- Sürücü yüklenirken ilk kareleri CPU çiziyor.
- Gizli pencere GPU'yu bırakıyor.
- `Renderer::Adaptive` iki yöne geçebiliyor.

## Testler

`hardware_recovery` 30 geçiş yapıyor, iki arka uçta geçti. En yavaş bırakma 52 ms. GPU testleri (13 adet) Vulkan, DX12 ve GL'de geçti.

## Yan etkiler

- Pencere başına bir alt pencere. Fareyi geçirir, erişilebilirlik ağacında görünmez.
- Bırakma 47–52 ms sürüyor ve arayüz iş parçacığında. Yalnızca gizliyken veya sakinken yapılıyor.
- Yalnızca Windows. Diğer sistemler eski davranışta.
