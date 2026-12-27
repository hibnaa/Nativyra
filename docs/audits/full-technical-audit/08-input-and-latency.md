# 08 · Girdi ve gecikme

**Puan: 76/100.** Gecikme bir kare düzeyinde. Yapıştırma ve dokunma eksikleri var.

## 1. Yönetici özeti

- Tuş iletisinden bileşik ekranda piksel değişimine p50 4,6 ms, p99 4,8 ms. Bu, 240 Hz'de yaklaşık bir kare.
- Girdinin kendisi mikro saniyeler düzeyinde ve tahsisatsız.
- Metin yoğun ekranda (1.500 etiket) aynı işlem 17 ms.

## 2. Mevcut durum

- winit olayı → `Ui::input` → uygulama geri çağrısı → yeniden çizim isteği. Ara kuyruk yok.
- Yakalama, hedef ve kabarcık aşamalı etkinleştirme yönlendirmesi var.

## 3. İncelenen sistemler ve dosyalar

- `crates/desktop/src/host.rs`, `crates/ui/src/{lib,edit,route,scroll}.rs`

## 4. Test ve ölçüm yöntemi

- `latency.py`: `PostMessage` ile tuş, `GetPixel` ile bileşik masaüstü okuması, arka uç başına 150 örnek.
- Okumanın kendisi vsync'e bağlı ve yaklaşık 4,2 ms sürüyor. Değerler üst sınırdır. Klavye donanımı ve panel tepkisi dahil değil.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

```text
probe_read_ms 4.165
case,backend,n,mean,p50,p95,p99,min,max
key_to_screen,vulkan,150,4.57,4.58,4.69,4.78,3.94,4.79
key_to_screen,dx12,150,4.56,4.57,4.71,4.75,3.98,4.82
key_to_screen,gl,150,4.46,4.55,4.71,5.02,2.78,5.12
key_to_screen,cpu,150,4.15,4.14,4.27,4.33,3.13,4.41
dense_labels 600 first press ms then repeats [41.3, 8.8, 8.5, 8.6] vram 65.4 []
dense_labels 1500 first press ms then repeats [62.1, 17.0, 16.9, 17.0] vram 81.4 []
```

| Senaryo (n) | Örnek | Ort. µs | p50 µs | p95 µs | p99 µs | Maks. µs | Tahsisat/işlem |
|---|---:|---:|---:|---:|---:|---:|---:|
| Metin alanı karesi (karakter) (16) | 500 | 7,69 | 7,40 | 7,70 | 17,10 | 48,10 | 32 |
| Metin alanı karesi (karakter) (128) | 500 | 39,91 | 38,30 | 46,50 | 74,20 | 132,80 | 84 |
| Metin alanı karesi (karakter) (512) | 500 | 150,67 | 142,80 | 200,00 | 281,40 | 323,90 | 245 |

Ham veri: [latency.txt](benchmark-data/raw/latency.txt), [headless-text.csv](benchmark-data/raw/headless-text.csv), [frames-backends.csv](benchmark-data/raw/frames-backends.csv).

## 6. Güçlü yönler

