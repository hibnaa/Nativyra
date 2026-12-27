# 03 · CPU

## Başlangıç durumu ve kök nedenler

| Sorun | Kök neden | Dosya |
|---|---|---|
| Etiket başına bir tahsis | Önbellekteki her etiket `Arc` kopyalıyor, her arama satırını kopyalıyordu | [text.rs](../../../crates/render/src/text.rs) |
| Metin boyama 2 kat yavaş | Döngünün vektörleşmesi programın geri kalanına bağlıydı | [paint.rs](../../../crates/render/src/paint.rs) |
| Ağaç ve menüde harfle arama | Her harfte tüm etiketler kopyalanıyordu | [outline.rs](../../../crates/ui/src/outline.rs), [overlay.rs](../../../crates/ui/src/overlay.rs) |
| 10.000 aboneli sinyal | Abone kümesi yavaş karma kullanıyordu | [state.rs](../../../crates/ui/src/state.rs) |

## Değişiklikler

- Önbellek ödünç alınan anahtarla aranıyor (`Text::line`), karma `foldhash`. Varsayılan gibi rastgele tohumlu, yani çakışma saldırısına kapalı.
- `solid`, `mask` ve `colors` döngüleri `#[inline(never)]`: her programda aynı, vektörleştirilmiş kod.
- Aramalar metni kopyalamıyor.

## Ölçümler (p50)

| Senaryo | Tur 0 | Tur 1 | Tur 2 | 1 → 2 |
|---|---:|---:|---:|---:|
| 1600 etiketli sahne | 23.586 µs | 266 µs | 212 µs | −%20 |
| 4000 etiketli sahne | 59.438 µs | 701 µs | 558 µs | −%20 |
| Tablo kaydırma + sahne, 1M | 282 µs | 91,6 µs | 78,7 µs | −%14 |
| Sinyal, 10.000 abone | 290 µs | 414 µs | 283 µs | −%32 |
| CPU form 1080p | 1.392 µs | 436 µs | 347 µs | −%20 |
| CPU 1000 etiket 1080p | 18.034 µs | 2.660 µs | 1.280 µs | −%52 |
| CPU 1000 etiket 4K | 70.543 µs | 10.239 µs | 5.256 µs | −%49 |
| CPU penceresinde kaydırma, iş parçacığı | 3,55 ms | 1,26 ms | 1,04 ms | −%17 |

Sinyal 1. turda yavaşlamıştı, artık tur 0 düzeyinde.

## Bedeller

- `tree_build`: 1.000 kontrolde 274 → 302 µs (+%10), 10.000'de 2,63 → 2,97 ms (+%13), 100.000'de eşit. Örnek sayısı 3.
- `remove_all_individually`: +%9–16, kontrol başına yaklaşık 10 ns.

Nedeni kontrole eklenen alanlar olabilir, ayrıca kanıtlanmadı. Kabul edildi: işlem başına en çok 0,1 µs.

## Denenip bırakılanlar

- Kontrolün (296 bayt) seyrek alanlarını kutulamak 56–96 bayt kazandırırdı. Karmaşıklığa değmedi.

## Testler

`run.py --gate counts` CI'da tahsis artışını yakalar. Boyama değişikliğinden sonra tüm testler ve GPU/CPU piksel karşılaştırmaları geçti.
