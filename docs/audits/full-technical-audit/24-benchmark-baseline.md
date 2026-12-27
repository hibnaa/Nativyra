# Benchmark referansı

## Ortam

| | |
|---|---|
| Commit | `082bcc0` (main), sürüm 0.1.0-dev.1 |
| İşletim sistemi | Windows 11 Pro 10.0.26300, yüksek performans güç planı |
| Donanım | Ryzen 5 5600 (6C/12T), 32 GB RAM, RTX 4060, 1920×1080 @ 240 Hz |
| Sürücü | NVIDIA 621.47 (32.0.16.2147) |
| Araç zinciri | rustc 1.100.1 MSVC, varsayılan `release` profili, wgpu 27 |
| Sunum | FIFO (vsync), ölçek %100 ve belirtilen yerlerde simüle %200 |
| Gürültü | Tarayıcı, sohbet ve geliştirme uygulamaları arka planda açıktı |

## Yöntem kuralları

- Mikro ölçüm: ısınma sonrası en çok 500 örnek veya süre bütçesi, sıralı yüzdelik.
- Kare ölçümü: 60–400 kare, ilk kareler ısınma. CPU süresi iş parçacığı döngü sayacından.
- Süreç CPU'su döngü sayacıyla, sistem geneli kullanım hiç raporlanmadı.
- Aynı değişikliği doğrularken A ve B ardışık çalıştırılmalı. Temiz derlemede ilk soğuk koşu 134 s, sonraki 93 s çıktı.
- Tek seferlik işlemler (oluşturma, silme) tek örneklidir. Bunlarda %30'dan küçük farkları yorumlamayın.
- `gpu_ms*` ve `comparison-full/startup` içindeki `content_ms` geçersizdir.

## Komutlar

```powershell
cd docs/audits/full-technical-audit/benchmark-data/harness
$env:CARGO_TARGET_DIR = "$env:TEMP/nativyra-audit"
cargo build --release
```

```powershell
& "$env:CARGO_TARGET_DIR/release/headless.exe" tree
```

`headless` grupları: `tree`, `deep`, `text`, `paint`, `data`. Diğer araçlar: `probe`, `gputime`, `frames` ve `app` (Python betikleri `monitor/` içinde: `frames.py`, `latency.py`, `idle.py`, `threads.py`, `stress.py`, `longrun.py`, `uia.py`, `external.py`, `ttff.py`, `scroll.py`, `fallback.py`). Gerekli Python paketleri: psutil, pywin32, pywinauto, numpy, Pillow.

## Referans değerler ve gerileme eşiği

Eşik, referans p50'nin %20 üstüdür. İki bağımsız koşu arasında bu tablodaki ağaç ve boyama değerleri en çok yaklaşık %18 oynadı. Tabloda olmayan bazı büyük bellek işlerinde (100.000 kontrol, 1440p temizleme) fark %27–40 oldu. Eşik aşılırsa üç kez tekrarlayın.

| Mikro ölçüm | p50 µs | Eşik µs |
|---|---:|---:|
| Sahne, 1.000 kontrol | 58,20 | 69,84 |
| Fare hareketi, 10.000 | 187,50 | 225,00 |
| Anlam ağacı, 10.000 | 4 429,60 | 5 315,52 |
| Tek tek silme, 1.000 | 17 588,50 | 21 106,20 |
| Derin sahne, 1.000 | 25 023,10 | 30 027,72 |
| Tablo kaydırma + sahne, 1M satır | 88,10 | 105,72 |
| 800 benzersiz etiket 1x | 163,00 | 195,60 |
| 1600 benzersiz etiket 1x | 24 806,60 | 29 767,92 |
| 140 kısaltılmış etiket | 2 231,90 | 2 678,28 |
| CPU form 1080p | 1 686,70 | 2 024,04 |
| CPU 1000 etiket 1080p | 20 699,10 | 24 838,92 |
| CPU saydam 1080p | 15 755,80 | 18 906,96 |

| Sistem ölçümü | Referans | Eşik |
|---|---:|---|
| Vulkan statik kare CPU p50 | 0,32 ms | 0,45 ms |
| Vulkan 8 sütun kaydırma CPU p50 | 1,17 ms | 1,5 ms |
| Kaydırmada yükleme | 1,07 MB/kare | artmamalı |
| Tuş → ekran p50 / p99 (240 Hz) | 4,6 / 4,8 ms | bir ek kare |
| GPU modu WS / özel | 130 / 151 MiB | +%10 |
| CPU modu WS / özel | 20 / 5,5 MiB | +%10 |
| VRAM commit 800×600 / 1080p | 86 / 120 MiB | +%10 |
| Auto ilk sunum p50 | 458 ms | 550 ms |
| CPU modu doğru içerik | 114 ms | 140 ms |
| Boşta uyanma, CPU modu | 0/sn | 0 |
| Boşta uyanma, Vulkan | 230/sn | 300/sn |
| Temiz sürüm derleme (sıcak) | 93 s | 110 s |
| Artımlı debug (ui) | 4,0 s | 5,5 s |
| Hesap makinesi ikilisi | 9,77 MB | 10,5 MB |
| Fuzz uyuşmazlığı | 13 / 7.200 (bilinen hata) | hedef 0 |

Bu değerler yalnızca aynı makine ve sürücü için geçerlidir. Başka makinede önce kendi referansınızı üretin.
