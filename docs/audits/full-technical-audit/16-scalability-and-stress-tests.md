# 16 · Ölçeklenebilirlik ve stres

**Puan: 64/100.** Veri ölçeğinde mükemmel, görünür öğe ve kontrol ölçeğinde sınırlı.

## 1. Yönetici özeti

- Veri satırı ölçeği sorunsuz: 100 ile 100 milyon satır arasında aynı maliyet.
- Görünür öğe ölçeği 10.000 kutuya kadar 240 fps, 100.000'de 26–39 fps.
- Benzersiz metin ölçeği ilk kırılan yer: 1080p'de geniş etiketlerle 800–1.200 arasında atlas doluyor.

## 2. Mevcut durum

Darboğaz sırası: önce metin önbelleği ve atlas, sonra sahne kurulumu (CPU), en son GPU.

## 3. İncelenen sistemler ve dosyalar

- `crates/ui/src/lib.rs`, `crates/render/src/{text,gpu}.rs`

## 4. Test ve ölçüm yöntemi

- 100/1k/10k/100k öğe, 720p–4K, dört arka uç, sürekli boyutlandırma. Zaman aşımı ve süreç sınırı bütün komutlarda etkin.
- 720p, 1440p ve 4K pencereleri ekran 1080p iken açıldı. Görünmeyen alan birleştirici tarafından kırpılabilir.

Ortam, tekrar sayıları ve komutlar [24-benchmark-baseline.md](24-benchmark-baseline.md) içinde.

## 5. Benchmark sonuçları

Öğe sayısı, saydam katman ve CPU arka ucu:

| Senaryo | Boyut | Kare/sn | Aralık p50 ms | p95 | p99 | Maks. | İş parç. CPU p50 ms | Yükleme MB | WS MiB | Ayr. VRAM | Commit |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| vulkan quads 100 | 1920×1080 | 245 | 4,16 | 4,23 | 4,50 | 4,51 | 0,28 | 0,00 | 132 | 71 | 118 |
| vulkan anim 100 | 1920×1080 | 246 | 4,17 | 4,23 | 4,40 | 4,43 | 0,29 | 0,00 | 132 | 71 | 118 |
| vulkan quads 1000 | 1920×1080 | 245 | 4,16 | 4,22 | 4,28 | 4,32 | 0,43 | 0,00 | 132 | 71 | 118 |
| vulkan anim 1000 | 1920×1080 | 244 | 4,17 | 4,27 | 4,40 | 4,41 | 0,52 | 0,00 | 132 | 71 | 118 |
| vulkan quads 10000 | 1920×1080 | 244 | 4,16 | 4,22 | 4,39 | 4,49 | 1,79 | 0,00 | 138 | 71 | 118 |
| vulkan anim 10000 | 1920×1080 | 244 | 4,17 | 4,21 | 4,34 | 4,56 | 2,70 | 0,00 | 138 | 71 | 118 |
| vulkan quads 100000 | 1920×1080 | 39 | 25,45 | 26,67 | 28,02 | 31,41 | 24,89 | 0,00 | 189 | 95 | 151 |
| vulkan anim 100000 | 1920×1080 | 26 | 37,27 | 40,84 | 43,29 | 43,96 | 36,66 | 0,00 | 182 | 95 | 151 |
| vulkan overdraw 1 | 1920×1080 | 246 | 4,16 | 4,24 | 4,68 | 4,79 | 0,23 | 0,00 | 132 | 79 | 127 |
| vulkan overdraw 1 | 3840×2160 | 245 | 4,17 | 4,39 | 4,78 | 5,36 | 0,32 | 0,00 | 132 | 190 | 238 |
| vulkan overdraw 10 | 1920×1080 | 245 | 4,16 | 4,65 | 4,94 | 5,07 | 0,34 | 0,00 | 131 | 71 | 118 |
| vulkan overdraw 10 | 3840×2160 | 244 | 4,17 | 4,27 | 4,42 | 4,43 | 0,22 | 0,00 | 132 | 190 | 238 |
| vulkan overdraw 50 | 1920×1080 | 244 | 4,16 | 4,24 | 4,73 | 4,84 | 0,27 | 0,00 | 132 | 73 | 120 |
| vulkan overdraw 50 | 3840×2160 | 149 | 6,95 | 7,40 | 8,05 | 16,83 | 0,21 | 0,00 | 133 | 190 | 238 |
| cpu anim 100 | 1920×1080 | 481 | 2,09 | 2,97 | 3,12 | 3,19 | 1,26 | 0,00 | 23 | 0 | 0 |
| cpu anim 1000 | 1920×1080 | 240 | 4,16 | 4,32 | 4,52 | 4,52 | 3,56 | 0,00 | 24 | 0 | 0 |
| cpu anim 10000 | 1920×1080 | 34 | 29,10 | 29,81 | 30,09 | 30,09 | 28,58 | 0,00 | 27 | 0 | 0 |

Sürekli boyutlandırma ve yoğun metin (atlas dolan koşular tabloda yok, ham veride `atlas full`):

