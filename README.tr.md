<p align="right"><a href="README.md">English</a> · <b>Türkçe</b></p>

<p align="center"><img src="docs/vizor.webp" width="100%" alt="Vizor: alanı seç, işaretle, kişisel bilgileri gizle, metni kopyala"></p>

<h1 align="center">Vizor</h1>
<p align="center">Windows için ekran görüntüsü aracı: seç, işaretle, ölç, özel bilgileri gizle, metni oku.<br>
Rust ile yazılmış 3,1 MB'lık tek dosya. Başka bir şey kurmak gerekmez.</p>

<p align="center"><a href="https://github.com/mertflx/Vizor/releases/latest"><b>Windows için indir</b></a></p>

## Neler yapar

<table>
<tr>
<td width="50%"><img src="docs/pencere.webp" width="100%" alt="İmlecin altındaki pencere vurgulanır, tıklayınca yakalanır"><br><b>Tek tıkla pencere.</b> Sürüklersen alanı, tıklarsan imlecin altındaki pencereyi alır.</td>
<td width="50%"><img src="docs/ekranlar.webp" width="100%" alt="Bir monitörde başlayıp ötekinde biten seçim"><br><b>Birden fazla monitör.</b> Hepsi aynı anda ve kendi pikselleriyle yakalanır; ölçekleri farklı olsa da.</td>
</tr>
<tr>
<td><img src="docs/kaydirma.webp" width="100%" alt="Kayan sayfa tek uzun görüntüye dönüşür"><br><b>Kaydırmalı yakalama.</b> Alanı seç; Vizor kaydırır ve parçaları birleştirir. Elle de kaydırabilirsin.</td>
<td><img src="docs/kesme.webp" width="100%" alt="Aradaki boş şerit çıkar ve iki yan birleşir"><br><b>Aradan kesme.</b> Gereksiz bölümü çıkarır; istersen birleştiği yere kesik çizgi koyar.</td>
</tr>
<tr>
<td><img src="docs/yz.webp" width="100%" alt="Seçilen alan bir yapay zeka sohbetine yapıştırılır"><br><b>Yapay zekaya sor.</b> Seçtiğin hizmeti tarayıcında açar ve görüntüyü yapıştırır. Mesajı sen gönderirsin.</td>
<td valign="top"><b>Kişisel bilgileri gizle.</b> <code>Ctrl+Shift+B</code> e-posta, telefon, IP adresi, kart, IBAN, kimlik numarası, anahtar ve parolaları bulup siler. Metin tanıma her şeyi yakalayamaz: paylaşmadan önce göz at.</td>
</tr>
</table>

### Hepsi

| | |
|---|---|
| **Yakala** | Alan, pencere, imlecin olduğu monitör, son alanı yeniden veya kayan uzun bir sayfa |
| **İşaretle** | Ok, metin, kutu, elips, çizgi, serbest çizim, vurgulayıcı, numaralı adımlar, sahne ışığı, büyüteç |
| **Gizle** | Pikselle, bulanıklaştır veya sil; yalnız yazıları gizle; kişisel bilgileri kendisi bulsun |
| **Oku** | Metin tanıma (OCR) ve QR kod, doğrudan panoya |
| **Ölç** | Piksel olarak uzaklık, imlecin altındaki renk, içeriğe oturma |
| **Ara** | Google Lens veya Bing ile görsel arama |
| **Sun** | Geçişli arka plan, boşluk, gölge ve yuvarlak köşe |
| **Elinin altında tut** | Görüntüyü öteki pencerelerin üstüne sabitle, başka uygulamaya sürükle veya geçmişte ara |
| **HDR** | HDR açık monitörde renkleri normal ekrana göre düzeltir |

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
| `Win+Shift+Y` | Yapay zekaya sor |
| `Ctrl+Shift+6` | Ekranda piksel ölç: imlecin altındaki renk dört yönde kaç piksel sürüyor; `Shift`+tekerlek renk toleransını değiştirir, tık ölçüyü kopyalar. Düzenleyicideki cetvel (`U`) de aynı şekilde çalışır |

Bir işe ikinci kısayol eklemek için Ayarlar'da satırındaki **+** düğmesine bas. F1–F24, Insert, Home, End, Page Up/Down, Pause, Print Screen, Scroll Lock ve medya tuşları tek başına da atanır; örneğin kullanmadığın bir tuşu F15 yapıp kısayol olarak kullanabilirsin.

<details><summary>Seçerken ve düzenleyicide</summary>

