# 18 · Derleme, ikili ve disk

## Değişiklik

Her grafik API'si ayrı özellik: `dx12`, `vulkan`, `metal`, `gles`. `gpu` hepsini açar ve varsayılan davranış değişmedi.

## Hesap makinesinin temiz sürüm derlemesi (tek koşu)

| Özellik | Süre | Crate | İkili | target |
|---|---:|---:|---:|---:|
| GPU yok | 41,8 s | 92 | 4,28 MB | 403 MiB |
| `dx12` | 54,7 s | 135 | 8,96 MB | 626 MiB |
| `vulkan` | 62,9 s | 138 | 9,11 MB | 717 MiB |
| `gpu` (hepsi) | 68,8 s | 150 | 10,59 MB | 843 MiB |

Yalnızca DX12: derleme −%20, ikili −%15. Süreler tek örneklidir, %10'un altındaki farklar yorumlanmamalı.

## CI

Tek API'li ve API'siz derlemeler lint ediliyor. API'siz derleme bu turdan önce lint'ten geçmiyordu.

## Kullanıcının önbelleği

`target/` klasörüne dokunulmadı. Yer açmak istersen `cargo clean` yeterli, sonraki derleme temiz derleme süresini alır.

## Bedel

Inspector, tablo ve alt pencere eklendi. İkili boyutunun 1. tura göre artışı ayrıca ölçülmedi.
