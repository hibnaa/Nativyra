# 06 · Yerleşim ve bileşenler

**Puan: 48/100.** Sanallaştırma çok iyi. Gerçek bir yerleşim ağacı yok.

## 1. Yönetici özeti

- Yerleşim hesaplayıcıları doğru ve hızlı: 200.000 rastgele Stack durumunda boşluk veya taşma hatası yok.
- Ancak kontrollere bağlı bir yerleşim ağacı yok. Uygulama sınırları elle atıyor.
- Tablo ve liste sanallaştırması satır sayısından bağımsız: 100 milyon satırda bile çizim 38 µs.

## 2. Mevcut durum

- Stack, Flow (sarma), Grid ve görünür aralık hesaplayıcıları var. İçerikten boyutlandırma ve bağlama (anchor) yok.
- Bileşenler: etiket, düğme, metin alanı, grup, panel, sanal liste, tablo, kaydırma çubuğu, menü.

## 3. İncelenen sistemler ve dosyalar

- `crates/layout/src/lib.rs`, `crates/ui/src/{lib,list,table,menu,scroll}.rs`

## 4. Test ve ölçüm yöntemi

- Rastgele girdiyle değişmez denetimi (`probe`).
- Derinlik ve genişlik ölçekleme (`headless tree`, `data`).

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

| Senaryo (n) | Örnek | Ort. µs | p50 µs | p95 µs | p99 µs | Maks. µs | Tahsisat/işlem |
|---|---:|---:|---:|---:|---:|---:|---:|
| Derin ağaç sahne (10) | 500 | 5,03 | 4,90 | 5,10 | 9,00 | 10,70 | 14 |
| Derin ağaç fare (10) | 500 | 0,65 | 0,40 | 1,30 | 1,40 | 5,90 | 0 |
| Derin ağaç sahne (100) | 500 | 253,74 | 243,40 | 307,20 | 365,10 | 408,50 | 107 |
| Derin ağaç fare (100) | 500 | 9,79 | 10,40 | 11,50 | 14,70 | 19,00 | 0 |
| Derin ağaç sahne (1 000) | 36 | 25 152,59 | 25 023,10 | 26 917,10 | 30 321,30 | 30 321,30 | 1 010 |
| Derin ağaç fare (1 000) | 500 | 119,58 | 121,60 | 159,60 | 188,30 | 204,40 | 0 |
| Derin ağaç sahne (3 000) | 5 | 259 732,92 | 259 326,60 | 264 902,90 | 264 902,90 | 264 902,90 | 3 012 |
| Derin ağaç fare (3 000) | 500 | 455,40 | 461,70 | 574,30 | 612,30 | 668,00 | 0 |
| Tablo çizimi (100) | 500 | 38,59 | 37,70 | 41,60 | 61,40 | 91,00 | 455 |
| Tablo kaydırma + sahne (100) | 500 | 92,87 | 88,30 | 136,60 | 149,20 | 175,10 | 841 |
| Tablo çizimi (10 000) | 500 | 38,83 | 38,20 | 40,70 | 55,50 | 84,50 | 455 |
| Tablo kaydırma + sahne (10 000) | 500 | 94,43 | 88,60 | 128,30 | 194,10 | 235,20 | 834 |
| Tablo çizimi (1 000 000) | 500 | 38,48 | 38,00 | 41,80 | 51,70 | 63,70 | 455 |
| Tablo kaydırma + sahne (1 000 000) | 500 | 89,64 | 88,10 | 96,10 | 110,90 | 152,50 | 834 |
| Tablo çizimi (100 000 000) | 500 | 38,38 | 37,90 | 41,60 | 49,70 | 67,40 | 455 |
| Tablo kaydırma + sahne (100 000 000) | 500 | 91,59 | 88,80 | 99,60 | 148,70 | 246,30 | 834 |
| Liste  diğer kontrol sayısı (0) | 500 | 4,32 | 3,70 | 4,60 | 8,10 | 122,50 | 3 |
| Liste  diğer kontrol sayısı (1 000) | 500 | 14,78 | 14,10 | 14,60 | 41,10 | 142,70 | 3 |
| Liste  diğer kontrol sayısı (10 000) | 500 | 109,54 | 106,50 | 125,90 | 144,90 | 164,30 | 3 |
| Liste  diğer kontrol sayısı (100 000) | 500 | 1 071,75 | 1 041,40 | 1 173,90 | 1 456,80 | 1 768,60 | 3 |
| Stack değişen (100) | 500 | 0,58 | 0,60 | 0,60 | 0,60 | 0,60 | 0 |
| Stack önbellek (100) | 500 | 0,11 | 0,10 | 0,20 | 0,20 | 0,20 | 0 |
| Stack değişen (1 000) | 500 | 6,10 | 6,00 | 6,10 | 9,20 | 34,10 | 0 |
| Stack önbellek (1 000) | 500 | 0,83 | 0,80 | 0,90 | 1,30 | 1,70 | 0 |
| Stack değişen (10 000) | 500 | 57,50 | 56,50 | 61,80 | 76,60 | 94,50 | 0 |
| Stack önbellek (10 000) | 500 | 8,17 | 8,10 | 8,20 | 10,70 | 14,00 | 0 |
| Stack değişen (100 000) | 500 | 598,35 | 585,40 | 682,00 | 721,10 | 848,70 | 0 |
| Stack önbellek (100 000) | 500 | 84,12 | 79,20 | 113,20 | 174,60 | 223,80 | 0 |