**Seçerken:** sürükle alan · tıkla pencere · `L` büyüteç · `Z` basılı 8× yakınlaşma · `Ctrl` basılı yavaş imleç · oklar veya `WASD` 1 px · `Shift` kare · `Boşluk` seçimi taşır · `Enter` tüm monitör · `Esc` vazgeç

**Araçlar:** `V` seç · `A` ok · `T` metin · `U` cetvel · `R` dikdörtgen · `G` arka plan · `F` serbest çizim · `M` büyüteç · `B` bulanıklaştır · `H` vurgulayıcı · `S` sahne ışığı · `C` sayaç · `O` elips · `L` çizgi · `K` aradan kes

**Çıktı:** `Ctrl+Shift+C` kopyala · `Ctrl+S` kaydet · `Ctrl+Shift+S` farklı kaydet · `Ctrl+P` sabitle · `Ctrl+O` metni oku · `Ctrl+F` görsel ara · `Ctrl+J` yapay zekaya sor · `Ctrl+Shift+B` kişisel bilgileri bul · `Ctrl+H` geçmiş

**Renk:** `Tab` imlecin altındaki rengi kopyalar

</details>

## Bilgisayarı yormaz

Bellekte yalnız kısayolları ve saatin yanındaki simgeyi bekleyen küçük bir parça kalır. Yakalama ve düzenleme ayrı bir süreçte çalışır; pencere kapanınca süreç de kapanır ve bellek Windows'a döner.

| İki monitörlü tek bir bilgisayarda, 1.2 sürümüyle ölçüldü | |
|---|---|
| Boştayken kullandığı özel bellek | yaklaşık 0,1 MB |
| Kısayoldan seçim ekranına | yaklaşık 115 ms |
| Seçimden düzenleyiciye | yaklaşık 40 ms |

## Gizlilik

- Metin tanıma, Windows'un kendi motoruyla bilgisayarında çalışır.
- Görsel arama seçtiğin alanı Google'a veya Bing'e yükler; yalnız sen kullanınca. Yapay zekaya sor, görüntüyü seçtiğin hizmete yükler.
- Vizor günde bir kez GitHub'a son sürümü sorar. GitHub bu sırada IP adresini görür; görüntü ya da kullanım bilgisi gönderilmez. Ayarlar > Genel'den kapatılır. Vizor başka hiçbir şey göndermez.
- Geri dönebilmen için son 12 görüntü bilgisayarındaki bir klasörde tutulur. Vizor kapanınca ve açılınca silinir.
- Kalıcı geçmiş kapalı gelir. Açarsan görüntüler yalnız bilgisayarında, seçtiğin süre kadar ve sansürlenmeden önceki haliyle saklanır.

## Kurulum

[Sürümler](https://github.com/mertflx/Vizor/releases/latest) sayfasından `Vizor.exe` dosyasını indir, istediğin klasöre koy ve çalıştır. Saatin yanında yaşar. 64 bit Windows 11'de geliştirildi ve sınandı.

Yeni sürüm çıkınca Vizor haber verir. **Güncelle** dersen indirir, dosyanın özetini GitHub'dakiyle karşılaştırır ve açık Vizor pencereleri kapanınca kendini yeniler. Elle bakmak için: Ayarlar > Hakkında. 1.5.1 ve öncesinde bu özellik yoktur; o sürümlerde Vizor'dan çıkıp dosyayı kendin değiştir.

Dosya imzalı olmadığı için Windows ilk açılışta uyarı gösterebilir.

## Derleme

[Rust](https://rustup.rs) ile Visual Studio C++ Build Tools ve bir Windows SDK gerekir.

```powershell
cargo build --release
```

`Vizor.exe --selftest <klasör>` çekirdeği, `Vizor.exe --uitest <klasör>` pencereleri gerçek monitörlerinde sınar. İkisi de klasöre rapor yazar ve kendi örnek görüntülerini çizer.

En üstteki animasyon çizilmiş bir sahnedir ([`yakin-plan.html`](docs/kaynak/yakin-plan.html)). Bu sayfadaki diğer görseller, `Vizor.exe --tanit <klasör>` ile alınan gerçek pencere görüntülerinden ve [`docs/kaynak`](docs/kaynak) içindeki sahnelerden üretilir.

## Lisans

[MIT](LICENSE). Kullanılan paketler [THIRD-PARTY.md](THIRD-PARTY.md) dosyasındadır.

macOS'taki [Shottr](https://shottr.cc)'dan esinlendi. Vizor ayrı bir projedir, onunla bağlantısı yoktur.
