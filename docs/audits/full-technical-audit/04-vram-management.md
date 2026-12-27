# 04 · VRAM yönetimi

**Puan: 60/100.** Sahne verisi küçük, swapchain ve sürücü payı büyük, metin biçimi verimsiz.

## 1. Yönetici özeti

- 1080p'de Vulkan 73 MiB ayrılmış, 120 MiB commit. 800×600 pencerede 33–39 / 79–86 MiB.
- Framework'ün kendi istediği başlangıç verisi 0,15 MiB. Gerisi swapchain ve sürücü.
- Atlas en çok 4096×4096 tek sayfa (64 MiB RGBA). Aşılınca GPU modu kaybediliyor.

## 2. Mevcut durum

- Tek RGBA8 atlas, raf yerleşimi, en az 512 genişlik. 4 MiB ve üstü atlas dört kattan fazla boşsa küçülüyor.
- Vulkan'da büyük atlas değişmeden önce GPU'nun bitmesi bekleniyor, böylece eski ve yeni doku birlikte yaşamıyor.

## 3. İncelenen sistemler ve dosyalar

- `crates/render/src/gpu.rs` (`AtlasLayout`, `AtlasPolicy`, `Renderer::draw`)

## 4. Test ve ölçüm yöntemi

- WDDM `GPU Process Memory` sayaçları. Bunlar taahhüt ve yerleşimi gösterir, gerçek kullanım değildir ve toplanmamalıdır.
- Çözünürlük, ölçek ve sahne matrisi `frames` ile.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

| Senaryo | Boyut | Kare/sn | Aralık p50 ms | p95 | p99 | Maks. | İş parç. CPU p50 ms | Yükleme MB | WS MiB | Ayr. VRAM | Commit |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| vulkan static 200 | 1280×720 | 244 | 4,17 | 4,35 | 4,40 | 4,44 | 0,47 | 0,00 | 136 | 49 | 97 |
| vulkan scroll 6 | 1280×720 | 244 | 4,17 | 4,39 | 4,47 | 4,50 | 0,84 | 0,49 | 139 | 47 | 95 |
| vulkan static 200 | 1920×1080 | 245 | 4,17 | 4,22 | 4,38 | 4,41 | 0,32 | 0,00 | 136 | 73 | 120 |
| vulkan scroll 6 | 1920×1080 | 244 | 4,16 | 4,28 | 4,49 | 4,65 | 0,98 | 0,75 | 139 | 71 | 118 |
| vulkan static 200 | 2560×1440 | 245 | 4,16 | 4,22 | 4,41 | 4,46 | 0,31 | 0,00 | 135 | 106 | 153 |
| vulkan scroll 6 | 2560×1440 | 244 | 4,15 | 4,32 | 4,47 | 4,95 | 1,15 | 1,01 | 140 | 104 | 151 |
| vulkan static 200 | 3840×2160 | 244 | 4,16 | 4,22 | 4,33 | 4,39 | 0,31 | 0,00 | 140 | 206 | 254 |
| vulkan scroll 6 | 3840×2160 | 244 | 4,16 | 4,35 | 4,65 | 5,10 | 1,10 | 2,88 | 137 | 196 | 244 |
| cpu static 200 | 1280×720 | 1 008 | 0,95 | 2,04 | 2,12 | 2,16 | 0,32 | 0,00 | 22 | 0 | 0 |
| cpu scroll 6 | 1280×720 | 497 | 2,00 | 2,43 | 2,70 | 2,77 | 1,75 | 0,00 | 25 | 0 | 0 |
| cpu static 200 | 1920×1080 | 586 | 2,13 | 2,89 | 3,04 | 3,17 | 0,53 | 0,00 | 26 | 0 | 0 |
| cpu scroll 6 | 1920×1080 | 244 | 4,17 | 4,19 | 4,57 | 4,75 | 2,78 | 0,00 | 30 | 0 | 0 |
| cpu static 200 | 2560×1440 | 586 | 2,15 | 2,93 | 2,96 | 3,10 | 0,53 | 0,00 | 32 | 0 | 0 |
| cpu scroll 6 | 2560×1440 | 241 | 4,16 | 4,22 | 4,53 | 4,71 | 3,61 | 0,00 | 37 | 0 | 0 |
| cpu static 200 | 3840×2160 | 587 | 2,17 | 2,92 | 2,95 | 3,03 | 0,53 | 0,00 | 55 | 0 | 0 |
| cpu scroll 6 | 3840×2160 | 109 | 9,16 | 10,22 | 12,63 | 13,63 | 8,96 | 0,00 | 51 | 0 | 0 |

Ham veri: [frames-resolution.csv](benchmark-data/raw/frames-resolution.csv), [frames-elements.csv](benchmark-data/raw/frames-elements.csv), [soak-dx12.csv](benchmark-data/raw/soak-dx12.csv), [soak-vulkan.csv](benchmark-data/raw/soak-vulkan.csv), [longrun.csv](benchmark-data/raw/longrun.csv).

## 6. Güçlü yönler

