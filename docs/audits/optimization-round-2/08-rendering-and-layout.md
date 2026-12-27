# 08 · Çizim ve yerleşim

## İnceleme

| Sistem | Bulgu |
|---|---|
| Hasar takibi | CPU yolu en çok dört dikdörtgen boyuyor. Rastgele testler artımlı ile tam boyamayı karşılaştırıyor, uyuşmazlık yok |
| Yerleşim önbelleği | `stack_arrange_cached` 100.000 öğede 79 µs, değişince 589 µs. Üç turda eşit |
| Sahne | Her karede kuruluyor. 100.000 çoğu ekran dışı kontrolde 9,99 → 1,58 → 1,53 ms |
| Durağan kare | Hiçbir şey değişmezse kare istenmiyor |

## Değişiklikler

- Sahne kurarken etiket başına tahsis kalktı, liste önceden ayrılıyor (`Scene::reserve`).
- `Scene::blit` görüntüyü değerle veya `Arc` ile alıyor. Mevcut çağrılar derleniyor.
- `Ui::set_align` eklendi: listedeki satırın metni yana hizalanabiliyor.
- Yerleşimin ürettiği olaylar (ölçülen metin gibi) artık kareden hemen sonra uygulamaya ulaşıyor.

## Yapılmayan: alt ağaç önbelleği

Sahneyi alt ağaç olarak saklamak, 1600 etikette 0,2 ms olan bir işi azaltırdı ve geçersiz kılma hatası riski getirirdi. 240 Hz'de bile karenin %5'i. Net fayda görülmedi.

## Testler

`tests/visual.rs` çizilen kontrolleri kayıtlı resimle karşılaştırır. Altı renk adımlık bir değişiklik denendi ve yakalandı. Yalnızca şekil içerir, çünkü yazı tipleri makineden makineye değişir. Yenileme: `NATIVYRA_BLESS=1`.

## Kalan sorun

Gölge, satır içindeki kontrolde ebeveynin sınırında kesiliyor. Görsel testte de görülüyor.
