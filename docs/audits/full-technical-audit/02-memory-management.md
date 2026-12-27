# 02 · Bellek yönetimi

**Puan: 62/100.** CPU modu örnek düzeyde hafif, GPU modu sürücü nedeniyle ağır. Sızıntı bulunmadı.

## 1. Yönetici özeti

- CPU modunda tam pencere 20 MiB çalışma kümesi, 5,5 MiB özel bellek. GPU modunda 130 / 151 MiB.
- 100.000 kontrol yalnızca yaklaşık 37 MiB ekliyor (kontrol başına 370–570 bayt).
- 100 s sürekli kaydırma ve 100 s atlas soak testinde büyüme bulunmadı.

## 2. Mevcut durum

- Kontroller `HashMap<Id, Control>` içinde, metin bitmap'leri en çok 8 MiB önbellekte, görüntüler `Arc<Image>` ile paylaşılıyor.
- Atlas zayıf referans tutuyor, bu yüzden görüntüleri canlı tutmuyor.

## 3. İncelenen sistemler ve dosyalar

- `crates/render/src/text.rs`, `crates/render/src/gpu.rs` (`AtlasPolicy`), `crates/ui/src/list.rs`, `crates/ffi/src/ui.rs`

## 4. Test ve ölçüm yöntemi

- Süreç sayaçları: WS, özel, tepe (psutil), WDDM süreç sayaçları.
- Tahsisat sayısı: ölçüm aracındaki sayan ayırıcı.
- Uzun çalışma: üç arka uç yan yana, 60 Hz tekerlek, 10 s'de bir örnek.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Kontrol sayısıyla ölçekleme ve kapanış:

```text
kind,mode,n,window_ms,ws_mib,private_mib,vram_mib,committed_mib,resize_cpu_ms,close_ms
controls,gpu,100,457.6,131.2,151.6,38.5,85.8,7.2,124
controls,gpu,1000,255.0,132.1,155.1,38.5,85.8,7.29,123
controls,gpu,10000,246.9,136.0,157.5,38.5,85.8,8.61,126
controls,gpu,100000,284.2,168.3,190.2,38.5,85.8,28.74,139
controls,cpu,100,40.0,21.3,6.8,0.0,0.0,3.94,69
controls,cpu,1000,44.6,22.1,7.6,0.0,0.0,4.52,69
controls,cpu,10000,46.7,26.1,11.6,0.0,0.0,5.82,62
controls,cpu,100000,90.4,58.3,44.5,0.0,0.0,25.11,77
open_close,25,failures 0 close p50/max 119 182
two_instances [131.6, 131.7] [85.8, 85.8]
minimize_restore_30x 130.4 -> 132.6 85.8 -> 86.2 alive True
callback_panic (repeat run, first attempt had a harness argument error) exit 101  | thread 'main' panicked at src\bin\app.rs:61:35: | application callback panic
```

100 s kaydırma (özel bellek ve tanıtıcı):

| s | Arka uç | Özel MiB | WS MiB | VRAM MiB | Commit MiB | Tanıtıcı |
|---|---|---:|---:|---:|---:|---:|
| 1 | vulkan | 151.2 | 131.8 | 36.9 | 84.3 | 623 |
| 1 | dx12 | 144.7 | 104.7 | 57.9 | 97.7 | 486 |
| 1 | cpu | 5.5 | 23.7 | 0.0 | 0.0 | 237 |
| 10 | vulkan | 161.7 | 141.6 | 36.9 | 86.7 | 624 |
| 10 | dx12 | 166.2 | 125.6 | 58.0 | 106.7 | 487 |
| 10 | cpu | 12.6 | 29.8 | 0.0 | 0.0 | 237 |
| 30 | vulkan | 162.8 | 144.0 | 36.9 | 86.7 | 753 |
| 30 | dx12 | 167.6 | 128.2 | 58.0 | 110.7 | 616 |
| 30 | cpu | 12.2 | 30.0 | 0.0 | 0.0 | 238 |
| 60 | vulkan | 164.1 | 144.6 | 36.9 | 86.7 | 744 |
| 60 | dx12 | 168.2 | 128.9 | 58.0 | 106.7 | 607 |
| 60 | cpu | 12.9 | 30.7 | 0.0 | 0.0 | 234 |
| 100 | vulkan | 162.3 | 141.8 | 36.9 | 86.7 | 744 |
| 100 | dx12 | 166.2 | 126.0 | 58.0 | 106.7 | 605 |
| 100 | cpu | 9.8 | 27.5 | 0.0 | 0.0 | 230 |

Ham veri: [stress-app.txt](benchmark-data/raw/stress-app.txt), [longrun.csv](benchmark-data/raw/longrun.csv), [soak-dx12.csv](benchmark-data/raw/soak-dx12.csv), [soak-vulkan.csv](benchmark-data/raw/soak-vulkan.csv), [headless-tree.csv](benchmark-data/raw/headless-tree.csv).

## 6. Güçlü yönler

