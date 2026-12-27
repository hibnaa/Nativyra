# 04 · RAM

## Başlangıç durumu

GPU penceresinin ~137 MiB özel belleğinin büyük bölümü sürücüye ait. Uygulamanın payını CPU modu gösteriyor: ~5 MiB.

## Ölçümler (200 kontrol, özel bellek MiB)

| Durum | Tur 0 | Tur 1 | Tur 2 |
|---|---:|---:|---:|
| Vulkan, görünür | 151,6 | 136,6 | 136,9 |
| DX12, görünür | 134,7 | 131,1 | 130,9 |
| CPU | 5,0 | 4,7 | 4,8 |
| `Adaptive`, boşta | – | – | 4,8 |
| Simge durumunda, 5 s sonra | 151,1 | 137,8 | 46,3 |
| Gizli, 5 s sonra | 150,1 | 137,0 | 46,3 |

## Değişiklikler ve kök neden

Simge durumunda yalnızca swapchain değil aygıt da bırakılıyor ([backend.rs](../../../crates/desktop/src/backend.rs)). Bellek ancak son pencere de bırakınca düşüyor, çünkü aygıt paylaşılıyor.

## Uzun koşu bulgusu

Saniyede 60 kez **yeni** bir metin gösteren pencerenin özel belleği 2 dakikada 6'dan 17 MiB'a çıktı. Sızıntı olup olmadığı ölçüldü: 500 Hz ile ~60.000 farklı metinde tur 1 ve 2 18–21 MiB'da kaldı, tur 0 6–13 MiB'da. Yani dolan bir önbellek. 1. turda bütçe büyütülmüştü, yavaşlama uçurumunu bu kaldırıyor. Kabul edildi.

## Bir pencerede altı bırakma turu

Vulkan 138 → 151 MiB'da sabitlendi, tur başına yaklaşık 7 handle kaldı (DX12'de 2–3). Çoğu NVIDIA'nın ekran kaydı kitaplığından, bkz. [25](25-remaining-problems.md).

## Doğrulanmayanlar

Düşük RAM'li makine ve çok pencereli bellek bu turda ölçülmedi.
