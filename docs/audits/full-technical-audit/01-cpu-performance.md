# 01 · CPU performansı

**Puan: 76/100.** Küçük ve orta arayüzde çok hızlı. Önbellek sınırı aşılınca keskin uçurum var.

## 1. Yönetici özeti

- 200 etiketli 1080p karede ana iş parçacığı Vulkan'da 0,32 ms, DX12'de 0,40 ms harcıyor. Kontrol sayısı 1.000 altında CPU darboğaz değil.
- Asıl risk ortalama değil uçurum: metin önbelleği sınırı aşılınca kare maliyeti 0,16 ms'den 24,8 ms'ye çıkıyor (CPU-01).
- İkinci büyük gider, kaydırmada atlasın tümünü yeniden yüklemek (GPU-01).

## 2. Mevcut durum

- Her şey ana iş parçacığında: olay, yerleşim, sahne, metin, yükleme, sunum. Ayrı render iş parçacığı yok.
- Olay döngüsü `ControlFlow::Wait`. Yoklama veya zamanlayıcı yok. Kilit yalnızca `Worker` kuyruğunda, atomikler kimlik üretimi ve aygıt kaybında.
- FIFO sunumda ana iş parçacığı vsync'i bekliyor (240 Hz'de yaklaşık 4 ms). Bu CPU harcaması değil, engellenme.

## 3. İncelenen sistemler ve dosyalar

- `crates/ui/src/lib.rs` (`scene`, `input`, `semantics`), `crates/render/src/text.rs`, `crates/render/src/lib.rs` (CPU boyama), `crates/render/src/gpu.rs`, `crates/desktop/src/host.rs`

## 4. Test ve ölçüm yöntemi

- Ayrı mikro ölçümler: sahne, metin, olay, boyama (`headless`, 500 örneğe kadar, ısınma ayrı).
- Gerçek pencerede kare ölçümü (`frames`): duvar süresi, `GetThreadTimes` yerine iş parçacığı döngü sayacı.
- Örnekleme profilleyicisi kullanılmadı (ETW yönetici hakkı istiyor), bu yüzden profil yükü yok, ancak sürücü içi dağılım da görülemiyor.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Ağaç işlemleri (süreler µs):

| Senaryo (n) | Örnek | Ort. µs | p50 µs | p95 µs | p99 µs | Maks. µs | Tahsisat/işlem |
|---|---:|---:|---:|---:|---:|---:|---:|
| Sahne kurma (100) | 500 | 10,68 | 10,40 | 10,50 | 15,10 | 93,50 | 35 |
| Fare hareketi (100) | 500 | 1,54 | 1,30 | 1,50 | 2,40 | 82,50 | 0 |
| Sekme (100) | 500 | 0,24 | 0,20 | 0,30 | 0,40 | 0,50 | 0 |
| Tek metin değiştir (100) | 500 | 0,06 | 0,10 | 0,10 | 0,10 | 0,10 | 0 |
| Tüm sınırları değiştir (100) | 500 | 14,13 | 13,00 | 16,30 | 42,00 | 87,10 | 0 |
| Sahne kurma (1 000) | 500 | 60,03 | 58,20 | 65,60 | 96,70 | 133,90 | 35 |
| Fare hareketi (1 000) | 500 | 15,95 | 15,50 | 16,90 | 27,00 | 70,80 | 0 |
| Sekme (1 000) | 500 | 0,34 | 0,30 | 0,50 | 0,50 | 0,50 | 0 |
| Tek metin değiştir (1 000) | 500 | 0,06 | 0,10 | 0,10 | 0,10 | 0,10 | 0 |
| Tüm sınırları değiştir (1 000) | 500 | 142,81 | 134,70 | 199,30 | 241,70 | 314,90 | 0 |
| Sahne kurma (10 000) | 500 | 597,41 | 577,60 | 692,20 | 783,80 | 900,10 | 35 |
| Fare hareketi (10 000) | 500 | 195,59 | 187,50 | 242,40 | 312,40 | 418,90 | 0 |
| Sekme (10 000) | 500 | 0,35 | 0,30 | 0,50 | 0,50 | 0,50 | 0 |
| Tek metin değiştir (10 000) | 500 | 0,07 | 0,10 | 0,10 | 0,10 | 0,10 | 0 |
| Tüm sınırları değiştir (10 000) | 500 | 1 452,79 | 1 424,70 | 1 570,40 | 1 828,50 | 2 097,40 | 0 |
| Sahne kurma (100 000) | 63 | 14 330,59 | 14 301,50 | 15 230,20 | 16 073,60 | 16 073,60 | 35 |
| Fare hareketi (100 000) | 150 | 6 027,17 | 5 990,50 | 6 444,90 | 6 764,20 | 7 054,40 | 0 |
| Sekme (100 000) | 500 | 0,38 | 0,40 | 0,50 | 0,70 | 0,90 | 0 |
| Tek metin değiştir (100 000) | 500 | 0,07 | 0,10 | 0,10 | 0,10 | 4,30 | 0 |
| Tüm sınırları değiştir (100 000) | 40 | 22 816,83 | 22 680,90 | 23 718,20 | 23 917,80 | 23 917,80 | 0 |

