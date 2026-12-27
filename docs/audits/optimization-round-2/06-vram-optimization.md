# 06 · VRAM

## Ölçümler (ayrılmış VRAM, MiB)

| Durum | Tur 0 | Tur 1 | Tur 2 |
|---|---:|---:|---:|
| Vulkan 1080p, statik | 72,7 | 54,7 | 56,7 |
| Vulkan 1080p, kaydırma | 70,7 | 56,7 | 54,7 |
| Vulkan, boyutlandırma | 81,1 | 62,1 | 56,4 |
| DX12 1080p | 78,3 | 65,7 | 65,7 |
| Küçük pencere, Vulkan | 32,4 | 23,1 | 23,1 |
| **Simge durumunda veya gizli, Vulkan** | 32,4 | 23,1 | **0** |
| `Adaptive`, sakin | – | – | **0** |

Vulkan'da 54,7 ile 56,7 arasındaki fark koşudan koşuya değişiyor, kazanç veya kayıp değil.

## Değişiklik

Görünmeyen pencere 5 saniye sonra swapchain'i, son pencere aygıtı bırakıyor. Winit, Windows'ta gizlenen pencereyi bildirmiyor. `WM_WINDOWPOSCHANGED` izleniyor ([watch.rs](../../../crates/platform/src/watch.rs)), böylece bildirim alanına gizlenen uygulamalar da kazanıyor. Pencere geri gelince ekrandaki renk sayısı öncekiyle aynı bulundu (489).

## Neden daha az değil

Görünür pencerede kalan bellek swapchain ve sürücünün. Bu yüklerde atlasın payı küçük. İki yerine tek kare gecikmesi VRAM'i azaltırdı ama kaydırmada takılma riski getirir, uygulanmadı.

## Dayanıklılık

Dönüşümlü büyük ve küçük sahnelerle 120 s: Vulkan 17,0 MB, DX12 55,4 MB ayrılmış, başından sonuna sabit (`soak-*.csv`). Bir saatlik koşu bu turda tekrarlanmadı.
