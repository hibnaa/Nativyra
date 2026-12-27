# 23 · Gerileme testleri

## Son koşu

| Denetim | Sonuç |
|---|---|
| `cargo test --workspace --all-features` | 260 geçti, 0 hata, 18 donanım testi ayrı |
| GPU testleri, Vulkan / DX12 / GL | 13 / 13 / 13 geçti |
| `hardware_recovery`, Vulkan / DX12 | Geçti |
| Yerel pencere testleri | 16 programın hepsi 0 |
| Clippy, Windows ve Linux hedefi | Temiz |
| CI, `24e0dba` | Windows ve Linux, x64 ve ARM64 geçti. macOS işi kapasite nedeniyle iptal oldu |

## Kalıcı altyapı

```powershell
python tools/bench/run.py --save base.json
```

```powershell
python tools/bench/run.py --compare base.json
```

| İstenen | Karşılığı |
|---|---|
| Tek komut, JSON, CSV | `run.py`, `--save`, `--csv` |
| Donanım bilgisi | Sonuçta işlemci, ekran kartı, sürücü, commit |
| Arka uç başına | `--window` ile Vulkan, DX12, CPU |
| Anlamlı gerileme | Süre: %25 ve koşunun kendi yayılımından fazla. Yalnızca aynı makinede |
| CI | Tahsis sayısı kapısı, `docs/benchmarks/counts.json`. Makineden bağımsız |
| Donanım testleri | `--ignored` ve `portable.py` ile ayrı |
| Görsel gerileme | `tests/visual.rs` |

Kapı iki yönde denendi: eşit sayılarda geçti, bozulmuş sayılarda 1 koduyla durdu. Haftalık CI işi süreleri dosya olarak saklar ama onlara göre durmaz, çünkü paylaşılan makineler gürültülü.
