# 03 · GPU performansı

**Puan: 68/100.** Tek çizim çağrısı çok ucuz. Atlas yeniden yüklemesi ve kalıcı CPU'ya düşüş puanı indiriyor.

## 1. Yönetici özeti

- Çizim maliyeti ihmal edilebilir: 1080p'de 200 düğme 12–14 µs, 800 metin dörtgeni 22–37 µs GPU süresi.
- Sorun GPU'da değil, CPU'nun atlası her kaydırma karesinde yeniden yüklemesinde. OpenGL'de bu 11 fps demek.
- İçerik sınırı aşıldığında uygulama yalnızca stderr iletisiyle CPU moduna düşüyor ve uyku dönüşüne kadar orada kalıyor.

## 2. Mevcut durum

- Kare başına 1 geçiş, 1 boru hattı, 1 çizim çağrısı, örnek başına 72 bayt.
- Varsayılan sıra Windows'ta Vulkan, sonra diğerleri, sonra CPU. Düşük güç bağdaştırıcısı tercih ediliyor.
- GPU her karede ekranın tamamını çiziyor.

## 3. İncelenen sistemler ve dosyalar

- `crates/render/src/gpu.rs`, `crates/render/src/scene.wgsl`, `crates/desktop/src/host.rs`

## 4. Test ve ölçüm yöntemi

- GPU süresi: zaman damgası sorguları. Render aygıtı dışarı açılmadığı için projenin `scene.wgsl` dosyası ve aynı boru hattı durumu ayrı araçta (`gputime`) yeniden kuruldu. Swapchain ve birleştirme dahil değil.
- Kare aralığı ve CPU: `frames`, gerçek pencere, 240 Hz, FIFO.
- Windows `GPU Engine` sayacı Vulkan'da tutarsız (aynı işte 0,2–6,5 ms/kare) ve DX12'de sıfır döndü. `gpu_ms` sütunları ham veride duruyor ama hiçbir sonuçta kullanılmadı.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Arka uçlar, 1080p:

| Senaryo | Boyut | Kare/sn | Aralık p50 ms | p95 | p99 | Maks. | İş parç. CPU p50 ms | Yükleme MB | WS MiB | Ayr. VRAM | Commit |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| vulkan static 200 | 1920×1080 | 243 | 4,17 | 4,21 | 4,38 | 4,59 | 0,32 | 0,00 | 135 | 71 | 118 |
| vulkan counter 200 | 1920×1080 | 243 | 4,16 | 4,22 | 4,35 | 4,39 | 0,35 | 0,00 | 138 | 73 | 120 |
| vulkan scroll 8 | 1920×1080 | 242 | 4,15 | 4,31 | 4,42 | 4,48 | 1,17 | 1,07 | 136 | 71 | 118 |
| dx12 static 200 | 1920×1080 | 482 | 0,61 | 3,78 | 3,91 | 4,01 | 0,40 | 0,00 | 112 | 78 | 113 |
| dx12 counter 200 | 1920×1080 | 483 | 0,67 | 3,73 | 3,78 | 3,87 | 0,44 | 0,00 | 114 | 78 | 113 |
| dx12 scroll 8 | 1920×1080 | 211 | 4,50 | 5,52 | 6,08 | 7,09 | 3,57 | 1,07 | 151 | 78 | 155 |
| gl static 200 | 1920×1080 | 241 | 4,17 | 4,19 | 4,28 | 4,30 | 1,07 | 0,00 | 60 | 49 | 57 |
| gl counter 200 | 1920×1080 | 240 | 4,17 | 4,19 | 4,26 | 4,47 | 1,36 | 0,00 | 62 | 49 | 57 |
| gl scroll 8 | 1920×1080 | 11 | 87,48 | 124,99 | 142,61 | 143,11 | 81,19 | 0,98 | 66 | 60 | 68 |
| cpu static 200 | 1920×1080 | 489 | 2,48 | 3,60 | 3,73 | 3,84 | 0,59 | 0,00 | 26 | 0 | 0 |
| cpu counter 200 | 1920×1080 | 486 | 2,39 | 3,54 | 3,64 | 3,66 | 0,64 | 0,00 | 28 | 0 | 0 |
| cpu scroll 8 | 1920×1080 | 227 | 4,26 | 5,77 | 6,49 | 7,47 | 3,95 | 0,00 | 26 | 0 | 0 |

GPU geçiş süresi (RTX 4060):

