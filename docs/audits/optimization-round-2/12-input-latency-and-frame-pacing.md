# 12 · Girdi gecikmesi ve kare düzeni

Yöntem: tuş gönderilir, birleştirilmiş masaüstünde piksel değişene kadar süre ölçülür. Ekranın kendi gecikmesi dahil değil. Ölçümün kendisi bir okuma için 4,16 ms bekler, yani değerler bir kare kadar kabadır.

## Tuş → ekran (60 örnek, ms)

| Arka uç | Tur | Ortalama | p50 | p95 | p99 | Maks |
|---|---|---:|---:|---:|---:|---:|
| Vulkan | 0 | 4,51 | 4,51 | 4,63 | 4,71 | 4,71 |
| | 1 | 4,52 | 4,52 | 4,69 | 4,73 | 4,73 |
| | 2 | 4,50 | 4,50 | 4,66 | 4,71 | 4,71 |
| DX12 | 1 | 4,48 | 4,48 | 4,63 | 4,73 | 4,73 |
| | 2 | 4,47 | 4,48 | 4,62 | 4,64 | 4,64 |
| CPU | 1 | 4,16 | 4,16 | 4,28 | 4,38 | 4,38 |
| | 2 | 4,19 | 4,18 | 4,29 | 4,35 | 4,35 |

Alt pencere gecikme eklemedi. Farklar gürültü içinde.

## 12 iş parçacığının 10'u meşgulken (40 örnek)

Vulkan p50 / p99: tur 1 4,52 / 4,92 ms, tur 2 4,53 / 4,84 ms. Girdi gecikmesi yük altında da bir kare.

## Yoğun metin

1500 etiketin hepsi değişince ilk kare: tur 0 62,7, tur 1 37,8, tur 2 33,4 ms (yük altında 75, 50, 50). Sonraki kareler 16,8, 4,5 ve 4,5 ms. İlk karede 1500 yeni metin şekillendiriliyor.

## Kare düzeni

Kare aralığı tabloları [05](05-gpu-optimization.md) içinde. Vulkan kaydırmada p99 4,38 ms, en uzun 4,46 ms: 240 Hz'de kare kaçmıyor.

## Kalan

İlk yoğun karedeki 33 ms. Metni birden çok iş parçacığında şekillendirmek bunu kısaltabilir, denenmedi.
