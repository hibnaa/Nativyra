# Nativyra tam teknik denetimi

`082bcc0` üzerinde, 27 Aralık 2026. Denetim yalnızca bu dizine dosya ekledi. Kaynak, test ve bağımlılıklar değişmedi.

Önce [yönetici özetini](00-executive-summary.md), sonra [yol haritasını](23-optimization-roadmap.md) okuyun.

## Raporlar

| Rapor | Puan |
|---|---:|
| [01 CPU performansı](01-cpu-performance.md) | 76 |
| [02 Bellek yönetimi](02-memory-management.md) | 62 |
| [03 GPU performansı](03-gpu-performance.md) | 68 |
| [04 VRAM yönetimi](04-vram-management.md) | 60 |
| [05 Render mimarisi](05-rendering-architecture.md) | 58 |
| [06 Yerleşim ve bileşenler](06-layout-and-components.md) | 48 |
| [07 Başlangıç ve kapanış](07-startup-and-shutdown.md) | 64 |
| [08 Girdi ve gecikme](08-input-and-latency.md) | 76 |
| [09 Boşta çalışma ve güç](09-idle-and-power-efficiency.md) | 84 |
| [10 Özellik denetimi](10-feature-audit.md) | 36 |
| [11 Mimari ve kod kalitesi](11-architecture-and-code-quality.md) | 72 |
| [12 Rust performansı ve güvenliği](12-rust-performance-and-safety.md) | 90 |
| [13 Derleme süresi ve disk](13-build-time-and-disk-usage.md) | 60 |
| [14 Bağımlılık denetimi](14-dependency-audit.md) | 64 |
| [15 Kararlılık ve güvenilirlik](15-stability-and-reliability.md) | 66 |
| [16 Ölçeklenebilirlik ve stres](16-scalability-and-stress-tests.md) | 64 |
| [17 Platform uyumluluğu](17-platform-compatibility.md) | 38 |
| [18 Erişilebilirlik ve kullanıcı deneyimi](18-accessibility-and-ux.md) | 46 |
| [19 Geliştirici deneyimi](19-developer-experience.md) | 50 |
| [20 Test ve kalite güvencesi](20-testing-and-quality-assurance.md) | 60 |
| [21 Framework karşılaştırması](21-framework-comparison.md) | 58 |
| [22 Üretime hazırlık](22-production-readiness.md) | 28 |

[23 Yol haritası](23-optimization-roadmap.md) · [24 Benchmark referansı](24-benchmark-baseline.md) · [25 Uygulama durumu](25-implementation-status.md)

## Okuma anahtarı

- **P0** sürüm engeli veya kritik güvenlik/kararlılık, **P1** yüksek etki, **P2** orta etki veya teknik borç, **P3** düşük, **P4** isteğe bağlı.
- **Ölçülmüş**: bu oturumda çalıştırıldı. **Statik**: kod incelemesi. **Hipotez**: nedeni doğrulanmadı.
- Kazançlarda "Ölçülmüş" yoksa değer tahmindir.
- Her bulgu tek raporda ayrıntılıdır, diğerleri ona bağlanır.

## Veriler

- `benchmark-data/raw/`: ham sonuçlar. Kullanıcı yolları `<scratch>` ve `<home>` ile değiştirildi.
- `benchmark-data/harness/`: bağımsız ölçüm araçları.
- `benchmark-data/comparison/`: 10 framework'teki eş uygulamalar.

## Kapsam dışı kalanlar

Windows 10, ARM64, AMD/Intel GPU, macOS, gerçek Linux masaüstü, gerçek ekran okuyucu, pil ve güç, düşük bellek zorlaması, TDR, fiziksel uyku ve saatler süren koşular. Nedenleri ilgili raporların 14. bölümünde.
