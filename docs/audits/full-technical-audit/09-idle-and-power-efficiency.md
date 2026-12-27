# 09 · Boşta çalışma ve güç

**Puan: 84/100.** Framework gerçekten uyuyor. Kalan uyanmalar sürücüden.

## 1. Yönetici özeti

- CPU modunda tam boşta: 0 uyanma, 0 ms.
- Vulkan modunda 1,1–1,2 ms CPU/sn ve 230 uyanma/sn. Uyanan iş parçacıkları NVIDIA sürücüsüne ait.
- Gereksiz kare üretilmiyor.

## 2. Mevcut durum

- `ControlFlow::Wait`, olay yoksa döngü uyuyor.
- Kare isteği `Frames` ile birleştiriliyor.

## 3. İncelenen sistemler ve dosyalar

- `crates/desktop/src/host.rs`, `crates/core/src/lib.rs` (`Frames`), `crates/render/src/gpu.rs`

## 4. Test ve ölçüm yöntemi

- `idle.py`: süreç döngü sayacı ve bağlam geçişleri, 20 s.
- `threads.py`: iş parçacığı başına geçiş ve başlangıç modülü, 3 s ve 25 s bekleme sonrası.
- Döngü sayacı kullanıldı çünkü `cpu_times` çözünürlüğü (15,6 ms) bu düzeyi göremiyor.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

| case | app | backend | cpu_ms_per_s | wakeups_per_s | gpu_ms_per_s | ws_mib | private_mib | threads | handles | vram_mib | shared_mib | committed_mib |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| idle | controls 200 | auto | 1.1786 | 235.07 | 0.0 | 130.6 | 152.1 | 34 | 623 | 32.9 | 47.3 | 80.2 |
| idle | controls 200 | dx12 | 0.3779 | 88.56 | 0.0 | 98.5 | 135.7 | 23 | 486 | 55.5 | 31.4 | 86.9 |
| idle | controls 200 | cpu | 0.0 | 0.0 | 0.0 | 22.9 | 4.8 | 12 | 237 | 0.0 | 0.0 | 0.0 |
| minimized | controls 200 | auto | 1.1586 | 227.82 | 0.0 | 170.3 | 174.2 | 34 | 627 | 32.9 | 47.3 | 80.2 |
| tick60_visible | tick 60 | auto | 53.1183 | 984.0 | 413.671 | 144.4 | 163.1 | 35 | 757 | 32.9 | 49.7 | 82.6 |
| tick60_minimized | tick 60 | auto | 8.4817 | 360.98 | 0.0 | 129.9 | 149.6 | 35 | 626 | 32.9 | 47.3 | 80.2 |
| tick60_visible | tick 60 | cpu | 21.1402 | 137.71 | 0.0 | 29.7 | 12.3 | 13 | 240 | 0.0 | 0.0 | 0.0 |
| tick60_hidden | tick 60 | auto | 7.6001 | 245.25 | 0.0 | 115.2 | 93.9 | 22 | 448 | 14.7 | 20.9 | 35.7 |

İş parçacığı başına uyanma/sn:

```text
vulkan after 3.0s: [('nvoglv64.dll', 10788, 97.9), ('nvwgf2umx.dll', 19960, 97.7), ('nvwgf2umx.dll', 9664, 25.0), ('nvoglv64.dll', 14248, 4.0), ('nvoglv64.dll', 22920, 2.0), ('nvoglv64.dll', 20244, 2.0)]
dx12 after 3.0s: [('nvwgf2umx.dll', 3660, 64.1), ('nvwgf2umx.dll', 'main', 22.6)]
gl after 3.0s: [('app.exe', 5816, 1.4)]
cpu after 3.0s: []
vulkan after 25.0s: [('nvwgf2umx.dll', 25580, 97.9), ('nvoglv64.dll', 21888, 97.9), ('nvwgf2umx.dll', 25068, 25.2), ('nvoglv64.dll', 22956, 4.0), ('nvoglv64.dll', 18156, 2.0), ('nvoglv64.dll', 3596, 2.0)]
```

`gpu_ms_per_s` sütunu güvenilir değildir (bkz. rapor 03).

Ham veri: [idle.csv](benchmark-data/raw/idle.csv), [idle-threads.txt](benchmark-data/raw/idle-threads.txt).

## 6. Güçlü yönler