- CPU modu ölçülen tüm framework'ler içinde FLTK'den sonra en hafif seçenek.
- İki eşzamanlı süreç birbirinin belleğini büyütmüyor (131,6 / 131,7 MiB).
- 30 kez simge durumuna küçült/geri yükle: 130,4 → 132,6 MiB.
- Belgelenen GPU bellek değerleri (yaklaşık 133 MiB WS) bağımsız olarak doğrulandı.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [MEM-01](#mem-01) | P2 | GPU modu tek pencere için yaklaşık 130 MiB çalışma kümesi ve 150 MiB özel bellek kullanıyor | Ölçülmüş |
| [MEM-02](#mem-02) | P3 | Her FFI UI bağlamı ayrı FontSystem yüklüyor | Statik + ölçülmüş |
| [CPU-01](01-cpu-performance.md#cpu-01) | P1 | Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor | Ölçülmüş |
| [VRAM-01](04-vram-management.md#vram-01) | P2 | Tek renkli metin, renge göre ayrı RGBA bitmap olarak saklanıyor | Statik + ölçülmüş |
| [VRAM-02](04-vram-management.md#vram-02) | P3 | VRAM'in ana gideri swapchain ve sürücü, sahne verisi değil | Ölçülmüş |

<a id="mem-01"></a>
### MEM-01 · GPU modu tek pencere için yaklaşık 130 MiB çalışma kümesi ve 150 MiB özel bellek kullanıyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/render/src/gpu.rs:135](../../../crates/render/src/gpu.rs#L135), [crates/render/src/gpu.rs:106](../../../crates/render/src/gpu.rs#L106)
- **Açıklama:** Aynı içerik CPU modunda 20–23 MiB. Fark neredeyse tamamen Vulkan sürücüsü, wgpu ve swapchain kaynaklı; framework'ün kendi canlı heap'i küçük.
- **Yeniden üretim:** `external.py`, `tests/windows_memory.py`.
- **Kanıt:** Karşılaştırma uygulaması: Vulkan 130,1 MiB WS / 151,4 özel; CPU 20,2 / 5,5. DX12 yaklaşık 98–115 WS, OpenGL 60 WS (1080p).
- **Etkilenen:** Windows, wgpu arka uçları (NVIDIA'da ölçüldü)

<a id="mem-02"></a>
### MEM-02 · Her FFI UI bağlamı ayrı FontSystem yüklüyor

- **Önem:** P3 · **Tür:** Statik + ölçülmüş · **Güven:** Orta
- **Konum:** [crates/ffi/src/ui.rs:41](../../../crates/ffi/src/ui.rs#L41), [crates/ffi/src/ui.rs:43](../../../crates/ffi/src/ui.rs#L43)
- **Açıklama:** Bağlam başına `Text` tembel kuruluyor. Çok bağlamlı istemci font taramasını her seferinde öder.
- **Yeniden üretim:** Çok sayıda `nativyra_v1_ui_create` ve `paint` çağrısı.
- **Kanıt:** Font sistemi yüklemesi 34,7 ms, ilk etiket 18,7 ms, canlı heap yaklaşık 130 KB. Bellek etkisi düşük, süre etkisi belirgin.
- **Etkilenen:** FFI istemcileri (C, C++, Python, .NET)

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **MEM-01:** wgpu Vulkan aygıtı ve FIFO swapchain kurulumu. NVIDIA sürücüsünün süreç içi heap'i.
- **MEM-02:** Paylaşılan font veri tabanı yok.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **MEM-01:** Basit formlarda CPU arka ucunu varsayılan seçebilen açık politika. Swapchain kare sayısı ve bellek ipuçlarını ölçerek ayarla.
- **MEM-02:** İş parçacığı düzeyinde paylaşılan font veri tabanı.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **MEM-01:** Ölçülmüş üst sınır: uygun uygulamalar için yaklaşık 110 MiB WS. Vulkan'da kalarak elde edilecek kazanç doğrulanmadı.
- **MEM-02:** Tahmin: ikinci ve sonraki bağlamlarda yaklaşık 35–50 ms.

## 11. Uygulama zorluğu

- **MEM-01:** Orta
- **MEM-02:** Düşük

## 12. Değişiklik riskleri

- **MEM-01:** CPU modunda yarı saydam ve metin yoğun kareler yavaş (CPU-04).
- **MEM-02:** Bağlam yok etme sırası ve iş parçacığı kuralı.

## 13. Önceliklendirilmiş öneriler

1. **P1** [CPU-01](01-cpu-performance.md#cpu-01): Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor
2. **P2** MEM-01: GPU modu tek pencere için yaklaşık 130 MiB çalışma kümesi ve 150 MiB özel bellek kullanıyor
3. **P2** [VRAM-01](04-vram-management.md#vram-01): Tek renkli metin, renge göre ayrı RGBA bitmap olarak saklanıyor
4. **P3** MEM-02: Her FFI UI bağlamı ayrı FontSystem yüklüyor
5. **P3** [VRAM-02](04-vram-management.md#vram-02): VRAM'in ana gideri swapchain ve sürücü, sahne verisi değil

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Tanıtıcı sayısı 20–30. saniyeler arasında bir kez yaklaşık 129 arttı, sonra düz kaldı. Kaynağı belirlenmedi, sızıntı deseni değil.
- Projenin bir saatlik soak sonuçları tekrarlanmadı. Bu denetimdeki en uzun koşu 100 s.
- Parçalanma ayrı ölçülmedi. Özel bellek ile canlı heap farkının sürücü payı ayrıştırılamadı.

## 15. Genel değerlendirme

Framework'ün kendi belleği küçük ve kararlı. Hafiflik iddiası CPU modu için geçerli, GPU modu için geçerli değil: orada maliyetin sahibi wgpu/Vulkan ve sürücü.