Metin yolu:

| Senaryo (n) | Örnek | Ort. µs | p50 µs | p95 µs | p99 µs | Maks. µs | Tahsisat/işlem |
|---|---:|---:|---:|---:|---:|---:|---:|
| Soğuk etiket (14) | 500 | 20,93 | 18,60 | 37,80 | 48,50 | 111,10 | 35 |
| Önbellek isabeti (14) | 500 | 0,09 | 0,10 | 0,10 | 0,10 | 0,10 | 1 |
| Benzersiz etiket 1x (100) | 500 | 20,29 | 19,80 | 20,50 | 33,50 | 81,70 | 106 |
| Benzersiz etiket 1x (200) | 500 | 39,67 | 39,00 | 43,10 | 54,10 | 64,90 | 207 |
| Benzersiz etiket 1x (400) | 500 | 84,90 | 78,70 | 117,20 | 204,60 | 237,60 | 408 |
| Benzersiz etiket 1x (800) | 500 | 170,29 | 163,00 | 211,60 | 231,00 | 255,70 | 809 |
| Benzersiz etiket 1x (1 600) | 36 | 25 155,24 | 24 806,60 | 26 407,80 | 33 634,80 | 33 634,80 | 54 535 |
| Benzersiz etiket 1x (2 000) | 29 | 32 034,74 | 31 986,70 | 34 237,90 | 37 376,90 | 37 376,90 | 68 167 |
| Benzersiz etiket 1x (2 100) | 27 | 34 526,79 | 33 511,20 | 41 265,80 | 41 847,00 | 41 847,00 | 71 579 |
| Benzersiz etiket 1x (4 000) | 13 | 71 423,17 | 68 583,30 | 96 118,20 | 96 118,20 | 96 118,20 | 136 322 |
| Benzersiz etiket 2x (100) | 500 | 27,19 | 23,80 | 36,60 | 49,50 | 94,80 | 106 |
| Benzersiz etiket 2x (200) | 500 | 55,24 | 49,30 | 85,80 | 126,40 | 247,30 | 207 |
| Benzersiz etiket 2x (400) | 64 | 14 157,04 | 13 902,60 | 18 713,70 | 20 607,80 | 20 607,80 | 13 738 |
| Benzersiz etiket 2x (800) | 35 | 26 374,41 | 27 507,90 | 29 671,60 | 30 296,10 | 30 296,10 | 27 456 |
| Benzersiz etiket 2x (1 600) | 16 | 57 818,56 | 57 754,90 | 64 675,00 | 64 675,00 | 64 675,00 | 54 905 |
| Benzersiz etiket 2x (2 000) | 10 | 93 415,88 | 83 675,30 | 118 496,90 | 118 496,90 | 118 496,90 | 68 614 |
| Benzersiz etiket 2x (2 100) | 11 | 86 881,90 | 80 847,50 | 135 373,10 | 135 373,10 | 135 373,10 | 72 048 |
| Benzersiz etiket 2x (4 000) | 5 | 184 846,00 | 185 404,40 | 201 866,40 | 201 866,40 | 201 866,40 | 137 190 |
| Kısaltılmış etiket (64) | 500 | 35,56 | 29,00 | 53,80 | 75,40 | 121,30 | 261 |
| Kısaltılmış etiket (120) | 500 | 60,52 | 48,20 | 96,70 | 121,90 | 187,40 | 486 |
| Kısaltılmış etiket (140) | 381 | 2 364,35 | 2 231,90 | 3 053,60 | 4 136,80 | 6 565,60 | 6 727 |
| Kısaltılmış etiket (500) | 115 | 7 876,45 | 7 756,60 | 9 184,70 | 10 623,70 | 11 432,80 | 24 008 |

