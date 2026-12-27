# Nativyra · ikinci optimizasyon turu

27 Aralık 2026, dal `feature/data-grid`. Önce [yönetici özetini](00-executive-summary.md), sonra [kalan sorunları](25-remaining-problems.md) okuyun.

| | |
|---|---|
| [01 Önceki turun doğrulanması](01-previous-optimization-validation.md) | [02 DataGrid](02-datagrid-improvements.md) |
| [03 CPU](03-cpu-optimization.md) | [04 RAM](04-ram-optimization.md) |
| [05 GPU](05-gpu-optimization.md) | [06 VRAM](06-vram-optimization.md) |
| [07 Vulkan boşta](07-vulkan-idle-optimization.md) | [08 Çizim ve yerleşim](08-rendering-and-layout.md) |
| [09 Bileşenler](09-component-performance.md) | [10 Sanallaştırma](10-virtualization-and-scalability.md) |
| [11 Metin](11-text-and-font.md) | [12 Gecikme](12-input-latency-and-frame-pacing.md) |
| [13 Açılış ve kapanış](13-startup-shutdown-and-lifecycle.md) | [14 Platformlar](14-platform-and-gpu-validation.md) |
| [15 Canlı yenileme ve inspector](15-hot-reload-and-inspector.md) | [16 Şablonlar](16-project-templates.md) |
| [17 Rust](17-rust-level-optimization.md) | [18 Derleme ve disk](18-build-binary-and-disk.md) |
| [19 Güç](19-power-and-low-end-hardware.md) | [20 Kararlılık](20-stability-and-reliability.md) |
| [21 Bağımsız bulgular](21-independent-optimization-findings.md) | [22 Gerçekçi uygulamalar](22-real-world-benchmarks.md) |
| [23 Gerileme testleri](23-regression-test-results.md) | [24 Önce ve sonra](24-before-after-comparison.md) |
| [25 Kalan sorunlar](25-remaining-problems.md) | [26 Yol haritası](26-future-roadmap.md) |

## Yöntem

- Tur 0 `082bcc0`, tur 1 `9aa89f0`, tur 2 bu dal. Üçü de aynı makinede, dönüşümlü.
- Isınma ayrı tutulur. CPU süresi iş parçacığı döngülerinden, bellek süreç sayaçlarından, VRAM WDDM sayaçlarından gelir.
- Bilgisayarda başka uygulamalar açıktı. %10'dan küçük farklar, birden çok senaryoda aynı yönde değilse kazanç sayılmadı.
- Ham veriler: [benchmark-data](benchmark-data/README.md)
