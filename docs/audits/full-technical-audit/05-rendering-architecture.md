# 05 · Render mimarisi

**Puan: 58/100.** Sade ve tutarlı iki arka uç. İlkel kümesi dar, artımlı boyamada bir hata var.

## 1. Yönetici özeti

- Akış: retained kontroller → her karede tam `Scene` (dolgu ve görüntü listesi) → GPU örnek çizimi veya CPU boyaması.
- GPU ve CPU çıktısı aynı sahneden geliyor ve piksel karşılaştırma testi DX12 ve Vulkan'da geçti.
- Modelin gücü sadeliği, zayıflığı ise ilkel azlığı ve sahne düzeyinde önbellek olmaması.

## 2. Mevcut durum

- Kontrol ağacı retained, görüntü listesi her karede yeniden üretiliyor.
- Kırpma dikdörtgen. Maske, katman ve grup saydamlığı yok.
- Kenar yumuşatma analitik (yuvarlak köşe), MSAA yok.
- Arka uçlar: wgpu üzerinden Vulkan, DX12, OpenGL, Metal ve softbuffer ile CPU.

## 3. İncelenen sistemler ve dosyalar

- `crates/render/src/lib.rs`, `gpu.rs`, `text.rs`, `scene.wgsl`, `crates/ui/src/paint.rs`, `crates/desktop/src/host.rs` (`Backend`)

## 4. Test ve ölçüm yöntemi

- Kod okuması.
- Tam ve artımlı boyamayı karşılaştıran fuzz: 120 tohum, 7.200 kare.
- Projenin `hardware_readback` ve `hardware_recovery` testleri iki arka uçta.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Doğruluk denemeleri:

| sonuç | probe | detail |
|---|---|---|
| DEFECT | modal_open_leaves_stale_hover_pixels | 11764 stale pixels under damage painting |
| DEFECT | paste_with_newline | insert accepted=false; field="" |
| DEFECT | paste_over_512_bytes | insert accepted=false; field length=0 |
| DEFECT | default_label_keeps_readable_size | 14 px text in 80 px wide label is drawn 6 px tall |
| INFO | editor_chars_until_atlas_width_limit | scale=1 worst_case_m=Some(245) prose=Some(470) |
| INFO | editor_chars_until_atlas_width_limit | scale=1.5 worst_case_m=Some(164) prose=Some(314) |
| INFO | editor_chars_until_atlas_width_limit | scale=2 worst_case_m=Some(123) prose=Some(235) |
| DEFECT | accessible_name_change_requests_frame | set_name leaves no damage; tree is refreshed only by the next unrelated frame |
| DEFECT | menu_taller_than_window_is_reachable | 10 of 40 items reachable by keyboard |
| OK | fuzz_stack_contiguous | 200000 cases; gaps wrong=0 |
| OK | fuzz_stack_no_unforced_overflow | cases over extent=0 |
| OK | fuzz_stack_no_panic | 0 |
| OK | fuzz_extreme_geometry_no_panic | 2187 cases; panics=0 |
| OK | fuzz_text_no_panic | 4000 strings; panics=0 |
| DEFECT | fuzz_text_respects_width | labels wider than their cell=283; of these in cells wider than 3 em=1 |
| DEFECT | fuzz_incremental_equals_full | frames=7200 mismatching ops={"menu_open": 1; "set_modal": 12} |
| OK | fuzz_ui_operations_no_panic | 120 seeds x 60 ops; panics=0 |

Ham veri: [probe.csv](benchmark-data/raw/probe.csv), [hardware-tests.txt](benchmark-data/raw/hardware-tests.txt).

## 6. Güçlü yönler