- Dört arka uçta da benzer ve düşük gecikme.
- Grafem bazlı imleç, ayrı IME ön düzenlemesi, kesme yalnızca kopyalama başarılıysa siliyor.
- Kaydırmada Vulkan kare aralığı p99 4,42 ms, düşen kare görünmüyor.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [INP-01](#inp-01) | P2 | Yapıştırma satır sonu veya 512 bayt sınırında sessizce reddediliyor | Ölçülmüş |
| [INP-02](#inp-02) | P2 | Dokunma olayları yok sayılıyor, tekerlek satır yüksekliği sabit 40 px | Statik |
| [INP-03](#inp-03) | P3 | Metin alanı değişmese de her karede yeniden şekillendiriliyor | Ölçülmüş |
| [CPU-05](01-cpu-performance.md#cpu-05) | P3 | İşaretçi hareketi ve toplu yerleşim kontrol sayısıyla doğrusal büyüyor | Ölçülmüş |
| [CPU-01](01-cpu-performance.md#cpu-01) | P1 | Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor | Ölçülmüş |
| [GPU-01](03-gpu-performance.md#gpu-01) | P1 | Kaydırma tüm glif atlasını her karede yeniden yüklüyor | Ölçülmüş |
| [LAY-05](06-layout-and-components.md#lay-05) | P2 | Pencereden uzun menünün öğelerine ulaşılamıyor | Ölçülmüş |
| [GPU-03](03-gpu-performance.md#gpu-03) | P3 | DX12'de kare aralıkları düzensiz | Ölçülmüş (neden hipotez) |

<a id="inp-01"></a>
### INP-01 · Yapıştırma satır sonu veya 512 bayt sınırında sessizce reddediliyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/ui/src/edit.rs:37](../../../crates/ui/src/edit.rs#L37), [crates/desktop/src/host.rs:627](../../../crates/desktop/src/host.rs#L627)
- **Açıklama:** Excel veya terminalden kopyalanan, sonunda satır sonu olan metin hiç yapıştırılmıyor. Kullanıcı geri bildirim almıyor.
- **Yeniden üretim:** harness `probe`, `paste_with_newline`, `paste_over_512_bytes`.
- **Kanıt:** İki durumda da `accepted=false`, alan boş.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="inp-02"></a>
### INP-02 · Dokunma olayları yok sayılıyor, tekerlek satır yüksekliği sabit 40 px

- **Önem:** P2 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/desktop/src/host.rs:455](../../../crates/desktop/src/host.rs#L455), [crates/desktop/src/host.rs:453](../../../crates/desktop/src/host.rs#L453)
- **Açıklama:** `WindowEvent::Touch` işlenmiyor. Yatay kaydırma ve Windows satır sayısı ayarı kullanılmıyor.
- **Yeniden üretim:** Kod incelemesi. Fiziksel dokunmatik cihaz yoktu.
- **Kanıt:** İlgili olay kolu yok.
- **Etkilenen:** Dokunmatik cihazlar, dokunmatik yüzeyler

<a id="inp-03"></a>
### INP-03 · Metin alanı değişmese de her karede yeniden şekillendiriliyor

- **Önem:** P3 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/ui/src/edit.rs:224](../../../crates/ui/src/edit.rs#L224)
- **Açıklama:** Görünen her alan karede metin düzenini yeniden hesaplıyor.
- **Yeniden üretim:** harness `headless text`, `editor_frame_unchanged`.
- **Kanıt:** 16/128/512 karakter: 7,4 / 38 / 143 µs.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **INP-01:** Geçersiz girdi süzülmek yerine bütünüyle reddediliyor.
- **INP-02:** Host'ta eşleme yok.
- **INP-03:** Düzen önbelleği yok.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **INP-01:** Satır sonlarını boşluğa çevir, sınırda grafem bazında kes ve bildir.
- **INP-02:** Dokunmayı işaretçi ve kaydırmaya eşle, sistem ayarını oku.
- **INP-03:** Düzeni metin ve ölçek değişene dek sakla.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **INP-01:** Temel metin girişinin beklenen davranışı.
- **INP-02:** İşlevsellik.
- **INP-03:** 20 alanlı formda en çok 0,15–0,8 ms/kare.

## 11. Uygulama zorluğu

- **INP-01:** Düşük
- **INP-02:** Orta
- **INP-03:** Düşük

## 12. Değişiklik riskleri

- **INP-01:** Doğrulama kuralı FFI ile uyumlu kalmalı.
- **INP-02:** Çift olay (dokunma ve fare öykünmesi).
- **INP-03:** İmleç ve IME konumu bayatlayabilir.

## 13. Önceliklendirilmiş öneriler

1. **P1** [CPU-01](01-cpu-performance.md#cpu-01): Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor
2. **P1** [GPU-01](03-gpu-performance.md#gpu-01): Kaydırma tüm glif atlasını her karede yeniden yüklüyor
3. **P2** INP-01: Yapıştırma satır sonu veya 512 bayt sınırında sessizce reddediliyor
4. **P2** INP-02: Dokunma olayları yok sayılıyor, tekerlek satır yüksekliği sabit 40 px
5. **P2** [LAY-05](06-layout-and-components.md#lay-05): Pencereden uzun menünün öğelerine ulaşılamıyor
6. **P3** INP-03: Metin alanı değişmese de her karede yeniden şekillendiriliyor
7. **P3** [CPU-05](01-cpu-performance.md#cpu-05): İşaretçi hareketi ve toplu yerleşim kontrol sayısıyla doğrusal büyüyor
8. **P3** [GPU-03](03-gpu-performance.md#gpu-03): DX12'de kare aralıkları düzensiz

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Gerçek IME (Japonca, Çince) ve gerçek donanımla uçtan uca gecikme.
- Aynı pencere içinde yoğun sürükle-bırak. Yalnızca dosya bırakma var.

## 15. Genel değerlendirme

Tepki süresi framework'ün en güçlü yanlarından. Eksikler hızda değil, metin girişi ve dokunma kapsamında.
