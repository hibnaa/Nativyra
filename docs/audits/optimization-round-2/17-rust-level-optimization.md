# 17 · Rust düzeyinde inceleme

| Konu | Bulgu | Karar |
|---|---|---|
| Yapı boyutları | Control 296, Node 96, Piece 88, Painted 64 bayt | Seyrek alanları kutulamak 56–96 bayt kazandırır, karmaşıklığa değmez |
| `Arc` | Etiket başına gereksiz kopya | Kaldırıldı |
| Karma | Arama ağırlıklı haritalar SipHash kullanıyordu | Sıcak yollarda `foldhash` (rastgele tohumlu) |
| Vektörleştirme | Satır içine alma kararına bağlı | Üç döngü `#[inline(never)]` |
| Kilitler | Çizim yolunda kilit yok. GPU aygıtı pencereler arasında `Arc` ile paylaşılıyor | Değişiklik yok |
| `unsafe` | Yalnızca `platform` ve `ffi`. Yeni alt pencere ve `WINDOWPOS` okuması gerekçeli | Diğer crate'lerde yasak kaldı |
| Panik | Rastgele testlerde ve hatalı girdilerde panik yok | – |

## Ölçümün kendi hatası

Vektörleştirme sorunu yalnızca pencereli programın içinden ölçünce göründü. Ders: mikro benchmark'ın ikilisi gerçek programın ikilisi değildir. Fonksiyonu ayrı tutmak ikisini eşitliyor.

| 1000 etiket, 720p | Pencereli program | Benchmark programı |
|---|---:|---:|
| Önce | 2,59 ms | 1,21 ms |
| Sonra | 1,21 ms | 1,21 ms |

## Doğrulanmayan

Miri haftalık CI işinde tanımlı ama bu dalda çalıştırılmadı. Yerelde Miri kurulu değil.
