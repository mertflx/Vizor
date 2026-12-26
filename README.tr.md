<p align="right"><a href="README.md">English</a> · <b>Türkçe</b></p>

<p align="center"><img src="docs/vizor.webp" width="100%" alt="Vizör: alan seç, işaretle, metni kopyala"></p>

<h1 align="center">Vizör</h1>
<p align="center">Windows için ekran görüntüsü aracı: seç, işaretle, ölç, özel bilgileri gizle, metni oku.<br>
Rust ile yazılmış 3,1 MB'lık tek dosya. Başka bir şey kurmak gerekmez.</p>

<p align="center"><a href="https://github.com/mertflx/Vizor/releases/latest"><b>Windows için indir</b></a></p>

## Neler yapar

| | |
|---|---|
| **Yakala** | Alan, pencere, imlecin olduğu monitör, son alanı yeniden veya kayan uzun bir sayfa |
| **İşaretle** | Ok, metin, kutu, elips, çizgi, serbest çizim, vurgulayıcı, numaralı adımlar, sahne ışığı, büyüteç |
| **Gizle** | Pikselle, bulanıklaştır veya sil; e-posta, telefon, kart ve parolaları kendisi bulabilir |
| **Kısalt** | Aradaki boş şeridi çıkarır, iki yanı birleştirir |
| **Oku** | Metin tanıma (OCR) ve QR kod, doğrudan panoya |
| **Ölç** | Piksel olarak uzaklık, imlecin altındaki renk, içeriğe oturma |
| **Ara** | Seçtiğin alanı Google Lens'te veya Bing'de arar |
| **Sun** | Geçişli arka plan, boşluk, gölge ve yuvarlak köşe |
| **Elinin altında tut** | Görüntüyü öteki pencerelerin üstüne sabitle veya başka uygulamaya sürükle |

## Birden fazla monitör

<p align="center"><img src="docs/ekranlar.webp" width="820" alt="Bir monitörde başlayıp ötekinde biten seçim"></p>

Bütün monitörler aynı anda ve kendi pikselleriyle yakalanır; ölçekleri farklı olsa da. Seçim birinde başlayıp ötekinde bitebilir.

## Kaydırmalı yakalama

<p align="center"><img src="docs/kaydirma.webp" width="820" alt="Kayan sayfa tek uzun görüntüye dönüşür"></p>

Alanı seç; Vizör kaydırır, parçaları birleştirir ve sonucu düzenleyicide açar. İstersen elle de kaydırabilirsin.

## Ekran görüntüleri

| | |
|---|---|
| ![Alan seçimi](docs/secim.png) | ![Düzenleyici](docs/duzenleyici.png) |
| **Seçim.** Boyut imlecin yanında, kenarı tam tutturmak için büyüteç. | **Düzenleyici.** Çizdiğin her şeyi sonradan değiştirebilirsin. |
| ![Arka plan](docs/arkaplan.png) | ![Kısayollar](docs/kisayollar.png) |
| **Arka plan.** Paylaşmaya hazır. | **Kısayollar.** Hepsi değişir; her işe iki tane atanabilir. |

Görsellerdeki kişiler ve rakamlar örnektir.

## Kısayollar

| Tuş | İş |
|---|---|
| `Ctrl+Shift+1` | İmlecin bulunduğu monitör |
| `Ctrl+Shift+2` | Alan seç |
| `Ctrl+Shift+3` | Metin veya QR kod oku |
| `Ctrl+Shift+4` | Görsel arama |
| `Ctrl+Shift+5` | Kaydırmalı yakalama |

Bir işe ikinci kısayol eklemek için Ayarlar'da satırındaki **+** düğmesine bas.

<details><summary>Seçerken ve düzenleyicide</summary>

**Seçerken:** sürükle alan · tıkla pencere · `L` büyüteç · `Z` basılı 8× yakınlaşma · `Ctrl` basılı yavaş imleç · oklar veya `WASD` 1 px · `Shift` kare · `Boşluk` seçimi taşır · `Enter` tüm monitör · `Esc` vazgeç

**Araçlar:** `V` seç · `A` ok · `T` metin · `U` cetvel · `R` dikdörtgen · `G` arka plan · `F` serbest çizim · `M` büyüteç · `B` bulanıklaştır · `H` vurgulayıcı · `S` sahne ışığı · `C` sayaç · `O` elips · `L` çizgi · `K` aradan kes

**Çıktı:** `Ctrl+Shift+C` kopyala · `Ctrl+S` kaydet · `Ctrl+Shift+S` farklı kaydet · `Ctrl+P` sabitle · `Ctrl+O` metni oku · `Ctrl+F` görsel ara · `Ctrl+Shift+B` kişisel bilgileri bul · `Ctrl+H` geçmiş

**Renk:** `Tab` imlecin altındaki rengi kopyalar

</details>

## Bilgisayarı yormaz

Bellekte yalnız kısayolları ve saatin yanındaki simgeyi bekleyen küçük bir parça kalır. Yakalama ve düzenleme ayrı bir süreçte çalışır; pencere kapanınca süreç de kapanır ve bellek Windows'a döner.

| İki monitörlü tek bir bilgisayarda ölçüldü | |
|---|---|
| Boştayken kullandığı özel bellek | yaklaşık 0,1 MB |
| Kısayoldan seçim ekranına | yaklaşık 115 ms |
| Seçimden düzenleyiciye | yaklaşık 40 ms |

## Gizlilik

- Metin tanıma, Windows'un kendi motoruyla bilgisayarında çalışır.
- Görsel arama seçtiğin alanı Google'a veya Bing'e yükler; yalnız sen kullanınca. Yapay zekaya sor, görüntüyü seçtiğin hizmete yükler. Vizör başka hiçbir şey göndermez.
- Geri dönebilmen için son 12 görüntü bilgisayarındaki bir klasörde tutulur. Vizör kapanınca ve açılınca silinir.
- Kalıcı geçmiş kapalı gelir. Açarsan görüntüler yalnız bilgisayarında, seçtiğin süre kadar ve sansürlenmeden önceki haliyle saklanır.

## Kurulum

[Sürümler](https://github.com/mertflx/Vizor/releases/latest) sayfasından `Vizor.exe` dosyasını indir, istediğin klasöre koy ve çalıştır. Saatin yanında yaşar. 64 bit Windows 11'de geliştirildi ve sınandı.

Dosya imzalı olmadığı için Windows ilk açılışta uyarı gösterebilir.

## Derleme

[Rust](https://rustup.rs) ile Visual Studio C++ Build Tools ve bir Windows SDK gerekir.

```powershell
cargo build --release
```

`Vizor.exe --selftest <klasör>` çekirdeği, `Vizor.exe --uitest <klasör>` pencereleri gerçek monitörlerinde sınar. İkisi de klasöre rapor yazar ve kendi örnek görüntülerini çizer.

Bu sayfadaki görseller, `Vizor.exe --tanit <klasör>` ile alınan gerçek pencere görüntülerinden ve [`docs/kaynak`](docs/kaynak) içindeki sahnelerden üretilir.

## Lisans

[MIT](LICENSE). Kullanılan paketler [THIRD-PARTY.md](THIRD-PARTY.md) dosyasındadır.

macOS'taki [Shottr](https://shottr.cc)'dan esinlendi. Vizör ayrı bir projedir, onunla bağlantısı yoktur.
