# 26 · Sonraki adımlar

1. **Karar:** `Renderer::Adaptive` varsayılan olsun mu? Önce AMD ve Intel sonuçları önerilir.
2. AMD ve Intel makinelerde `check.cmd` çalıştırıp `results.txt` toplamak.
3. Bırakma başına kalan handle'ların türünü bulmak. Sürücüdeyse aygıtı daha seyrek bırakmak.
4. TextEditor için 1 MiB belgede tuş başına maliyet grubu.
5. İlk yoğun karede metni birden çok iş parçacığında şekillendirme denemesi. Kabul koşulu: 33 ms yerine 15 ms altı ve tahsis kapısında artış olmaması.
6. Gölgeyi ebeveyn kırpmasından çıkarma.
7. `cargo fuzz` hedefleri: metin düzenleme, tablo anahtarları, C arayüzü.
8. Tabloyu C, C++, Python ve .NET arayüzüne ekleme.
9. Saatler süren koşu ve gerçek uyku denemesi.

Büyük arka uçlar (mobil, web) ve kodun canlı yenilenmesi proje sahibine danışılmadan başlatılmamalı.