| Arka uç / senaryo | n | Boyut | Örnek | Ort. µs | p50 µs | p95 µs | p99 µs | Maks. µs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| VULKAN buttons | 200 | 1280×720 | 200 | 15,4 | 15,4 | 16,2 | 16,3 | 16,3 |
| VULKAN text_quads | 800 | 1280×720 | 200 | 40,5 | 40,9 | 41,0 | 41,0 | 45,1 |
| VULKAN small_quads | 10000 | 1280×720 | 200 | 48,5 | 48,1 | 49,2 | 49,2 | 49,2 |
| VULKAN overdraw | 1 | 1280×720 | 200 | 16,6 | 16,4 | 17,3 | 17,4 | 17,4 |
| VULKAN overdraw | 10 | 1280×720 | 200 | 149,3 | 149,5 | 149,5 | 149,5 | 150,5 |
| VULKAN overdraw | 50 | 1280×720 | 200 | 676,5 | 660,5 | 734,2 | 735,2 | 735,2 |
| VULKAN buttons | 200 | 1920×1080 | 200 | 14,4 | 14,3 | 15,1 | 15,2 | 15,2 |
| VULKAN text_quads | 800 | 1920×1080 | 200 | 36,8 | 36,9 | 36,9 | 37,7 | 37,8 |
| VULKAN small_quads | 10000 | 1920×1080 | 200 | 43,4 | 43,0 | 44,0 | 44,0 | 44,0 |
| VULKAN small_quads | 100000 | 1920×1080 | 200 | 392,0 | 392,2 | 392,2 | 393,0 | 393,2 |
| VULKAN overdraw | 1 | 1920×1080 | 200 | 31,8 | 31,7 | 32,6 | 32,6 | 32,8 |
| VULKAN overdraw | 10 | 1920×1080 | 200 | 298,9 | 299,0 | 299,0 | 299,9 | 300,0 |
| VULKAN overdraw | 50 | 1920×1080 | 200 | 1 492,9 | 1 483,8 | 1 651,5 | 1 651,7 | 1 652,7 |
| VULKAN buttons | 200 | 2560×1440 | 200 | 14,8 | 14,3 | 15,4 | 15,4 | 15,4 |
| VULKAN text_quads | 800 | 2560×1440 | 200 | 37,3 | 36,9 | 37,9 | 37,9 | 37,9 |
| VULKAN small_quads | 10000 | 2560×1440 | 200 | 44,1 | 44,0 | 44,9 | 44,9 | 45,0 |
| VULKAN overdraw | 1 | 2560×1440 | 200 | 55,3 | 55,3 | 56,1 | 56,2 | 56,3 |
| VULKAN overdraw | 10 | 2560×1440 | 200 | 529,3 | 529,4 | 529,4 | 530,3 | 533,5 |
| VULKAN overdraw | 50 | 2560×1440 | 200 | 2 657,0 | 2 633,7 | 2 801,6 | 2 975,7 | 2 980,9 |
| VULKAN buttons | 200 | 3840×2160 | 200 | 17,1 | 17,3 | 17,4 | 17,4 | 17,4 |
| VULKAN text_quads | 800 | 3840×2160 | 200 | 39,8 | 39,9 | 39,9 | 39,9 | 39,9 |
| VULKAN small_quads | 10000 | 3840×2160 | 200 | 47,5 | 47,1 | 48,1 | 48,1 | 48,1 |
| VULKAN overdraw | 1 | 3840×2160 | 200 | 123,2 | 122,9 | 123,9 | 123,9 | 123,9 |
| VULKAN overdraw | 10 | 3840×2160 | 200 | 1 194,5 | 1 187,8 | 1 188,9 | 1 356,8 | 1 373,0 |
| VULKAN overdraw | 50 | 3840×2160 | 200 | 5 989,6 | 5 925,9 | 6 267,9 | 6 327,3 | 6 607,9 |
| DX12 buttons | 200 | 1280×720 | 200 | 12,0 | 12,3 | 12,3 | 12,3 | 16,4 |
| DX12 text_quads | 800 | 1280×720 | 200 | 21,6 | 21,5 | 22,5 | 22,5 | 22,5 |
| DX12 small_quads | 10000 | 1280×720 | 200 | 40,3 | 39,9 | 41,0 | 41,0 | 41,0 |
| DX12 overdraw | 1 | 1280×720 | 200 | 12,8 | 13,3 | 13,3 | 13,3 | 13,3 |
| DX12 overdraw | 10 | 1280×720 | 200 | 116,5 | 116,7 | 116,7 | 116,7 | 121,9 |
| DX12 overdraw | 50 | 1280×720 | 200 | 574,7 | 574,5 | 575,5 | 575,5 | 580,6 |
| DX12 buttons | 200 | 1920×1080 | 200 | 12,1 | 12,3 | 12,3 | 12,3 | 19,5 |
| DX12 text_quads | 800 | 1920×1080 | 200 | 21,7 | 21,5 | 22,5 | 22,5 | 22,5 |
| DX12 small_quads | 10000 | 1920×1080 | 200 | 39,9 | 39,9 | 39,9 | 39,9 | 48,1 |
| DX12 small_quads | 100000 | 1920×1080 | 200 | 364,6 | 364,5 | 364,5 | 365,6 | 372,7 |
| DX12 overdraw | 1 | 1920×1080 | 200 | 27,6 | 27,6 | 27,6 | 27,6 | 30,7 |
| DX12 overdraw | 10 | 1920×1080 | 200 | 259,5 | 259,1 | 260,1 | 260,1 | 261,1 |
| DX12 overdraw | 50 | 1920×1080 | 200 | 1 294,8 | 1 287,2 | 1 295,4 | 1 457,2 | 1 468,4 |
| DX12 buttons | 200 | 2560×1440 | 200 | 12,8 | 12,3 | 13,3 | 13,3 | 13,3 |
| DX12 text_quads | 800 | 2560×1440 | 200 | 21,7 | 21,5 | 22,5 | 22,5 | 24,6 |
| DX12 small_quads | 10000 | 2560×1440 | 200 | 40,1 | 39,9 | 41,0 | 41,0 | 48,1 |
| DX12 overdraw | 1 | 2560×1440 | 200 | 48,4 | 48,1 | 49,2 | 49,2 | 49,2 |
| DX12 overdraw | 10 | 2560×1440 | 200 | 459,6 | 459,8 | 459,8 | 463,9 | 466,9 |
| DX12 overdraw | 50 | 2560×1440 | 200 | 2 301,3 | 2 285,6 | 2 446,3 | 2 628,6 | 2 635,8 |
| DX12 buttons | 200 | 3840×2160 | 200 | 15,0 | 15,4 | 15,4 | 15,4 | 15,4 |
| DX12 text_quads | 800 | 3840×2160 | 200 | 23,9 | 23,6 | 24,6 | 24,6 | 24,6 |
| DX12 small_quads | 10000 | 3840×2160 | 200 | 41,8 | 42,0 | 42,0 | 42,0 | 42,0 |
| DX12 overdraw | 1 | 3840×2160 | 200 | 107,9 | 107,5 | 108,5 | 108,5 | 110,6 |
| DX12 overdraw | 10 | 3840×2160 | 200 | 1 031,2 | 1 031,2 | 1 032,2 | 1 032,2 | 1 032,2 |
| DX12 overdraw | 50 | 3840×2160 | 200 | 5 281,1 | 5 228,5 | 5 554,2 | 5 713,9 | 5 751,8 |

