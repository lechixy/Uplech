<p align="center">
  <img width="60%" alt="Uplech afişi" src=".github/assets/banner.webp">
</p>

<p align="center">
  Videolarını YouTube'a yükleyen özgür ve açık kaynaklı Windows uygulaması 💖<br>
  Kuyruk, eşzamanlı yükleme, klasör senkronu. Rust ve GPUI ile yazıldı.
</p>

<p align="center">
  <a href="README.md">English</a> • <strong>Türkçe</strong>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-FF3B6B?style=flat-square" alt="Lisans: MIT"></a>
  <a href="packaging/AppxManifest.xml"><img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square" alt="Windows 10 veya 11"></a>
  <a href="https://github.com/lechixy/Uplech/releases"><img src="https://img.shields.io/github/v/release/lechixy/Uplech?style=flat-square&amp;label=release" alt="Son GitHub sürümü"></a>
  <a href="https://github.com/lechixy/Uplech/releases"><img src="https://img.shields.io/github/downloads/lechixy/Uplech/total?style=flat-square" alt="GitHub indirmeleri"></a>
  <a href="https://github.com/lechixy/Uplech/issues"><img src="https://img.shields.io/github/issues/lechixy/Uplech?style=flat-square" alt="Açık issue sayısı"></a>
</p>

<p align="center">
  <a href="#kurulum">İndir</a> •
  <a href="#özellikler">Özellikler</a> •
  <a href="#ekran-görüntüleri">Ekran görüntüleri</a> •
  <a href="#bilmen-gerekenler">Bilmen gerekenler</a> •
  <a href="#sss">SSS</a> •
  <a href="#katkıda-bulunma">Katkıda bulun</a>
</p>

<p align="center">
  <a href=".github/assets/demo.mp4"><img width="90%" alt="Üç videoyu yükleyen, klasör senkronu sayfasını gösteren ve koyu temadan açık temaya geçen Uplech" src=".github/assets/demo.webp"></a><br>
  <sub>Videonun tamamı için tıkla. Videodaki yüklemeler temsilidir.</sub>
</p>

## Neden Uplech?

Tarayıcıdan video yüklerken sekmeyi açık tutup bağlantının kopmamasını umarsın. Uplech videolarını sıraya alır, birkaçını aynı anda gönderir, yarıda kalanı kaldığı yerden sürdürür ve YouTube işlemeyi bitirene kadar takip eder. Kayıt aldığın ya da kurgu çıktısı verdiğin klasörü göster; oraya düşen yeni videoları kendisi yükler.

> [!IMPORTANT]
> **Bağımsız, resmî olmayan proje.** Uplech, YouTube API Hizmetleri'ni kullanır ama YouTube veya Google ile bir bağı yoktur; onlar tarafından onaylanmaz veya desteklenmez. Uygulamayı kullanarak [YouTube Hizmet Şartları](https://www.youtube.com/t/terms)'nı kabul edersin.

## Özellikler

- **Kuyruk ve eşzamanlı yükleme:** istediğin kadar video ekle, 20 taneye kadar aynı anda gönder; hız ve kalan süre canlı görünür.
- **Duraklat, sürdür:** duraklattığın, bağlantısı kopan ya da bilgisayar kapanınca yarım kalan yükleme kaldığı yerden devam eder.
- **İşlenmeyi takip et:** YouTube'un ne kadar ilerlediğini gör, video hazır olunca Windows bildirimi al.
- **Klasör senkronu:** izlenen klasöre gelen video, yazılması bitince kendiliğinden yüklenir.
- **Dosyaya ne olacağını seç:** senkronla yüklenen dosya silinsin, Geri Dönüşüm Kutusu'na gitsin ya da yerinde kalsın.
- **Bütün ayrıntılar:** başlık, açıklama, görünürlük, kategori, etiket, oynatma listesi, zamanlanmış yayın, özel küçük resim ve altyazı.
- **Başlık şablonu:** senkron videolarının başlığını dosya adı, klasör ve tarihten oluştur.
- **Hızı sınırla:** bağlantının bir kısmı diğer işlerine kalsın.
- **Ayak altında durmaz:** tepsiye küçülür, Windows ile başlar.
- **Kendine göre ayarla:** açık, koyu veya sistem teması; istersen azaltılmış animasyonlar.
- **Dilini seç:** Türkçe ve İngilizce, sistem dilini takip etme seçeneğiyle.

