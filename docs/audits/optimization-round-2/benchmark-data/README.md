# Ham veriler

| Klasör | İçerik |
|---|---|
| `historical/` | 1. denetimin verilerine bağlantı |
| `baseline/` | Bu tur başlamadan tur 0 ve tur 1 |
| `intermediate/` | Ara ölçümlerin nerede olduğu |
| `final/` | Üç durumun dönüşümlü son ölçümü |

`final/` içindeki dosyalar:

- `cpu-*.csv`: üç durum, p50 değerleri koşuların medyanı. `cpu-paint.csv` vektörleştirme düzeltmesinden sonra yeniden ölçüldü.
- `frames-*.csv`, `ttff.csv`, `latency-*.txt`: her koşu bir satır.
- `latency-under-load.csv`: on iş parçacığı meşgulken.
- `idle.csv`: görünmeyen pencereler 9 saniye bekledikten sonra ölçüldü.
- `soak-*.csv`, `growth.csv`: iki dakikalık bellek izleme.
- `apps.csv`: örnekler ve şablonlar, tek koşu.

Araçlar: `tools/bench`. Süreler yalnızca aynı makinede karşılaştırılabilir.
