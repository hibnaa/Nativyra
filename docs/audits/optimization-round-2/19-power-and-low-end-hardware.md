# 19 · Güç ve zayıf donanım

Pil, watt ve zayıf donanım ölçülmedi: makine masaüstü. Aşağıdakiler güç harcamasının ölçülebilen nedenleri.

| Durum | CPU ms/s | Uyanma/s | VRAM |
|---|---:|---:|---:|
| Vulkan, görünür ve boşta | 1,09 | 228 | 23 MiB |
| `Adaptive`, görünür ve boşta | 0,003 | 0,1 | 0 |
| CPU, boşta | 0,002 | 0,1 | 0 |
| Vulkan, simge durumunda (önce 0,72 ve 152) | 0,004 | 0,2 | 0 |
| Saniyede 60 etiket: Vulkan | 57,0 | 1.006 | 23 MiB |
| Saniyede 60 etiket: `Adaptive` | 14,9 | 140 | 0 |

## Sonuç

- Küçük değişikliklerde CPU çizimi GPU'dan yaklaşık dört kat az işlemci zamanı harcıyor, çünkü yalnızca değişen dikdörtgeni boyuyor.
- `Adaptive` ikisinin iyi yanını seçiyor. Dizüstü ve zayıf donanım için önerilen ayar.
- CPU yolu 4K'da 1000 etiketi 5,3 ms'de boyuyor (önce 10,2). GPU'suz makinede de 60 Hz için yeterli, ama daha yavaş bir işlemcide doğrulanmadı.

## Doğrulanmayanlar

Pil süresi, tümleşik GPU, 4 GB RAM, iki çekirdekli işlemci.