- CPU yolu GPU için referans olarak kullanılıyor.
- CPU'da age-1 hasar boyaması küçük değişiklikte 4,2 µs.
- Aygıt kaybında yeni aygıt kurulumu üç kez üst üste çalıştı.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [REN-02](#ren-02) | P1 | Çizim modeli yalnızca dolgu, yuvarlak köşe ve metin içeriyor | Statik |
| [REN-01](#ren-01) | P2 | `set_modal` vurgulu kontrolü hasar olarak işaretlemiyor, ekranda bayat piksel kalıyor | Ölçülmüş |
| [REN-03](#ren-03) | P3 | Metin tam piksele yerleştiriliyor, karışım sRGB bayt uzayında | Statik |
| [REN-04](#ren-04) | P3 | Hasar tek birleşik dikdörtgen, GPU'da hiç kullanılmıyor | Statik + ölçülmüş |
| [GPU-01](03-gpu-performance.md#gpu-01) | P1 | Kaydırma tüm glif atlasını her karede yeniden yüklüyor | Ölçülmüş |
| [GPU-02](03-gpu-performance.md#gpu-02) | P1 | Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | Ölçülmüş |
| [CPU-03](01-cpu-performance.md#cpu-03) | P2 | Her karede tüm sahne ve tüm kontroller yeniden dolaşılıyor | Ölçülmüş |
| [CPU-04](01-cpu-performance.md#cpu-04) | P2 | CPU rasterleştirici yarı saydam ve görüntü piksellerini skaler, tek iş parçacığında işliyor | Ölçülmüş |
| [VRAM-01](04-vram-management.md#vram-01) | P2 | Tek renkli metin, renge göre ayrı RGBA bitmap olarak saklanıyor | Statik + ölçülmüş |

<a id="ren-02"></a>
### REN-02 · Çizim modeli yalnızca dolgu, yuvarlak köşe ve metin içeriyor

- **Önem:** P1 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/ui/src/paint.rs:41](../../../crates/ui/src/paint.rs#L41), [crates/render/src/lib.rs:83](../../../crates/render/src/lib.rs#L83)
- **Açıklama:** Kenarlık, gradyan, gölge, bulanıklık, yol, SVG, dönüşüm ve grup saydamlığı yok. Render katmanında görüntü çizimi var ama UI katmanı uygulamaya görüntü parçası sunmuyor.
- **Yeniden üretim:** Kod ve API incelemesi.
- **Kanıt:** `Piece` yalnızca `Fill` ve `Text` içeriyor.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="ren-01"></a>
### REN-01 · `set_modal` vurgulu kontrolü hasar olarak işaretlemiyor, ekranda bayat piksel kalıyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/ui/src/paint.rs:161](../../../crates/ui/src/paint.rs#L161)
- **Açıklama:** Klavyeyle menü açılınca, işaretçinin altındaki kontrolün vurgu durumu temizleniyor ama yeniden boyanmıyor.
- **Yeniden üretim:** harness `probe`, `modal_open_leaves_stale_hover_pixels`.
- **Kanıt:** 11.764 bayat piksel. 120 tohumlu fuzz'da 7.200 karede `set_modal` 12, `menu_open` 1 uyuşmazlık.
- **Etkilenen:** CPU arka ucu (hasar boyaması). GPU her karede tam çizdiği için etkilenmez

<a id="ren-03"></a>
### REN-03 · Metin tam piksele yerleştiriliyor, karışım sRGB bayt uzayında

- **Önem:** P3 · **Tür:** Statik · **Güven:** Orta
- **Konum:** [crates/render/src/lib.rs:175](../../../crates/render/src/lib.rs#L175), [crates/render/src/text.rs:249](../../../crates/render/src/text.rs#L249)
- **Açıklama:** Alt piksel konumlama ve LCD kenar yumuşatma yok. Küçük metinde platform metninden farklı görünüm beklenir.
- **Yeniden üretim:** Kod incelemesi.
- **Kanıt:** Görsel kullanıcı testi yapılmadı.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="ren-04"></a>
### REN-04 · Hasar tek birleşik dikdörtgen, GPU'da hiç kullanılmıyor

- **Önem:** P3 · **Tür:** Statik + ölçülmüş · **Güven:** Orta
- **Konum:** [crates/ui/src/lib.rs:270](../../../crates/ui/src/lib.rs#L270), [crates/desktop/src/host.rs:92](../../../crates/desktop/src/host.rs#L92)
- **Açıklama:** İki uzak köşedeki küçük değişiklik pencerenin tamamını boyatır.
- **Yeniden üretim:** Kod incelemesi.
- **Kanıt:** CPU'da küçük hasar 4,2 µs, tam form 1,69 ms (1080p). GPU tam çizim 12–14 µs/200 düğme olduğundan orada sorun değil.
- **Etkilenen:** CPU arka ucu

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **REN-02:** Erken geliştirme aşaması.
- **REN-01:** `hover` ve `pressed` `mark` çağrılmadan `None` yapılıyor.
- **REN-03:** Etiket başına bitmap tasarımı.
- **REN-04:** Tek `Rect` birleşimi ve yalnızca age-1 tampon desteği.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **REN-02:** Önce görüntü ve kenarlık parçaları, sonra yol ve gölge.
- **REN-01:** Temizlemeden önce eski kontrolleri işaretle.
- **REN-03:** Glif bazlı atlas ve kesirli konum seçenekleri.
- **REN-04:** Sınırlı sayıda (örneğin 4) hasar dikdörtgeni.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **REN-02:** Özellik kazancı.
- **REN-01:** Doğruluk. Performans etkisi yok.
- **REN-03:** Görsel kalite.
- **REN-04:** Tahmin: uzak küçük güncellemelerde tam boyama maliyeti kadar.

## 11. Uygulama zorluğu

- **REN-02:** Yüksek
- **REN-01:** Düşük
- **REN-03:** Yüksek
- **REN-04:** Düşük

## 12. Değişiklik riskleri

- **REN-02:** Her ilkel iki arka uçta piksel eşleşmesi ister.
- **REN-01:** Çok düşük.
- **REN-03:** Atlas baskısını artırır.
- **REN-04:** Örtüşen bölgelerin çift boyanması.

## 13. Önceliklendirilmiş öneriler

1. **P1** REN-02: Çizim modeli yalnızca dolgu, yuvarlak köşe ve metin içeriyor
2. **P1** [GPU-01](03-gpu-performance.md#gpu-01): Kaydırma tüm glif atlasını her karede yeniden yüklüyor
3. **P1** [GPU-02](03-gpu-performance.md#gpu-02): Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor
4. **P2** REN-01: `set_modal` vurgulu kontrolü hasar olarak işaretlemiyor, ekranda bayat piksel kalıyor
5. **P2** [CPU-03](01-cpu-performance.md#cpu-03): Her karede tüm sahne ve tüm kontroller yeniden dolaşılıyor
6. **P2** [CPU-04](01-cpu-performance.md#cpu-04): CPU rasterleştirici yarı saydam ve görüntü piksellerini skaler, tek iş parçacığında işliyor
7. **P2** [VRAM-01](04-vram-management.md#vram-01): Tek renkli metin, renge göre ayrı RGBA bitmap olarak saklanıyor
8. **P3** REN-03: Metin tam piksele yerleştiriliyor, karışım sRGB bayt uzayında
9. **P3** REN-04: Hasar tek birleşik dikdörtgen, GPU'da hiç kullanılmıyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- OpenGL ve Metal için piksel eşleşmesi.
- Kesirli DPI'da görsel kalite, yalnızca sayısal tutarlılık test edildi.

## 15. Genel değerlendirme

Bugünkü kapsam için doğru boyutta bir mimari. Sürdürülebilir olması için sırayla hata ayrımı, kalıcı atlas, maske metin ve yeni ilkeller gerekiyor. Baştan yazım gerekmiyor.
