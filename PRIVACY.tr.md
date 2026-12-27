# Uplech Gizlilik Politikası

[English](PRIVACY.md) • **Türkçe**

Yürürlük tarihi: 28 Aralık 2026

Uplech, bilgisayarındaki videoları YouTube kanalına yükleyen bir Windows uygulamasıdır. [lechixy](https://github.com/lechixy) tarafından geliştirilir. Bu politika, GitHub'dan da Microsoft Store'dan da kursan uygulama için geçerlidir.

## Kısaca

Uplech'in sunucusu, reklamı ve kullanım takibi yoktur. Geliştirici videolarını, hesabını ve girişini göremez. Uygulama işini yapmak için Google ve YouTube ile, yeni sürümlere bakmak için GitHub ile konuşur.

## YouTube API Hizmetleri

Uplech, [YouTube API Hizmetleri](https://developers.google.com/youtube)'ni kullanır. Uplech'i kullanarak [YouTube Hizmet Şartları](https://www.youtube.com/t/terms)'na bağlı olmayı kabul edersin. Google, kendisine ulaşan verileri [Google Gizlilik Politikası](http://www.google.com/policies/privacy)'na göre işler.

## Uygulama hangi verilere, neden erişir

| Veri | Neden | Nerede durur |
| --- | --- | --- |
| Seçtiğin video, küçük resim ve altyazılar ile izlediğin klasörlere gelen yeni videolar | YouTube'a yüklemek için | Bilgisayarında; YouTube'a yüklenir |
| Başlık, açıklama, etiket ve diğer video bilgileri | Videonla birlikte yayınlamak için | Bilgisayarında; YouTube'a gönderilir |
| Google giriş token'ları | Senin adına yükleme yapmak için | Windows Kimlik Bilgisi Yöneticisi |
| Yüklediklerinin işlenme durumu, küçük resimleri ve bağlantıları ile oynatma listelerinin adları | İlerlemeyi göstermek ve liste seçtirmek için | Bilgisayarında |
| Ayarlar ve izlenen klasörlerin listesi | Seçimlerini hatırlamak için | Bilgisayarında |

Girişi kendi tarayıcında, Google'ın sayfasında yaparsın. Uplech şifreni görmez.

Uygulamanın Google'dan istediği izinler:

- `youtube.upload`: video yüklemek ve küçük resmini ayarlamak
- `youtube.readonly`: yüklediklerinin işlenme durumunu ve oynatma listelerini okumak
- `youtube.force-ssl`: videoyu oynatma listesine eklemek ve altyazı yüklemek

Uplech, Google API'lerinden aldığı bilgileri kullanırken ve başka uygulamalara aktarırken, Sınırlı Kullanım şartları dahil [Google API Hizmetleri Kullanıcı Verileri Politikası](https://developers.google.com/terms/api-services-user-data-policy)'na uyar.

## Veriler kime gider

- **Google ve YouTube**, videolarını, bilgilerini ve giriş isteklerini alır.
- **Geliştirici**, Google Cloud'da yalnızca toplamları görür: örneğin Uplech'in bir günde kaç istek gönderdiğini ve kaçının başarısız olduğunu. Bu sayılar isteği kimin yaptığını ya da hangi videoyla ilgili olduğunu göstermez.
- **GitHub**, uygulama açıldıktan kısa süre sonra, güncelleme denetlediğinde ve güncelleme indirdiğinde bir istek alır. Her web isteği gibi bunda da IP adresin, ayrıca uygulamanın adı ve sürümü bulunur. Ayrıntılar [GitHub Gizlilik Bildirimi](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement)'nde.

Uplech'i kaynaktan derlersen kendi Google istemcini kullanırsın. Dosyası bilgisayarında kalır, toplamlar da kendi Google projende görünür.

Uplech verilerini satmaz, başka kimseyle paylaşmaz, çerez kullanmaz. Uygulamayı Microsoft Store'dan kurduysan mağaza verilerini Microsoft kendi gizlilik bildirimine göre işler.

## Veriler nasıl korunur

Google ve GitHub bağlantıları TLS ile şifrelenir. Giriş token'ları Windows Kimlik Bilgisi Yöneticisi'nde durur. Uygulamanın diğer verileri Windows kullanıcı profilinde saklanır ve Uplech tarafından şifrelenmez; Windows hesabını kullanabilen biri onları okuyabilir.

## Ne kadar saklanır, nasıl silinir

Veriler sen silene kadar bilgisayarında kalır.

- **Ayarlar › Çıkış yap**, giriş token'larını ve oynatma listesi adlarını bilgisayarından siler, Google'daki izni geri alır. Girişi paylaşan eski bir YtUploader kurulumu varsa o uygulama çalışmaya devam etsin diye Google'daki izin yerinde bırakılır; onu aşağıdaki Google sayfasından kaldırabilirsin.
- İzni istediğin zaman [Google güvenlik ayarları sayfasından](https://security.google.com/settings/security/permissions) geri alabilirsin.
- Kuyruktaki **Kaldır**, videonun kaydını Uplech'ten siler. Videoyu YouTube'dan silmez, bunu YouTube Studio'da yaparsın.
- Uygulamayı kaldırınca, yeniden kurduğunda geri gelsin diye ayarların `%USERPROFILE%\.uplech` klasöründe yedekli kalır. Her şeyi silmek için çıkış yap, uygulamayı kaldır ve bu klasörü sil. Uplech'i kurmadan çalıştırdıysan `%APPDATA%\Uplech` klasörünü de sil.

## Çocuklar

Uplech çocuklara yönelik değildir. Kullanmak için YouTube'a yükleme yapabilen bir Google hesabı gerekir.

## Değişiklikler

Politikadaki değişiklikler yeni tarihiyle bu sayfada yayınlanır. Bütün sürümler dosyanın [geçmişinde](https://github.com/lechixy/Uplech/commits/main/PRIVACY.tr.md) görünür.

## İletişim

Gizlilikle ilgili soruların için bir [issue](https://github.com/lechixy/Uplech/issues) aç. Issue'lar herkese açıktır, kişisel bilgi yazma; gerekiyorsa özel bir iletişim yolu iste.