| Senaryo (n) | Örnek | Ort. µs | p50 µs | p95 µs | p99 µs | Maks. µs | Tahsisat/işlem |
|---|---:|---:|---:|---:|---:|---:|---:|
| Oluşturma (100) | 1 | 84,60 | 84,60 | 84,60 | 84,60 | 84,60 | 113 |
| Birini sil/ekle (100) | 500 | 3,65 | 3,60 | 3,70 | 3,90 | 25,70 | 2 |
| Tek tek sil (100) | 1 | 204,10 | 204,10 | 204,10 | 204,10 | 204,10 | 100 |
| Grup sil (100) | 1 | 11,00 | 11,00 | 11,00 | 11,00 | 11,00 | 6 |
| Oluşturma (1 000) | 1 | 606,60 | 606,60 | 606,60 | 606,60 | 606,60 | 1 020 |
| Birini sil/ekle (1 000) | 500 | 35,87 | 33,90 | 42,20 | 60,60 | 74,10 | 2 |
| Tek tek sil (1 000) | 1 | 17 588,50 | 17 588,50 | 17 588,50 | 17 588,50 | 17 588,50 | 1 000 |
| Grup sil (1 000) | 1 | 123,00 | 123,00 | 123,00 | 123,00 | 123,00 | 9 |
| Oluşturma (10 000) | 1 | 5 321,20 | 5 321,20 | 5 321,20 | 5 321,20 | 5 321,20 | 10 027 |
| Birini sil/ekle (10 000) | 500 | 470,61 | 446,80 | 578,00 | 779,20 | 822,50 | 2 |
| Tek tek sil (10 000) | 1 | 2 308 091,50 | 2 308 091,50 | 2 308 091,50 | 2 308 091,50 | 2 308 091,50 | 10 000 |
| Grup sil (10 000) | 1 | 1 612,40 | 1 612,40 | 1 612,40 | 1 612,40 | 1 612,40 | 13 |
| Oluşturma (100 000) | 1 | 50 676,70 | 50 676,70 | 50 676,70 | 50 676,70 | 50 676,70 | 100 033 |
| Birini sil/ekle (100 000) | 56 | 16 189,45 | 16 137,20 | 17 172,40 | 18 863,20 | 18 863,20 | 2 |
| Grup sil (100 000) | 1 | 32 820,90 | 32 820,90 | 32 820,90 | 32 820,90 | 32 820,90 | 16 |

