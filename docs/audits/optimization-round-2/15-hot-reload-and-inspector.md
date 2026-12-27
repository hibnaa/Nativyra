# 15 · Canlı yenileme ve inspector

## Canlı yenileme değerlendirmesi

| Seçenek | Değerlendirme | Karar |
|---|---|---|
| Rust kodunu çalışırken değiştirme | Kütüphane sınırı, `unsafe`, durum uyumsuzluğu ve sürüm bağımlılığı getirir | Yapılmadı |
| Arayüzü ayrı bir dilde tanımlama | Büyük mimari değişiklik, ikinci bir yazım biçimi | Yapılmadı, danışılmadan başlanmaz |
| Tema ve değerleri dosyadan yenileme | Küçük, güvenli, en sık değişen şey | `themed` şablonunda, yalnızca debug derlemesinde |

Ekranda doğrulandı: renk dosyası değişince pencere yeniden başlamadan güncellendi.

## Inspector

`inspector` özelliğiyle derlenir, **Ctrl+Shift+I** ile açılır. Gösterdikleri: kontrol ağacı, konum ve boyut, yerleşimin nedeni, stil, son karelerin süresi, kareye yol açan kontroller, görüntü belleği. Ok tuşlarıyla gezilir, Ctrl+Shift+P ile fareyle seçilir.

Dosyalar: [inspect.rs](../../../crates/ui/src/inspect.rs), [inspector.rs](../../../crates/desktop/src/inspector.rs)

## Kararlar

- Arayüzün **üstüne** çizilir, kontrol olarak eklenmez. İncelenen ağacı değiştirmez.
- Özellik kapalıyken programda hiçbir parçası yok.

## Kalan

Inspector değer değiştiremez, yalnızca gösterir. Artımlı debug derlemesi bu turda yeniden ölçülmedi.
