# 13 · Açılış, kapanış ve yaşam döngüsü

## Kök neden

Pencere, Vulkan sürücüsü yüklenene kadar gösterilmiyordu.

## Değişiklik

Windows'ta ilk kareleri CPU çiziyor, sürücü arka planda yükleniyor, hazır olunca GPU devralıyor ([backend.rs](../../../crates/desktop/src/backend.rs)).

## Ölçümler (200 kontrol, 8 koşu, ms)

| Durum | Pencere | İçerik p50 | İçerik en uzun |
|---|---:|---:|---:|
| Tur 0 | 233 | 495 | 535 |
| Tur 1 | 224 | 481 | 500 |
| Tur 2, `Auto` | 72 | 308 | 325 |
| Tur 2, `Adaptive` | 31 | 265 | 268 |
| Tur 2, CPU | 31 | 266 | 279 |

Örnek sayısı 8 olduğu için p95/p99 verilmedi. "İçerik", ekranda son resmin ilk göründüğü andır. Pencere ile içerik arasındaki ~235 ms CPU modunda da var, nedeni ayrıştırılmadı.

## Yaşam döngüsü

| Olay | Sonuç |
|---|---|
| Simge durumu, geri alma | 5 s sonra bırakma, geri gelince aynı resim |
| Gizleme, gösterme | Aynı. 60 hızlı tekrar sorunsuz |
| Aygıt kaybı | `hardware_recovery` Vulkan ve DX12'de geçti |
| Kapanış | Tüm ölçüm pencereleri çıkış kodu 0 |
| Oturum sonu | Test mesajlarıyla doğrulandı, gerçek oturum kapatma denenmedi |

## Yan etki

`Auto` ile başlangıçta kısa süre hem CPU hem GPU yolu bellekte. `Renderer::Gpu` eski davranışı korur: GPU yoksa pencere açılmaz.

## Doğrulanmayan

Fiziksel uyku ve uyanma.