CPU rasterleştirme (n = dikey çözünürlük):

| Senaryo (n) | Örnek | Ort. µs | p50 µs | p95 µs | p99 µs | Maks. µs | Tahsisat/işlem |
|---|---:|---:|---:|---:|---:|---:|---:|
| Form (720) | 500 | 1 045,89 | 997,30 | 1 349,10 | 1 614,80 | 1 985,00 | 0 |
| 1000 etiket (720) | 42 | 21 545,07 | 21 327,10 | 23 592,90 | 24 561,20 | 24 561,20 | 0 |
| Tam ekran saydam (720) | 128 | 7 051,16 | 6 950,90 | 7 891,00 | 8 608,00 | 8 907,40 | 0 |
| Tam ekran görüntü (720) | 94 | 9 622,71 | 9 533,60 | 10 650,40 | 11 340,10 | 11 340,10 | 0 |
| Yalnız temizleme (720) | 500 | 67,66 | 55,90 | 122,70 | 132,50 | 168,10 | 0 |
| Form (1 080) | 500 | 1 739,03 | 1 686,70 | 2 097,30 | 2 203,60 | 2 426,10 | 0 |
| 1000 etiket (1 080) | 43 | 21 014,93 | 20 699,10 | 24 048,00 | 24 334,50 | 24 334,50 | 0 |
| Tam ekran saydam (1 080) | 57 | 15 892,92 | 15 755,80 | 17 732,60 | 18 399,40 | 18 399,40 | 0 |
| Tam ekran görüntü (1 080) | 38 | 23 709,19 | 23 263,90 | 28 820,80 | 29 000,30 | 29 000,30 | 0 |
| Yalnız temizleme (1 080) | 500 | 158,02 | 130,10 | 284,40 | 297,70 | 376,80 | 0 |
| Form (1 440) | 257 | 3 503,72 | 3 382,40 | 4 146,10 | 4 836,40 | 21 681,30 | 0 |
| 1000 etiket (1 440) | 25 | 36 444,89 | 34 948,10 | 41 611,90 | 43 441,00 | 43 441,00 | 0 |
| Tam ekran saydam (1 440) | 30 | 30 383,06 | 29 670,00 | 33 895,30 | 45 102,40 | 45 102,40 | 0 |
| Tam ekran görüntü (1 440) | 22 | 41 439,06 | 41 462,70 | 43 590,20 | 45 195,90 | 45 195,90 | 0 |
| Yalnız temizleme (1 440) | 500 | 389,44 | 337,80 | 674,90 | 967,60 | 1 108,50 | 0 |
| Form (2 160) | 106 | 8 552,80 | 8 141,90 | 10 366,20 | 13 310,10 | 25 610,90 | 0 |
| 1000 etiket (2 160) | 11 | 84 181,11 | 81 983,70 | 102 423,60 | 102 423,60 | 102 423,60 | 0 |
| Tam ekran saydam (2 160) | 15 | 62 009,33 | 61 641,70 | 64 997,60 | 64 997,60 | 64 997,60 | 0 |
| Tam ekran görüntü (2 160) | 11 | 86 646,18 | 85 553,80 | 106 141,80 | 106 141,80 | 106 141,80 | 0 |
| Yalnız temizleme (2 160) | 500 | 1 671,26 | 1 624,30 | 2 127,60 | 2 389,20 | 2 629,00 | 0 |