- 100 s soak: DX12 commit 95,8 MB, Vulkan 42,7 MB'de sabit.
- Yeniden boyutlandırma sonrası bellek küçülüyor: 1094×614'e inen koşuda commit 90 MiB.
- İki pencere (iki süreç) aynı ayrı maliyeti ödüyor, sızıntı yok.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [VRAM-01](#vram-01) | P2 | Tek renkli metin, renge göre ayrı RGBA bitmap olarak saklanıyor | Statik + ölçülmüş |
| [VRAM-02](#vram-02) | P3 | VRAM'in ana gideri swapchain ve sürücü, sahne verisi değil | Ölçülmüş |
| [VRAM-03](#vram-03) | P4 | Örnek tamponu tam boyda büyüyor ve hiç küçülmüyor | Statik |
| [GPU-01](03-gpu-performance.md#gpu-01) | P1 | Kaydırma tüm glif atlasını her karede yeniden yüklüyor | Ölçülmüş |
| [GPU-02](03-gpu-performance.md#gpu-02) | P1 | Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | Ölçülmüş |

<a id="vram-01"></a>
### VRAM-01 · Tek renkli metin, renge göre ayrı RGBA bitmap olarak saklanıyor

- **Önem:** P2 · **Tür:** Statik + ölçülmüş · **Güven:** Orta
- **Konum:** [crates/render/src/text.rs:10](../../../crates/render/src/text.rs#L10), [crates/render/src/gpu.rs:552](../../../crates/render/src/gpu.rs#L552)
- **Açıklama:** Aynı etiketin her rengi ayrı bitmap ve atlas alanı kaplıyor. Tema değişimi her metni yeniden rasterliyor.
- **Yeniden üretim:** Kod incelemesi ve atlas yükleme sayacı.
- **Kanıt:** Piksel başına 4 bayt, kapsama için 1 bayt yeterli. 4K 12 sütunlu tabloda 5,7 MB/kare yükleniyor.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="vram-02"></a>
### VRAM-02 · VRAM'in ana gideri swapchain ve sürücü, sahne verisi değil

- **Önem:** P3 · **Tür:** Ölçülmüş · **Güven:** Orta
- **Konum:** [crates/render/src/gpu.rs:135](../../../crates/render/src/gpu.rs#L135)
- **Açıklama:** Atlas ve köşe tamponu yaklaşık 0,15 MiB iken Vulkan yüzey kurulumu commit değerini yaklaşık 41 MiB artırıyor.
- **Yeniden üretim:** `tests/windows_memory.py`, `frames` çözünürlük matrisi.
- **Kanıt:** Ayrılmış VRAM (Vulkan): 720p 49, 1080p 73, 1440p 106, 4K 206 MiB. Toplam commit 4K'da 254 MiB.
- **Etkilenen:** Vulkan ve DX12

<a id="vram-03"></a>
### VRAM-03 · Örnek tamponu tam boyda büyüyor ve hiç küçülmüyor

- **Önem:** P4 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/render/src/gpu.rs:571](../../../crates/render/src/gpu.rs#L571)
- **Açıklama:** Kademeli büyüyen sahnede her büyüme yeni tampon ayırıyor.
- **Yeniden üretim:** Kod incelemesi, `frames quads 100000`.
- **Kanıt:** 100k dörtgen 7,2 MB kalıcı tampon.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **VRAM-01:** Renk hem anahtarın hem piksellerin parçası. Maske atlası yok.
- **VRAM-02:** Swapchain görüntüleri ve sürücü ayırmaları. Pay ayrımı bu araçlarla yapılamıyor.
- **VRAM-03:** Geometrik büyüme ve küçülme politikası yok.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **VRAM-01:** Gri kapsama maskesi (R8) ve gölgelendiricide renk. Renkli emoji ayrı RGBA sayfada.
- **VRAM-02:** Görüntü sayısını ve gecikmeyi ölçerek azalt. Gizli pencerede yüzeyi bırak.
- **VRAM-03:** İkinin kuvvetine yuvarla.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **VRAM-01:** Tahmin: metin atlası, önbellek ve yükleme baytlarında yaklaşık 4 kat azalma. GPU-01 ve CPU-01 ile toplanmamalı.
- **VRAM-02:** Tahmin: 4K'da bir swapchain görüntüsü başına yaklaşık 32 MiB.
- **VRAM-03:** Küçük.

## 11. Uygulama zorluğu

- **VRAM-01:** Orta
- **VRAM-02:** Orta
- **VRAM-03:** Düşük

## 12. Değişiklik riskleri

- **VRAM-01:** Gölgelendirici ve CPU yolu değişir, renkli gliflerde ayrım gerekir.
- **VRAM-02:** Kare temposu bozulabilir.
- **VRAM-03:** Yok denecek kadar az.

## 13. Önceliklendirilmiş öneriler

1. **P1** [GPU-01](03-gpu-performance.md#gpu-01): Kaydırma tüm glif atlasını her karede yeniden yüklüyor
2. **P1** [GPU-02](03-gpu-performance.md#gpu-02): Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor
3. **P2** VRAM-01: Tek renkli metin, renge göre ayrı RGBA bitmap olarak saklanıyor
4. **P3** VRAM-02: VRAM'in ana gideri swapchain ve sürücü, sahne verisi değil
5. **P4** VRAM-03: Örnek tamponu tam boyda büyüyor ve hiç küçülmüyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Swapchain görüntüleri ile sürücü iç ayırmalarının payı.
- Süreç içi çoklu pencere (özellik yok).
- Entegre GPU'da paylaşılan bellek davranışı.

## 15. Genel değerlendirme

Sızıntı yok ve sahne verisi küçük. En anlamlı kazanç metni tek kanallı maskeye çevirmek (VRAM-01), bu aynı zamanda atlas dolmasını geciktirir.
