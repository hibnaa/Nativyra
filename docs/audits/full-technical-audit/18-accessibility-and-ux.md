# 18 · Erişilebilirlik ve kullanıcı deneyimi

**Puan: 46/100.** UIA temeli çalışıyor. Metin, sistem tercihleri ve ekran okuyucu eksik.

## 1. Yönetici özeti

- Roller, adlar, eylemler ve değer atama UI Automation üzerinden çalışıyor.
- Metin düzenleme, sistem tercihleri ve gerçek ekran okuyucu deneyimi eksik.
- Büyük ağaçta erişilebilirlik kare süresini 6 kat artırıyor.

## 2. Mevcut durum

- AccessKit 0.25, istemci bağlanınca etkinleşiyor. Etkin değilken maliyeti yok.
- Odak halkası yalnızca klavye kullanımında görünüyor. Odak sırası ekleme sırası.

## 3. İncelenen sistemler ve dosyalar

- `crates/ui/src/lib.rs` (`semantics`, `access`), `crates/ui/src/paint.rs`, `crates/desktop/src/host.rs`

## 4. Test ve ölçüm yöntemi

- Projenin UIA testleri, `probe`, `uia.py` ile istemci öncesi ve sonrası CPU.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

| mode | n | uia | cpu_ms_per_mouse_move | private_mib |
|---|---:|---:|---:|---:|
| controls | 200 | 0 | 0.399 | 7.2 |
| controls | 200 | 1 | 0.52 | 7.8 |
| controls | 2000 | 0 | 0.608 | 8.3 |
| controls | 2000 | 1 | 1.942 | 13.8 |
| controls | 10000 | 0 | 1.524 | 11.8 |
| controls | 10000 | 1 | 9.039 | 35.5 |

| Senaryo (n) | Örnek | Ort. µs | p50 µs | p95 µs | p99 µs | Maks. µs | Tahsisat/işlem |
|---|---:|---:|---:|---:|---:|---:|---:|
| Tam anlam ağacı (100) | 500 | 27,18 | 26,60 | 28,80 | 40,20 | 74,90 | 209 |
| Tam anlam ağacı (1 000) | 500 | 454,21 | 435,20 | 545,20 | 612,00 | 780,60 | 2 012 |
| Tam anlam ağacı (10 000) | 200 | 4 520,99 | 4 429,60 | 5 214,80 | 6 123,10 | 6 628,10 | 20 016 |
| Tam anlam ağacı (100 000) | 14 | 65 659,58 | 64 995,20 | 69 586,90 | 69 586,90 | 69 586,90 | 200 019 |

Ham veri: [uia-cost.csv](benchmark-data/raw/uia-cost.csv), [headless-tree.csv](benchmark-data/raw/headless-tree.csv), [project-native-tests.txt](benchmark-data/raw/project-native-tests.txt).

## 6. Güçlü yönler

