# 11 · Metin ve yazı tipi

## Kök neden

Önbellekte bulunan etiket bile bir `Arc` ve arama başına bir satır kopyası üretiyordu. 1600 etiketli kare 1.621 tahsis yapıyordu.

## Değişiklikler ([text.rs](../../../crates/render/src/text.rs), [cache.rs](../../../crates/render/src/cache.rs))

- Anahtarın ödünç alınan biçimiyle arama, `foldhash`, listeyi önceden ayırma.
- Boyama döngüsü her programda vektörleştirilmiş.

## Ölçümler (p50, tahsis)

| Senaryo | Tur 0 | Tur 1 | Tur 2 |
|---|---:|---:|---:|
| 100 etiket | 19,9 µs (106) | 16,4 µs (113) | 11,8 µs (8) |
| 1600 etiket, 2x ölçek | 49.367 µs (54.902) | 271 µs (1.621) | 214 µs (12) |
| Üç noktalı 500 etiket | 6.551 µs (24.008) | 109 µs (517) | 80 µs (10) |
| Sığdırılan 500 etiket | 6.502 µs (23.008) | 176 µs (1.517) | 109 µs (10) |
| Soğuk etiket, Latin | 18,6 µs | 10,0 µs | 10,1 µs |
| Soğuk etiket, Arapça | 20,0 µs | 15,0 µs | 15,3 µs |
| Yazı tiplerini yükleme | 34,8 ms | 34,6 ms | 34,6 ms |

1. turda 64–120 sığdırılan etiket yavaşlamıştı (120'de 36 → 40 µs). Artık 23 µs, yani o bedel de kapandı.

## Yan etki

Sürekli yeni metin üreten program önbelleği doldurur, bkz. [04](04-ram-optimization.md).

## Kalanlar

Yazı tipi yükleme 35 ms ve ilk etiket 19 ms değişmedi. Yükleme pencere açılırken arka planda yapılıyor.