- Ana iş parçacığı boşta uyanmıyor.
- CPU modu boşta ölçülemeyecek kadar az kaynak kullanıyor.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [IDL-01](#idl-01) | P3 | Vulkan'da boşta süreç saniyede yaklaşık 230 kez uyanıyor | Ölçülmüş |
| [IDL-02](#idl-02) | P3 | Küçük periyodik güncellemede GPU yolu CPU yolundan 2,5 kat fazla işlemci harcıyor | Ölçülmüş |
| [IDL-03](#idl-03) | P3 | Örtülen pencere için ayrı işlem yok | Statik |
| [MEM-01](02-memory-management.md#mem-01) | P2 | GPU modu tek pencere için yaklaşık 130 MiB çalışma kümesi ve 150 MiB özel bellek kullanıyor | Ölçülmüş |
| [FEA-02](10-feature-audit.md#fea-02) | P1 | Animasyon, zamanlayıcı ve kare isteme API'si yok | Statik |

<a id="idl-01"></a>
### IDL-01 · Vulkan'da boşta süreç saniyede yaklaşık 230 kez uyanıyor

- **Önem:** P3 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/render/src/gpu.rs:179](../../../crates/render/src/gpu.rs#L179)
- **Açıklama:** Framework iş parçacıkları uyuyor. Uyanmalar NVIDIA sürücü iş parçacıklarından geliyor. Ana iş parçacığında ölçülebilir uyanma yok.
- **Yeniden üretim:** `idle.py`, `threads.py`.
- **Kanıt:** 1,1–1,2 ms CPU/sn (tek çekirdeğin yaklaşık %0,11'i), 228–235 geçiş/sn, 25 s sonra da sürüyor. DX12 89, OpenGL 1,4, CPU modu 0. Belgedeki "0 ms" 15,6 ms'lik sayaç çözünürlüğünden kaynaklanıyor.
- **Etkilenen:** Windows, NVIDIA Vulkan. Diğer sürücüler bilinmiyor

<a id="idl-02"></a>
### IDL-02 · Küçük periyodik güncellemede GPU yolu CPU yolundan 2,5 kat fazla işlemci harcıyor

- **Önem:** P3 · **Tür:** Ölçülmüş · **Güven:** Orta
- **Konum:** [crates/render/src/gpu.rs:384](../../../crates/render/src/gpu.rs#L384)
- **Açıklama:** 60 Hz'de tek etiketi güncelleyen küçük pencerede GPU yolu daha pahalı.
- **Yeniden üretim:** `idle.py`, `tick60_visible`.
- **Kanıt:** GPU 53,1 ms CPU/sn, CPU modu 21,1 ms/sn. Simge durumunda 8,5 ms/sn.
- **Etkilenen:** Windows, NVIDIA Vulkan

<a id="idl-03"></a>
### IDL-03 · Örtülen pencere için ayrı işlem yok

- **Önem:** P3 · **Tür:** Statik · **Güven:** Orta
- **Konum:** [crates/desktop/src/host.rs:412](../../../crates/desktop/src/host.rs#L412)
- **Açıklama:** `Occluded` olayı ele alınmıyor. Uygulama güncelleme gönderirse örtülü pencerede de çizilir.
- **Yeniden üretim:** Kod incelemesi. Örtülme ölçülmedi.
- **Kanıt:** Simge durumunda 60 Hz güncelleme 53,1 yerine 8,5 ms CPU/sn. Örtülü pencere için veri yok.
- **Etkilenen:** Masaüstü

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **IDL-01:** Sürücünün swapchain izleme iş parçacıkları. Aynı davranış iced (wgpu/Vulkan) içinde de var.
- **IDL-02:** Tam kare gönderim ve sürücü maliyeti. CPU yolu yalnızca hasarı boyuyor.
- **IDL-03:** Host'ta görünürlük durumu yok.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **IDL-01:** Belgeyi düzelt. Pil hedefi varsa DX12 veya CPU'yu değerlendir.
- **IDL-02:** Pencere boyutu ve içerik türüne göre arka uç önerisi (MEM-01 ile birlikte).
- **IDL-03:** Örtülüyken çizimi ertele.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **IDL-01:** En çok yaklaşık 1 ms CPU/sn. Pil etkisi masaüstünde ölçülemedi.
- **IDL-02:** Ölçülmüş: 32 ms CPU/sn bu senaryoda.
- **IDL-03:** Bilinmiyor.

## 11. Uygulama zorluğu

- **IDL-01:** Düşük
- **IDL-02:** Orta
- **IDL-03:** Düşük

## 12. Değişiklik riskleri

- **IDL-01:** Arka uç değişimi bellek dengesini değiştirir.
- **IDL-02:** Büyük veya saydam sahnede tersine döner.
- **IDL-03:** Görünürlük olayının kaçması siyah pencere bırakır.

## 13. Önceliklendirilmiş öneriler

1. **P1** [FEA-02](10-feature-audit.md#fea-02): Animasyon, zamanlayıcı ve kare isteme API'si yok
2. **P2** [MEM-01](02-memory-management.md#mem-01): GPU modu tek pencere için yaklaşık 130 MiB çalışma kümesi ve 150 MiB özel bellek kullanıyor
3. **P3** IDL-01: Vulkan'da boşta süreç saniyede yaklaşık 230 kez uyanıyor
4. **P3** IDL-02: Küçük periyodik güncellemede GPU yolu CPU yolundan 2,5 kat fazla işlemci harcıyor
5. **P3** IDL-03: Örtülen pencere için ayrı işlem yok

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Pil tüketimi ve paket gücü: makine masaüstü, güç sensörü okunmadı.
- Diğer GPU sürücülerinde uyanma sayısı.
- DX12 için 25 s sonrası iş parçacığı ölçümü zaman sınırına takıldı.

## 15. Genel değerlendirme

Boşta davranış doğru tasarlanmış. Kalan maliyet sürücü kaynaklı ve küçük.