Uplech'i beğendiysen [GitHub'da bir yıldız bırak](https://github.com/lechixy/Uplech) ⭐ Bana çok destek olur.

## Ekran görüntüleri

<table>
  <tr>
    <td align="center" width="50%"><img src=".github/assets/queue.tr.webp" alt="yükleme formu ve süren üç yüklemeyle kuyruk" width="480"><br><strong>Kuyruk</strong></td>
    <td align="center" width="50%"><img src=".github/assets/details.tr.webp" alt="kategori, etiket, oynatma listesi ve yayın zamanı alanları" width="480"><br><strong>Video ayrıntıları</strong></td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src=".github/assets/folders.tr.webp" alt="izlenen iki klasör ve klasör ekleme formu" width="480"><br><strong>Klasör senkronu</strong></td>
    <td align="center" width="50%"><img src=".github/assets/settings.tr.webp" alt="açık temada ayarlar sayfası" width="480"><br><strong>Ayarlar, açık tema</strong></td>
  </tr>
</table>

## Kurulum

**64 bit Windows 10 sürüm 1809 veya üzeri ya da Windows 11 gerekir.**

<p align="center">
  <a href="https://github.com/lechixy/Uplech/releases"><img src="https://img.shields.io/badge/%C4%B0ndir-GitHub-181717?style=for-the-badge&amp;logo=github" alt="GitHub sürümlerinden indir"></a>
</p>

### GitHub'dan kur

GitHub'daki paket projenin kendi sertifikasıyla imzalı ve Windows bu sertifikayı tanımıyor. Bir kez güvenmen gerekir:

1. [Sürümler](https://github.com/lechixy/Uplech/releases) sayfasından `Uplech_X.Y.Z.0_x64.msix` ve `Uplech.cer` dosyalarını indir.
2. `Uplech.cer` dosyasını aç ve sırayla **Sertifika Yükle › Yerel Makine › Tüm sertifikaları aşağıdaki depolama alanına yerleştir › Güvenilen Kişiler** seçeneklerini seç. Yönetici izni ister.
3. `.msix` dosyasını aç ve **Yükle**'ye bas.

Sertifikaya yalnızca bu depodan indirdiysen güven, çünkü Windows bundan sonra onunla imzalanan her paketi kabul eder. Sonraki sürümler uygulamanın içinden kurulur, bu adımlar tekrarlanmaz.

### YouTube kanalını bağla

Bir video ekle. İlk yüklemede Google'a giriş yapman için tarayıcın açılır; YouTube kanalının olduğu hesabı seç. Başka bir kurulum yok.

### Kaynaktan derle

[Rust](https://rustup.rs/) ve C++ iş yüküyle birlikte Visual Studio Build Tools gerekir. Doğru Rust sürümünü `rust-toolchain.toml` seçer.

```powershell
git clone https://github.com/lechixy/Uplech.git
cd Uplech
cargo run --release
```

Bağlayıcı `LNK1104` hatası verirse yol çok uzundur; `CARGO_TARGET_DIR` değişkenini `C:\t` gibi kısa bir klasöre ayarla. Kodun yapısı ve MSIX paketi [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) dosyasında.

Kaynaktan derlenen uygulamada Google istemcisi bulunmaz; karşılama ekranları kendi ücretsiz istemcini nasıl oluşturacağını anlatır.

## Bilmen gerekenler

- **Senkron dosyaları varsayılan olarak kalıcı silinir.** Yeni klasörler **Kalıcı olarak sil** seçili gelir ve dosya Geri Dönüşüm Kutusu'na uğramaz. Silme, ancak YouTube işlemeyi bitirdikten sonra ve dosya değişmediyse yapılır. Klasörü eklerken başka bir eylem seçebilir, varsayılanı **Ayarlar**'dan değiştirebilirsin.
- Elle eklediğin videoların dosyasına dokunulmaz.
- Klasör senkronu Uplech açıkken çalışır, tepsideyken de. Alt klasörler taranmaz.
- Başka bir şey seçmezsen yeni yüklemeler gizli olur.
- YouTube, Uplech'e tüm kullanıcıların ortak kullandığı [günlük bir yükleme hakkı](https://developers.google.com/youtube/v3/determine_quota_cost) verir. Hak dolunca Uplech bunu söyler; Pasifik saatiyle gece yarısından sonra yeniden deneyebilirsin. YouTube kanalına ayrıca sınır koyabilir.
- `state.json` dosyasını issue'lara ekleme, içinde yarım yüklemelerin bağlantıları var.

## Bildirimler ve gizlilik

- Uplech'in sunucusu, reklamı ve kullanım takibi yok. Videolar doğrudan bilgisayarından YouTube'a gider.
- Google girişi Windows Kimlik Bilgisi Yöneticisi'nde durur. **Ayarlar › Çıkış yap** onu siler ve Google'daki izni geri alır. İzni [Google'ın izinler sayfasından](https://security.google.com/settings/security/permissions) da kaldırabilirsin.
- Uygulama yeni sürümleri ve sürüm notlarını GitHub'dan sorar.
- Tamamı [gizlilik politikasında](PRIVACY.tr.md). Yüklediklerin için Google'ın [gizlilik politikası](https://policies.google.com/privacy) geçerlidir.

## Katkıda bulunma

Hata bildirimleri, özellik istekleri, çeviriler ve kod katkıları memnuniyetle karşılanır.

- Pull request açmadan önce [katkı rehberini](.github/CONTRIBUTING.md) oku.
- Hata bildirmek veya özellik önermek için [issue şablonlarını](https://github.com/lechixy/Uplech/issues/new/choose) kullan.
- Katılırken [Davranış Kuralları](.github/CODE_OF_CONDUCT.md)'na uy.
- Güvenlik açıklarını [Güvenlik Politikası](.github/SECURITY.md)'nda anlatıldığı gibi özel olarak bildir.

## Dil desteği

| Dil | Uygulama arayüzü | README |
| --- | --- | --- |
| English | Destekleniyor | [English](README.md) |
| Türkçe | Destekleniyor | [Türkçe](README.tr.md) |

İki dil kodda yan yana durur: [src/i18n.rs](src/i18n.rs) içindeki `l(...)` ve `t!(...)`.

## SSS

### Ücretsiz mi?

Evet. Uygulama ücretsiz ve açık kaynak.

### Google "bu uygulama doğrulanmadı" diyor, normal mi?

Google, Uplech'i inceleyene kadar bu uyarıyı gösterir. Sayfadaki adın **Uplech** olduğuna ve uygulamayı bu depodan ya da Microsoft Store'dan kurduğuna bak. İçin rahat etmezse inceleme bitene kadar bekleyebilirsin.

### Uplech şifremi görür mü?

Hayır. Girişi kendi tarayıcında, Google'ın sayfasında yaparsın. Uplech'e yalnızca video yükleyip yönetmesini sağlayan bir token gelir.

### İnternetim koparsa ya da uygulamayı kapatırsam ne olur?

Uplech kendisi yeniden dener. Kapatıldıysa yükleme kuyrukta duraklatılmış olarak bekler, **Devam et** ile kaldığı yerden sürer.

### Bilgisayarım kapalıyken yükler mi?

Hayır. Arada sunucu yok; bilgisayarın ve Uplech açık olmalı.

### Hangi video biçimleri çalışır?

YouTube'un kabul ettikleri. Uplech dosyayı olduğu gibi gönderir, dönüştürmez.

### Yeniden kurunca ayarlarım kalır mı?

Kalır. Ayarların ve klasörlerin `%USERPROFILE%\.uplech` klasörüne yedeklenir ve geri yüklenir. Her şey silinsin istersen o klasörü de sil.

## Bağımlılıklar

| Proje | Kullanım amacı |
| --- | --- |
| [GPUI Kit](https://crates.io/crates/gpui-kit) & [GPUI](https://www.gpui.rs/) | Ekran kartıyla çizilen yerel arayüz |
| [reqwest](https://github.com/seanmonstar/reqwest) & [rustls](https://github.com/rustls/rustls) | Yüklemeler ve API istekleri |
| [serde](https://serde.rs/) | Ayarlar, kuyruk ve API verileri |
| [windows-rs](https://github.com/microsoft/windows-rs) | Tepsi, bildirimler, Kimlik Bilgisi Yöneticisi ve başlangıç |
| [Lucide](https://lucide.dev/) | Simgeler |

Yüklemeler [YouTube Data API](https://developers.google.com/youtube/v3) ile yapılır. Sürümler için [Cargo.toml](Cargo.toml) dosyasına bak. Bağımlılıklar kendi lisanslarını korur.

## Lisans

Uplech [MIT Lisansı](LICENSE) ile sunulur.