- Erişilebilirlik sonradan eklenmemiş, çekirdek kontrol modelinin parçası.
- Kırpılan kontroller gizli, devre dışı olanlar doğru işaretli.
- Modal grup odağı içeride tutuyor.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [ACC-03](#acc-03) | P1 | Metin düzenleme erişilebilirliği eksik, ekran okuyucu doğrulaması yok | Statik |
| [ACC-01](#acc-01) | P2 | Ekran okuyucu etkinken her karede tüm anlam ağacı yeniden kuruluyor | Ölçülmüş |
| [ACC-02](#acc-02) | P2 | Erişilebilir ad ve canlı bölge değişikliği tek başına duyurulmuyor | Ölçülmüş |
| [ACC-04](#acc-04) | P2 | Sistem yüksek karşıtlık, metin ölçeği ve azaltılmış hareket okunmuyor | Statik |
| [LAY-04](06-layout-and-components.md#lay-04) | P2 | Varsayılan etiket sığmayınca okunamaz boyuta küçülüyor | Ölçülmüş |
| [LAY-05](06-layout-and-components.md#lay-05) | P2 | Pencereden uzun menünün öğelerine ulaşılamıyor | Ölçülmüş |
| [INP-01](08-input-and-latency.md#inp-01) | P2 | Yapıştırma satır sonu veya 512 bayt sınırında sessizce reddediliyor | Ölçülmüş |

<a id="acc-03"></a>
### ACC-03 · Metin düzenleme erişilebilirliği eksik, ekran okuyucu doğrulaması yok

- **Önem:** P1 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/ui/src/lib.rs:618](../../../crates/ui/src/lib.rs#L618)
- **Açıklama:** Metin aralığı, imleç ve seçim bilgisi ağaca verilmiyor. Tablo hücreleri tek satır adı olarak görünür. NVDA/Anlatıcı ile deneme yok.
- **Yeniden üretim:** Kod incelemesi, UIA testleri (adlar ve eylemler geçiyor).
- **Kanıt:** `TextInput` düğümü yalnızca değer taşıyor.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="acc-01"></a>
### ACC-01 · Ekran okuyucu etkinken her karede tüm anlam ağacı yeniden kuruluyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/desktop/src/host.rs:323](../../../crates/desktop/src/host.rs#L323), [crates/ui/src/lib.rs:552](../../../crates/ui/src/lib.rs#L552)
- **Açıklama:** UI Automation istemcisi bağlanınca kare maliyeti kontrol sayısıyla büyüyor.
- **Yeniden üretim:** `uia.py`, harness `headless tree` `semantics_full`.
- **Kanıt:** CPU modu, fare hareketi başına CPU: 200 kontrol 0,40 → 0,52 ms, 2.000: 0,61 → 1,94, 10.000: 1,52 → 9,04 ms. 10k'da ağaç kurma tek başına 4,4 ms.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="acc-02"></a>
### ACC-02 · Erişilebilir ad ve canlı bölge değişikliği tek başına duyurulmuyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/ui/src/lib.rs:221](../../../crates/ui/src/lib.rs#L221), [crates/ui/src/lib.rs:226](../../../crates/ui/src/lib.rs#L226)
- **Açıklama:** `set_name` hasar oluşturmadığı için ağaç bir sonraki ilgisiz kareye kadar güncellenmiyor.
- **Yeniden üretim:** harness `probe`, `accessible_name_change_requests_frame`.
- **Kanıt:** Çağrı sonrası hasar yok.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="acc-04"></a>
### ACC-04 · Sistem yüksek karşıtlık, metin ölçeği ve azaltılmış hareket okunmuyor

- **Önem:** P2 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/desktop/src/lib.rs:70](../../../crates/desktop/src/lib.rs#L70)
- **Açıklama:** Yalnızca açık/koyu tercih iletiliyor. Örnekteki yüksek karşıtlık paleti elle seçiliyor.
- **Yeniden üretim:** Kod incelemesi.
- **Kanıt:** `system_theme(dark: bool)`.
- **Etkilenen:** Tümü

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **ACC-03:** AccessKit metin çalıştırmaları kullanılmıyor.
- **ACC-01:** Artımlı `TreeUpdate` yok.
- **ACC-02:** Erişilebilirlik kirliliği görsel hasardan ayrı izlenmiyor.
- **ACC-04:** winit bu tercihleri sunmuyor, ek platform kodu yok.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **ACC-03:** AccessKit metin düğümleri, hücre düğümleri, elle ekran okuyucu testi.
- **ACC-01:** Yalnızca değişen düğümleri gönder.
- **ACC-02:** Ayrı anlam kirli bayrağı.
- **ACC-04:** Tercih yapısı (`SystemPreferences`) ekle.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **ACC-03:** Erişilebilirlik uyumu.
- **ACC-01:** Ölçülmüş üst sınır: 10k kontrolde yaklaşık 7,5 ms/kare.
- **ACC-02:** Doğruluk.
- **ACC-04:** Erişilebilirlik uyumu.

## 11. Uygulama zorluğu

- **ACC-03:** Yüksek
- **ACC-01:** Orta
- **ACC-02:** Düşük
- **ACC-04:** Orta

## 12. Değişiklik riskleri

- **ACC-03:** ACC-01 maliyetini artırır.
- **ACC-01:** Eksik güncelleme ekran okuyucuda bayat bilgi bırakır.
- **ACC-02:** Düşük.
- **ACC-04:** Düşük.

## 13. Önceliklendirilmiş öneriler

1. **P1** ACC-03: Metin düzenleme erişilebilirliği eksik, ekran okuyucu doğrulaması yok
2. **P2** ACC-01: Ekran okuyucu etkinken her karede tüm anlam ağacı yeniden kuruluyor
3. **P2** ACC-02: Erişilebilir ad ve canlı bölge değişikliği tek başına duyurulmuyor
4. **P2** ACC-04: Sistem yüksek karşıtlık, metin ölçeği ve azaltılmış hareket okunmuyor
5. **P2** [LAY-04](06-layout-and-components.md#lay-04): Varsayılan etiket sığmayınca okunamaz boyuta küçülüyor
6. **P2** [LAY-05](06-layout-and-components.md#lay-05): Pencereden uzun menünün öğelerine ulaşılamıyor
7. **P2** [INP-01](08-input-and-latency.md#inp-01): Yapıştırma satır sonu veya 512 bayt sınırında sessizce reddediliyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- NVDA, Anlatıcı, Orca, VoiceOver ile deneme.
- Karşıtlık oranı ve renk körlüğü incelemesi.

## 15. Genel değerlendirme

Doğru temel, eksik uygulama. Erişilebilirlik yasal gereklilik olan ürünlerde henüz kullanılamaz.