Sınır aşımı denemeleri:

```text
['controls', '500'] vram 81.4 ws 183.1 exit 0 []
['controls', '2000'] vram 81.4 ws 137.5 exit 0 []
['controls', '4000'] vram 81.4 ws 138.8 exit 0 []
['editor', '200'] vram 34.4 ws 130.0 exit 0 []
['editor', '440'] vram 34.4 ws 130.1 exit 0 []
['editor', '512'] vram 0.0 ws 112.6 exit 0 ['GPU presentation failed, trying a fresh device: scene exceeds GPU budget', 'GPU presentation failed, trying CPU: scene exceeds GPU budget']
```

Ham veri: [frames-backends.csv](benchmark-data/raw/frames-backends.csv), [frames-resolution.csv](benchmark-data/raw/frames-resolution.csv), [frames-elements.csv](benchmark-data/raw/frames-elements.csv), [frames-limits.csv](benchmark-data/raw/frames-limits.csv), [gpu-timestamps.csv](benchmark-data/raw/gpu-timestamps.csv), [fallback.txt](benchmark-data/raw/fallback.txt).

## 6. Güçlü yönler

- Toplu çizim ideal düzeyde: durum değişimi yok.
- Değişmeyen karede yükleme sıfır bayt.
- Atlas küçültme politikası salınımı engelliyor. Aygıt yok etme sonrası kurtarma DX12 ve Vulkan'da geçti.
- 50 katman tam ekran saydam 4K'da bile 5,2–5,9 ms.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [GPU-01](#gpu-01) | P1 | Kaydırma tüm glif atlasını her karede yeniden yüklüyor | Ölçülmüş |
| [GPU-02](#gpu-02) | P1 | Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | Ölçülmüş |
| [GPU-03](#gpu-03) | P3 | DX12'de kare aralıkları düzensiz | Ölçülmüş (neden hipotez) |
| [GPU-04](#gpu-04) | P4 | Örnek verisi kareye özgü ekran boyutunu her dörtgende tekrarlıyor | Statik |
| [REN-04](05-rendering-architecture.md#ren-04) | P3 | Hasar tek birleşik dikdörtgen, GPU'da hiç kullanılmıyor | Statik + ölçülmüş |
| [CPU-01](01-cpu-performance.md#cpu-01) | P1 | Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor | Ölçülmüş |
| [PLT-01](17-platform-compatibility.md#plt-01) | P1 | Windows 11 + NVIDIA dışında grafik doğrulaması yok | Statik + ölçülmüş |

<a id="gpu-01"></a>
### GPU-01 · Kaydırma tüm glif atlasını her karede yeniden yüklüyor

- **Önem:** P1 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/render/src/gpu.rs:212](../../../crates/render/src/gpu.rs#L212), [crates/render/src/gpu.rs:238](../../../crates/render/src/gpu.rs#L238)
- **Açıklama:** Atlas yerleşimi her karede sahne sırasına göre baştan yapılıyor. Bir satır girip çıkınca sonraki bütün görüntülerin konumu değişiyor ve hepsi yeniden yükleniyor.
- **Yeniden üretim:** `frames BACKEND scroll 8 400 1920 1080 1`, statik kareyle karşılaştır.
- **Kanıt:** 8 sütunlu tabloda kare başına 1.067.572 bayt yükleme. İş parçacığı CPU p50, statik → kaydırma: Vulkan 0,32 → 1,17 ms, DX12 0,40 → 3,57 ms, OpenGL 1,07 → 81 ms (11 fps). 4K@%200'de 3,5–5,7 MB/kare, p99 9 ms.
- **Etkilenen:** Tüm GPU arka uçları. OpenGL'de kullanılamaz düzeyde

<a id="gpu-02"></a>
### GPU-02 · Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor

- **Önem:** P1 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/render/src/gpu.rs:223](../../../crates/render/src/gpu.rs#L223), [crates/render/src/gpu.rs:398](../../../crates/render/src/gpu.rs#L398), [crates/desktop/src/host.rs:77](../../../crates/desktop/src/host.rs#L77)
- **Açıklama:** Atlas dolması, 4096 pikselden geniş metin görüntüsü ve yüzey zaman aşımı `present` hatası olarak dönüyor. Host her hatada aygıtı yeniden kuruyor, tekrar başarısız olunca uyku dönüşüne kadar CPU'da kalıyor. Zaman aşımı kolu yalnızca kod incelemesidir.
- **Yeniden üretim:** `app editor 512` (odaklı alan, 512 geniş karakter) veya `frames vulkan labels 1200 60 1920 1080 1`.
- **Kanıt:** Gerçek uygulamada stderr: "GPU presentation failed, trying CPU: scene exceeds GPU budget", VRAM 0. Atlas dolması 1080p'de 800 ile 1200, 4K@%200'de 150 ile 250 benzersiz 300–512 px'lik etiket arasında; 4K@%200 16 sütunlu tablo 19. karede doldu. En kötü durumda 123 karakterlik satır %200 ölçekte yeterli.
- **Etkilenen:** Tüm GPU arka uçları. Yüksek DPI'da daha erken

<a id="gpu-03"></a>
### GPU-03 · DX12'de kare aralıkları düzensiz

- **Önem:** P3 · **Tür:** Ölçülmüş (neden hipotez) · **Güven:** Orta
- **Konum:** [crates/render/src/gpu.rs:100](../../../crates/render/src/gpu.rs#L100)
- **Açıklama:** Sürekli yeniden çizimde 240 Hz ekranda yaklaşık 480 kare/sn sunuluyor, aralıklar iki uçlu.
- **Yeniden üretim:** `frames dx12 static 200 400 1920 1080 1`.
- **Kanıt:** DX12 aralık p50 0,61 ms, p99 3,91 ms. Vulkan p50 4,17, p99 4,38 ms.
- **Etkilenen:** Windows DX12

<a id="gpu-04"></a>
### GPU-04 · Örnek verisi kareye özgü ekran boyutunu her dörtgende tekrarlıyor

- **Önem:** P4 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/render/src/gpu.rs:411](../../../crates/render/src/gpu.rs#L411)
- **Açıklama:** 72 baytın 8 baytı bütün örneklerde aynı olan sahne boyutu.
- **Yeniden üretim:** Kod incelemesi.
- **Kanıt:** 10k dörtgende yalnızca 80 KB. GPU süresi 10k dörtgende 43 µs.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **GPU-01:** Yerleşim kalıcı değil. `begin()` konumları sıfırlıyor, değişmemiş görüntü ancak aynı konuma denk gelirse korunuyor.
- **GPU-02:** `Result<_, String>` hata türü nedenleri ayırmıyor. Atlas tek doku ve en çok 4096×4096. Odaklı metin alanı satırın tamamını tek görüntü olarak çiziyor.
- **GPU-03:** Doğrulanmadı. Olası etken DXGI FIFO kuyruğu ile çerçeve gecikmesi ayarı.
- **GPU-04:** Uniform veya push sabiti yerine köşe verisi.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **GPU-01:** Kareler arası kalıcı raf ayırıcı: yalnızca yeni görüntüyü yükle, yer kalmayınca sıkıştır.
- **GPU-02:** Tipli hata (kayıp aygıt / içerik sınırı / geçici). Geniş metni karolara böl, atlas dolunca ek sayfa kullan. CPU'ya düşüşü yalnızca aygıt hatasında yap ve geri dönüş dene.
- **GPU-03:** PresentMon/ETW ile sunum modunu doğrula, sonra kare gecikmesini ayarla.
- **GPU-04:** Uniform tampon.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **GPU-01:** Ölçülmüş üst sınır (statik karenin maliyeti): Vulkan 0,85 ms, DX12 3,2 ms, OpenGL 80 ms/kare CPU.
- **GPU-02:** Doğruluk ve kararlılık kazancı. Ölçülmüş sonuç: 4K kaydırmada GPU 1,3 ms yerine CPU 9 ms.
- **GPU-03:** Belirsiz. Olay güdümlü kullanımda etkisi küçük olabilir.
- **GPU-04:** Ölçülebilir kazanç beklenmiyor. Mikro optimizasyon.

## 11. Uygulama zorluğu

- **GPU-01:** Orta
- **GPU-02:** Orta
- **GPU-03:** Orta
- **GPU-04:** Düşük

## 12. Değişiklik riskleri

- **GPU-01:** Parçalanma, bayat konum hatası. Yedek atlas mantığı ve soak testleri yeniden doğrulanmalı.
- **GPU-02:** Çok sayfalı atlas çizim sırasını ve tek çizim çağrısını etkiler. Geri dönüş döngüsü titreşim yaratabilir.
- **GPU-03:** Gecikme veya verim değişebilir.
- **GPU-04:** Gereksiz karmaşıklık.

## 13. Önceliklendirilmiş öneriler

1. **P1** GPU-01: Kaydırma tüm glif atlasını her karede yeniden yüklüyor
2. **P1** GPU-02: Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor
3. **P1** [CPU-01](01-cpu-performance.md#cpu-01): Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor
4. **P1** [PLT-01](17-platform-compatibility.md#plt-01): Windows 11 + NVIDIA dışında grafik doğrulaması yok
5. **P3** GPU-03: DX12'de kare aralıkları düzensiz
6. **P3** [REN-04](05-rendering-architecture.md#ren-04): Hasar tek birleşik dikdörtgen, GPU'da hiç kullanılmıyor
7. **P4** GPU-04: Örnek verisi kareye özgü ekran boyutunu her dörtgende tekrarlıyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Entegre GPU, AMD ve Intel. RTX 4060 sonuçları bunlara taşınamaz.
- DX12 kare düzensizliğinin nedeni.
- Sürücü zaman aşımı (TDR) ve düşük VRAM durumu tetiklenmedi.

## 15. Genel değerlendirme

GPU tasarımı basit ve hızlı. Öncelik gölgelendirici değil, kalıcı atlas yerleşimi (GPU-01) ve doğru hata ayrımıdır (GPU-02).