Ham veri: [headless-data.csv](benchmark-data/raw/headless-data.csv), [headless-tree.csv](benchmark-data/raw/headless-tree.csv), [probe.csv](benchmark-data/raw/probe.csv).

## 6. Güçlü yönler

- Geri dönüştürülen satırlar yeni kimlik alıyor, eski olaylar yanlış satıra gitmiyor.
- Stack sonucu önbellekli, 1.000 iz 0,8 µs.
- 2.187 aşırı geometri durumunda (NaN, sonsuz, çok büyük) panik yok.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [LAY-01](#lay-01) | P1 | Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor | Statik |
| [LAY-02](#lay-02) | P2 | Kontrolleri tek tek kaldırmak karesel | Ölçülmüş |
| [LAY-04](#lay-04) | P2 | Varsayılan etiket sığmayınca okunamaz boyuta küçülüyor | Ölçülmüş |
| [LAY-05](#lay-05) | P2 | Pencereden uzun menünün öğelerine ulaşılamıyor | Ölçülmüş |
| [LAY-03](#lay-03) | P3 | Sanal liste, kendi dışındaki tüm kontrollerle doğrusal maliyetli | Ölçülmüş |
| [CPU-03](01-cpu-performance.md#cpu-03) | P2 | Her karede tüm sahne ve tüm kontroller yeniden dolaşılıyor | Ölçülmüş |
| [CPU-05](01-cpu-performance.md#cpu-05) | P3 | İşaretçi hareketi ve toplu yerleşim kontrol sayısıyla doğrusal büyüyor | Ölçülmüş |
| [FEA-04](10-feature-audit.md#fea-04) | P2 | Yaygın bileşenler ve yerelleştirme eksik | Statik |

<a id="lay-01"></a>
### LAY-01 · Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor

- **Önem:** P1 · **Tür:** Statik · **Güven:** Yüksek
- **Konum:** [crates/desktop/src/lib.rs:25](../../../crates/desktop/src/lib.rs#L25), [crates/ui/src/lib.rs:370](../../../crates/ui/src/lib.rs#L370)
- **Açıklama:** `layout` yalnızca boyut değişince çağrılıyor. Metin, DPI veya görünürlük değişimi otomatik yeniden yerleşim başlatmıyor. Grubun taşınması çocukları taşımıyor.
- **Yeniden üretim:** Kod incelemesi ve karşılaştırma uygulamasının yazılması.
- **Kanıt:** Karşılaştırma uygulamasında yerleşim, kaydırma ve klavye elle bağlandı.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="lay-02"></a>
### LAY-02 · Kontrolleri tek tek kaldırmak karesel

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/ui/src/lib.rs:315](../../../crates/ui/src/lib.rs#L315)
- **Açıklama:** Her `remove` tüm sırayı iki kez tarar ve her kontrol için ata yolunu yürür.
- **Yeniden üretim:** harness `headless tree`, `remove_all_individually`.
- **Kanıt:** 1k: 17,6 ms, 10k: 2.308 ms. Grup olarak kaldırma aynı 10k için 1,6 ms.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="lay-04"></a>
### LAY-04 · Varsayılan etiket sığmayınca okunamaz boyuta küçülüyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/ui/src/lib.rs:749](../../../crates/ui/src/lib.rs#L749)
- **Açıklama:** 14 px metin 80 px hücrede 6 px yüksekliğinde çiziliyor, 1 px'e kadar inebiliyor.
- **Yeniden üretim:** harness `probe`, `default_label_keeps_readable_size`.
- **Kanıt:** 6 px yükseklik ölçüldü.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="lay-05"></a>
### LAY-05 · Pencereden uzun menünün öğelerine ulaşılamıyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/ui/src/menu.rs:57](../../../crates/ui/src/menu.rs#L57)
- **Açıklama:** Panel pencereye kırpılıyor, içerik kaydırılamıyor.
- **Yeniden üretim:** harness `probe`, `menu_taller_than_window_is_reachable`.
- **Kanıt:** 40 öğeden 10'u klavyeyle erişilebilir.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="lay-03"></a>
### LAY-03 · Sanal liste, kendi dışındaki tüm kontrollerle doğrusal maliyetli

- **Önem:** P3 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/ui/src/list.rs:107](../../../crates/ui/src/list.rs#L107)
- **Açıklama:** Her gösterimde sıra vektörü baştan süzülüyor.
- **Yeniden üretim:** harness `headless data`, `list_scroll_with_other_controls`.
- **Kanıt:** 0/1k/10k/100k diğer kontrol: 3,7 / 14 / 107 / 1.041 µs.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **LAY-01:** Yerleşim kutuları (Stack, Flow, Grid) saf hesaplayıcı, kontrollere bağlı değil.
- **LAY-02:** Çocuk listesi yok, silme O(n).
- **LAY-04:** Varsayılan `elide=false` küçültme demek, alt sınır yok.
- **LAY-05:** Menüde kaydırma yok (proje belleğinde bilinen eksik).
- **LAY-03:** Sıra düz vektörde tutuluyor.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **LAY-01:** Mevcut hesaplayıcılar üzerinde isteğe bağlı düğüm ağacı: ölçme, yerleştirme, kirli yayılım.
- **LAY-02:** Çocuk dizini tut veya toplu kaldırma API'si ekle.
- **LAY-04:** Varsayılanı kısaltma yap veya en küçük punto koy.
- **LAY-05:** Menü gövdesini sanal listeyle kaydır.
- **LAY-03:** Satır kimlikleri değişmediyse sıraya dokunma.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **LAY-01:** Geliştirici verimliliği ve doğruluk.
- **LAY-02:** Ölçülmüş üst sınır: 10k'da 2,3 s → yaklaşık 2 ms (grup yolu).
- **LAY-04:** Okunabilirlik ve erişilebilirlik.
- **LAY-05:** İşlevsellik.
- **LAY-03:** 10k altında 0,1 ms. Düşük öncelik.

## 11. Uygulama zorluğu

- **LAY-01:** Yüksek
- **LAY-02:** Düşük
- **LAY-04:** Düşük
- **LAY-05:** Düşük
- **LAY-03:** Düşük

## 12. Değişiklik riskleri

- **LAY-01:** Büyük mimari değişiklik, API kırar.
- **LAY-02:** Odak ve yakalama temizliği sırası.
- **LAY-04:** Mevcut görünümler değişir (davranış değişikliği).
- **LAY-05:** Düşük.
- **LAY-03:** Sekme sırası.

## 13. Önceliklendirilmiş öneriler

1. **P1** LAY-01: Yerleşim ağacı ve içerikten boyutlandırma yok, sınırlar elle ve pencere koordinatında veriliyor
2. **P2** LAY-02: Kontrolleri tek tek kaldırmak karesel
3. **P2** LAY-04: Varsayılan etiket sığmayınca okunamaz boyuta küçülüyor
4. **P2** LAY-05: Pencereden uzun menünün öğelerine ulaşılamıyor
5. **P2** [CPU-03](01-cpu-performance.md#cpu-03): Her karede tüm sahne ve tüm kontroller yeniden dolaşılıyor
6. **P2** [FEA-04](10-feature-audit.md#fea-04): Yaygın bileşenler ve yerelleştirme eksik
7. **P3** LAY-03: Sanal liste, kendi dışındaki tüm kontrollerle doğrusal maliyetli
8. **P3** [CPU-05](01-cpu-performance.md#cpu-05): İşaretçi hareketi ve toplu yerleşim kontrol sayısıyla doğrusal büyüyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Değişken yükseklikli satırlar (özellik yok).
- Kullanıcı testleriyle algılanan yerleşim davranışı.

## 15. Genel değerlendirme

Veri listesi uygulamaları için güçlü bir çekirdek. Genel amaçlı arayüz kütüphanesi olmak için LAY-01 zorunlu.
