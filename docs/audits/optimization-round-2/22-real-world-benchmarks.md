# 22 · Gerçekçi uygulamalar

İstenen senaryolar mevcut programlara eşlendi, her biri için ayrı uygulama yazılmadı.

| Senaryo | Program |
|---|---|
| Boş pencere | `minimal` şablonu |
| Ayarlar | `forms` örneği, `desktop` şablonu |
| Büyük DataGrid, dosya listesi, dosya arama | `datagrid` örneği: 1M satır, arka planda sıralama ve filtre |
| Log görüntüleyici | `big-data` şablonu (10M satır), `lines` örneği |
| Çok pencere | `multi-window` şablonu |
| Grafik ve bileşenler | `gallery` örneği |
| Yoğun arka plan işi | `background` şablonu, yük altında gecikme ölçümü |
| Animasyon | `tick 60` ölçüm modu |

## Ölçümler (varsayılan `Auto`, Vulkan, boşta, `apps.csv`)

| Program | Pencere ms | İkili MiB | Özel MiB | VRAM MiB | CPU ms/s | Uyanma/s |
|---|---:|---:|---:|---:|---:|---:|
| minimal | 76 | 10,0 | 137,1 | 21,2 | 1,02 | 195 |
| big-data | 94 | 10,0 | 137,5 | 25,0 | 1,06 | 195 |
| multi-window (1 açık) | 93 | 10,1 | 135,5 | 21,5 | 1,05 | 194 |
| desktop | 92 | 10,1 | 137,5 | 24,0 | 1,08 | 193 |
| data-grid | 98 | 10,2 | 136,0 | 24,5 | 0,83 | 163 |
| background | 91 | 10,1 | 136,0 | 21,5 | 0,85 | 164 |
| gallery | 89 | 10,2 | 139,8 | 23,1 | 2,14 | 199 |
| forms | 89 | 10,1 | 137,4 | 27,5 | 0,87 | 166 |
| lines | 94 | 10,1 | 137,4 | 27,9 | 0,93 | 165 |
| datagrid | 89 | 10,3 | 138,3 | 30,0 | 0,93 | 167 |

Tek koşu. Uyanma sayısı gruplar arasında sürücü zamanlamasına göre 163–199 arasında değişiyor. Bellek programın içeriğinden neredeyse bağımsız: ~137 MiB'ın çoğu sürücünün.

## Yapılmayanlar

TreeSize benzeri disk ağacı, resim galerisi, tam metin düzenleyici ve gösterge paneli için ayrı uygulama ölçülmedi. Gerçek disk yükü üretilmedi, yalnızca CPU yükü. Önceki sürümlerde bu programların çoğu bulunmadığından üç durumlu karşılaştırma yok.
