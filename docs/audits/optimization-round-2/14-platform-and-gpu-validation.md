# 14 · Platform ve GPU doğrulaması

| Ortam | Kategori | Kapsam |
|---|---|---|
| Windows 11 x64, RTX 4060, Vulkan | **Fiziksel donanımda doğrulandı** | 13 GPU testi, kurtarma, 120 s dayanıklılık, 16 pencere senaryosu, tüm ölçümler |
| Aynı makine, DX12 | **Fiziksel donanımda doğrulandı** | 13 GPU testi, kurtarma, 120 s dayanıklılık, kare, gecikme ve boşta ölçümleri |
| Aynı makine, OpenGL | **Fiziksel donanımda doğrulandı** | 13 GPU testi, kareler, gecikme |
| Windows x64 | **CI ortamında doğrulandı** | Derleme, test, WARP, tahsis kapısı |
| Windows ARM64 | **CI ortamında doğrulandı** | Derleme, test, WARP |
| Linux x64 ve ARM64 | **CI ortamında doğrulandı** | Derleme, test, lavapipe, Xvfb penceresi |
| macOS ARM64 | **CI ortamında doğrulandı** | Derleme ve başsız testler. Metal penceresi yok |
| Linux Wayland masaüstü | **Doğrulanamadı** | Gerçek masaüstü yok |
| AMD ve Intel GPU | **Doğrulanamadı** | Donanım yok |
| Windows 10 | **Doğrulanamadı** | Sistem yok |

CI satırları [Actions](https://github.com/hibnaa/Nativyra/actions) sonuçlarına dayanır.

## Bu turda bulunan platform hatası

Benchmark programı yalnızca Windows'ta derleniyordu, CI Linux ve macOS'ta durdu. Düzeltildi ve Linux hedefiyle yerelde de lint edildi.

## Sen de çalıştırabilirsin

```powershell
python tools/bench/portable.py
```

`target/nativyra-check-windows-x64.zip` (7,3 MiB) oluşur. Rust veya kurulum gerektirmez. AMD veya Intel ekran kartlı bir bilgisayarda `check.cmd` yaklaşık 30–60 s sürer ve `results.txt` yazar. Hiçbir yere veri göndermez. Dosyada Windows sürümü, ekran kartı ve sürücü adı bulunur.

Paket bu makinede çıkarılıp çalıştırıldı: üç arka uçta 13'er test geçti.

## Bekleyen büyük kararlar

Mobil (Android, iOS) veya web arka ucu başlatılmadı. Başlamadan önce proje sahibine danışılacak.