| Senaryo | Boyut | Kare/sn | Aralık p50 ms | p95 | p99 | Maks. | İş parç. CPU p50 ms | Yükleme MB | WS MiB | Ayr. VRAM | Commit |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| vulkan resize 200 | 1280×800 | 116 | 8,42 | 10,50 | 12,18 | 13,16 | 5,65 | 0,00 | 134 | 50 | 90 |
| dx12 resize 200 | 1280×800 | 230 | 4,22 | 5,70 | 7,30 | 8,20 | 2,17 | 0,00 | 108 | 61 | 93 |
| cpu resize 200 | 1280×800 | 174 | 5,99 | 6,99 | 7,36 | 8,02 | 5,43 | 0,00 | 21 | 0 | 0 |
| vulkan labels 400 | 1920×1080 | 259 | 4,16 | 4,23 | 4,37 | 4,37 | 0,37 | 0,00 | 138 | 73 | 121 |
| vulkan labels 800 | 1920×1080 | 259 | 4,16 | 4,21 | 4,24 | 4,24 | 0,49 | 0,00 | 140 | 89 | 137 |
| vulkan labels 150 | 3840×2160 | 259 | 4,16 | 4,23 | 4,37 | 4,37 | 0,29 | 0,00 | 139 | 206 | 254 |
| vulkan scroll 8 | 3840×2160 | 254 | 4,15 | 4,62 | 5,82 | 5,82 | 1,32 | 3,50 | 140 | 188 | 236 |
| vulkan scroll 12 | 3840×2160 | 248 | 4,16 | 4,30 | 9,06 | 9,06 | 1,85 | 5,66 | 160 | 204 | 260 |

Çok pencere: aynı süreçte desteklenmiyor. İki süreç bağımsız ölçekleniyor (rapor 02).

Ham veri: [frames-elements.csv](benchmark-data/raw/frames-elements.csv), [frames-limits.csv](benchmark-data/raw/frames-limits.csv), [frames-resolution.csv](benchmark-data/raw/frames-resolution.csv), [headless-tree.csv](benchmark-data/raw/headless-tree.csv), [headless-data.csv](benchmark-data/raw/headless-data.csv).

## 6. Güçlü yönler

- 10.000 hareketli kutu Vulkan'da 244 fps, CPU 2,7 ms/kare.
- Çözünürlük artışı CPU maliyetini değiştirmiyor (statik kare 0,31 ms, 1080p–4K).
- DX12 sürekli boyutlandırmada 230 fps.

## 7. Tespit edilen problemler

| Kimlik | Önem | Bulgu | Tür |
|---|---|---|---|
| [CPU-01](01-cpu-performance.md#cpu-01) | P1 | Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor | Ölçülmüş |
| [CPU-03](01-cpu-performance.md#cpu-03) | P2 | Her karede tüm sahne ve tüm kontroller yeniden dolaşılıyor | Ölçülmüş |
| [GPU-01](03-gpu-performance.md#gpu-01) | P1 | Kaydırma tüm glif atlasını her karede yeniden yüklüyor | Ölçülmüş |
| [GPU-02](03-gpu-performance.md#gpu-02) | P1 | Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor | Ölçülmüş |
| [LAY-02](06-layout-and-components.md#lay-02) | P2 | Kontrolleri tek tek kaldırmak karesel | Ölçülmüş |
| [ACC-01](18-accessibility-and-ux.md#acc-01) | P2 | Ekran okuyucu etkinken her karede tüm anlam ağacı yeniden kuruluyor | Ölçülmüş |
| [CPU-05](01-cpu-performance.md#cpu-05) | P3 | İşaretçi hareketi ve toplu yerleşim kontrol sayısıyla doğrusal büyüyor | Ölçülmüş |

Ortak kökü başka raporda olan bulgular orada ayrıntılandırılmıştır ve kazançları yalnızca orada sayılır.

## 8. Kök nedenler

- Bu rapora özgü madde yok. Bağlı bulgulara bakın.

## 9. Potansiyel optimizasyonlar

Hiçbiri uygulanmadı.

- Bu rapora özgü madde yok. Bağlı bulgulara bakın.

## 10. Beklenen kazanımlar

"Ölçülmüş" ibaresi yoksa değer doğrulanmamış tahmindir.

- Bu rapora özgü madde yok. Bağlı bulgulara bakın.

## 11. Uygulama zorluğu

- Bu rapora özgü madde yok. Bağlı bulgulara bakın.

## 12. Değişiklik riskleri

- Bu rapora özgü madde yok. Bağlı bulgulara bakın.

## 13. Önceliklendirilmiş öneriler

1. **P1** [CPU-01](01-cpu-performance.md#cpu-01): Metin bitmap önbelleği sınır aşılınca her karede tamamen boşaltılıyor
2. **P1** [GPU-01](03-gpu-performance.md#gpu-01): Kaydırma tüm glif atlasını her karede yeniden yüklüyor
3. **P1** [GPU-02](03-gpu-performance.md#gpu-02): Sahne sınırı aşımı aygıt kaybı sayılıyor ve kalıcı CPU moduna düşürüyor
4. **P2** [CPU-03](01-cpu-performance.md#cpu-03): Her karede tüm sahne ve tüm kontroller yeniden dolaşılıyor
5. **P2** [LAY-02](06-layout-and-components.md#lay-02): Kontrolleri tek tek kaldırmak karesel
6. **P2** [ACC-01](18-accessibility-and-ux.md#acc-01): Ekran okuyucu etkinken her karede tüm anlam ağacı yeniden kuruluyor
7. **P3** [CPU-05](01-cpu-performance.md#cpu-05): İşaretçi hareketi ve toplu yerleşim kontrol sayısıyla doğrusal büyüyor

Sıra ve bağımlılıklar [23-optimization-roadmap.md](23-optimization-roadmap.md) içinde.

## 14. Doğrulanamayan noktalar

- Vulkan sürekli boyutlandırmada 116 fps, aralık p99 12 ms. Payın ne kadarı sürücüde bilinmiyor.
- Yüzlerce büyük dokulu sahne: UI'da görüntü bileşeni yok.

## 15. Genel değerlendirme

Büyük veri için hazır, büyük ve yoğun görünür arayüz için CPU-01, GPU-01 ve GPU-02 düzeltilmeli.