Ham veri: [headless-tree.csv](benchmark-data/raw/headless-tree.csv), [headless-text.csv](benchmark-data/raw/headless-text.csv), [headless-paint.csv](benchmark-data/raw/headless-paint.csv), [frames-backends.csv](benchmark-data/raw/frames-backends.csv).

## 6. Güçlü yönler

- Girdi işleme tahsisat yapmıyor.
- Sabit metinli karede sahne kurma 1.000 kontrol için 58 µs.
- Projenin kendi ölçümleri yeniden üretildi: 1.000 izli Stack 5,6 µs, kirli CPU boyama 4,2 µs, liste kaydırma 3,7 µs ([veri](benchmark-data/raw/project-measure-x3.csv)).

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [CPU-01](#cpu-01) | P1 | Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor | Ölçülmüş |
| [CPU-02](#cpu-02) | P2 | Sığmayan metin genişlikleri için 128 girişlik harita aynı uçurumu üretiyor | Ölçülmüş |
| [CPU-03](#cpu-03) | P2 | Her karede tüm sahne ve tüm kontroller yeniden dolaşılıyor | Ölçülmüş |
| [CPU-04](#cpu-04) | P2 | CPU rasterleştirici yarı saydam ve görüntü piksellerini skaler, tek iş parçacığında işliyor | Ölçülmüş |
| [CPU-05](#cpu-05) | P3 | İşaretçi hareketi ve toplu yerleşim kontrol sayısıyla doğrusal büyüyor | Ölçülmüş |
| [GPU-01](03-gpu-performance.md#gpu-01) | P1 | Kaydırma tüm glif atlasını her karede yeniden yüklüyor | Ölçülmüş |
| [INP-03](08-input-and-latency.md#inp-03) | P3 | Metin alanı değişmese de her karede yeniden şekillendiriliyor | Ölçülmüş |
| [ACC-01](18-accessibility-and-ux.md#acc-01) | P2 | Ekran okuyucu etkinken her karede tüm anlam ağacı yeniden kuruluyor | Ölçülmüş |
| [LAY-02](06-layout-and-components.md#lay-02) | P2 | Kontrolleri tek tek kaldırmak karesel | Ölçülmüş |
| [IDL-02](09-idle-and-power-efficiency.md#idl-02) | P3 | Küçük periyodik güncellemede GPU yolu CPU yolundan 2,5 kat fazla işlemci harcıyor | Ölçülmüş |

<a id="cpu-01"></a>
### CPU-01 · Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor

- **Önem:** P1 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/render/src/text.rs:280](../../../crates/render/src/text.rs#L280)
- **Açıklama:** `Text::raster` 8 MiB veya 2048 girişte önbelleğin tamamını ve glif önbelleğini siler. Görünür metin kümesi sınırı aşarsa her kare bütün etiketleri yeniden şekillendirir ve çizer.
- **Yeniden üretim:** harness `headless text`, `scene_unique_labels_x1` ve `_x2`. Gerçek uygulama: `app dense 1500`.
- **Kanıt:** Benzersiz etiket sayısı 800'den 1600'e çıkınca kare p50 değeri 0,163 ms'den 24,8 ms'ye sıçrıyor (4K@%200: 200 → 0,049 ms, 400 → 13,9 ms, 4000 → 185 ms). Kare başına 32–177 MB tahsisat. Gerçek pencerede 1500 yoğun etiketle tuştan ekrana süre 4,6 ms yerine 17 ms, ilk kare 62 ms.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="cpu-02"></a>
### CPU-02 · Sığmayan metin genişlikleri için 128 girişlik harita aynı uçurumu üretiyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/render/src/text.rs:238](../../../crates/render/src/text.rs#L238)
- **Açıklama:** Kısaltılan (elide) veya küçültülen metinlerin aday genişlikleri 128 girişte topluca siliniyor. Dosya adı sütunu olan bir tabloda bu eşik kolay aşılır.
- **Yeniden üretim:** harness `headless text`, `scene_elided` ve `scene_shrunk`.
- **Kanıt:** Kısaltılmış 120 etiket 48 µs, 140 etiket 2,23 ms, 500 etiket 7,76 ms. Küçültülmüş etiketlerde 37 µs, 2,03 ms ve 8,12 ms.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="cpu-03"></a>
### CPU-03 · Her karede tüm sahne ve tüm kontroller yeniden dolaşılıyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/ui/src/lib.rs:654](../../../crates/ui/src/lib.rs#L654), [crates/ui/src/lib.rs:389](../../../crates/ui/src/lib.rs#L389)
- **Açıklama:** Hasar yalnızca CPU boyamasını sınırlıyor. `Ui::scene` her karede bütün kontrolleri gezer, her biri için kırpma, tema ve etkinlik yolunu yeniden hesaplar.
- **Yeniden üretim:** harness `headless tree` ve `data`; `frames vulkan quads/anim N`.
- **Kanıt:** Çoğu ekran dışı 1k/10k/100k kontrolde sahne kurulumu 0,058 / 0,578 / 14,3 ms. 100k görünür hareketli kutuda sahne 35,5 ms, 26 fps. 1000 seviye derinlikte 25 ms, 3000 seviyede 260 ms (O(d²)).
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

<a id="cpu-04"></a>
### CPU-04 · CPU rasterleştirici yarı saydam ve görüntü piksellerini skaler, tek iş parçacığında işliyor

- **Önem:** P2 · **Tür:** Ölçülmüş · **Güven:** Orta
- **Konum:** [crates/render/src/lib.rs:175](../../../crates/render/src/lib.rs#L175)
- **Açıklama:** Opak dolgu hızlı yola sahip, ancak alfa karışımı, metin ve görüntü piksel piksel işleniyor.
- **Yeniden üretim:** harness `headless paint`.
- **Kanıt:** 1080p'de tam ekran yarı saydam 15,8 ms, görüntü 23,3 ms, 1000 etiket 20,7 ms. 4K'da 61,6 / 85,6 / 82,0 ms. Buna karşın yalnızca opak form 1,69 ms (1080p).
- **Etkilenen:** CPU arka ucu, tüm platformlar

<a id="cpu-05"></a>
### CPU-05 · İşaretçi hareketi ve toplu yerleşim kontrol sayısıyla doğrusal büyüyor

- **Önem:** P3 · **Tür:** Ölçülmüş · **Güven:** Yüksek
- **Konum:** [crates/ui/src/lib.rs:436](../../../crates/ui/src/lib.rs#L436), [crates/ui/src/lib.rs:409](../../../crates/ui/src/lib.rs#L409)
- **Açıklama:** Vuruş testi `order` listesini sondan başa tarar. Uzamsal dizin yok.
- **Yeniden üretim:** harness `headless tree`, `pointer_move_*`.
- **Kanıt:** 1k: 15,5 µs, 10k: 187 µs, 100k: 6,0 ms.
- **Etkilenen:** Tüm platformlar, tüm arka uçlar

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- **CPU-01:** Tahliye politikası LRU değil tam temizlik. Kullanılan kareye ait girişler korunmuyor. Etiket başına tam renkli RGBA bitmap tutulması bütçeyi 4 kat hızlı dolduruyor.
- **CPU-02:** Sabit ve küçük kapasite ile tam temizlik. Ayrıca kısaltma her adayı ayrı girişte tutuyor.
- **CPU-03:** Alt ağaç bazında önbellek veya kirli bayrağı yok. Ata zinciri her kontrol için baştan yürünüyor.
- **CPU-04:** Piksel başına kayan nokta kapsama hesabı, kanal başına bölme, SIMD veya satır bölüşümü yok.
- **CPU-05:** Düz HashMap ile sıra vektörü. Uzamsal veya hiyerarşik yapı yok.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- **CPU-01:** Kare numaralı LRU veya iki kuşaklı tahliye: son karede kullanılan girişler asla silinmesin, bütçe ölçekle büyüsün. SwashCache ayrı yönetilsin.
- **CPU-02:** CPU-01 ile aynı tahliye yapısını kullan. Kısaltma sonucunu (metin, boyut, genişlik) anahtarıyla doğrudan sakla.
- **CPU-03:** Tek geçişte ata bilgisini yığınla taşı (O(n)), sonra alt ağaç sahne önbelleği ekle.
- **CPU-04:** Bölmesiz tamsayı karışım, opak glif atlama, satır bazlı SIMD. Sonra isteğe bağlı satır bantları.
- **CPU-05:** Grup sınırlarıyla erken eleme.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- **CPU-01:** Ölçülmüş üst sınır: önbelleğe sığan kare ile sığmayan kare arasındaki fark (1600 etikette yaklaşık 24 ms/kare, 150 kat).
- **CPU-02:** Ölçülmüş: 140–500 etikette 2–8 ms/kare.
- **CPU-03:** Derin ağaçta O(d²) → O(d) (ölçülmüş eğriye göre 1000 seviyede yaklaşık 25 ms). Sığ ve küçük ağaçta kazanç ihmal edilebilir.
- **CPU-04:** Tahmin: skalerden SIMD'ye 3–8 kat. Doğrulanmadı.
- **CPU-05:** 10k altında kazanç görünmez (0,2 ms altında). 100k'da en çok 6 ms/olay.

## 11. Uygulama zorluğu

- **CPU-01:** Düşük
- **CPU-02:** Düşük
- **CPU-03:** Orta
- **CPU-04:** Orta
- **CPU-05:** Orta

## 12. Değişiklik riskleri

- **CPU-01:** Bütçe gevşerse RAM artar. Tahliye hatası bayat görüntü üretebilir. Piksel karşılaştırma testi gerekir.
- **CPU-02:** CPU-01 ile aynı.
- **CPU-03:** Kırpma ve tema mirası değişebilir. Artımlı ile tam karşılaştırma fuzz'ı şart.
- **CPU-04:** Yuvarlama farkı GPU ile piksel eşleşme testlerini bozabilir. `unsafe` yasağı taşınabilir SIMD seçimini etkiler.
- **CPU-05:** Z sırası ve panel engelleme davranışı değişebilir.

## 13. Önceliklendirilmiş öneriler

1. **P1** CPU-01: Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor
2. **P1** [GPU-01](03-gpu-performance.md#gpu-01): Kaydırma tüm glif atlasını her karede yeniden yüklüyor
3. **P2** CPU-02: Sığmayan metin genişlikleri için 128 girişlik harita aynı uçurumu üretiyor
4. **P2** CPU-03: Her karede tüm sahne ve tüm kontroller yeniden dolaşılıyor
5. **P2** CPU-04: CPU rasterleştirici yarı saydam ve görüntü piksellerini skaler, tek iş parçacığında işliyor
6. **P2** [ACC-01](18-accessibility-and-ux.md#acc-01): Ekran okuyucu etkinken her karede tüm anlam ağacı yeniden kuruluyor
7. **P2** [LAY-02](06-layout-and-components.md#lay-02): Kontrolleri tek tek kaldırmak karesel
8. **P3** CPU-05: İşaretçi hareketi ve toplu yerleşim kontrol sayısıyla doğrusal büyüyor
9. **P3** [INP-03](08-input-and-latency.md#inp-03): Metin alanı değişmese de her karede yeniden şekillendiriliyor
10. **P3** [IDL-02](09-idle-and-power-efficiency.md#idl-02): Küçük periyodik güncellemede GPU yolu CPU yolundan 2,5 kat fazla işlemci harcıyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Sürücü iş parçacıklarının işlev düzeyinde profili (ETW yok).
- Düşük çekirdekli veya düşük saatli işlemcide davranış.

## 15. Genel değerlendirme

Tipik form ve tablo ekranlarında CPU tarafı güçlü. CPU-01 ve GPU-01 giderilmeden metin yoğun, yüksek çözünürlüklü ekranlar için güvenilir değil. Render iş parçacığı eklemek şu an gerekli değil.
