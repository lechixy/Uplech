# GitHub'da sürüm yayınlama

GitHub'da bir sürüm yayınladığında `.github/workflows/release.yml` testleri çalıştırır, MSIX paketini derleyip imzalar ve sürüme iki dosya ekler: `Uplech_X.Y.Z.0_x64.msix` ve `Uplech.cer`.

İş akışının üç repository secret'ına ihtiyacı var. Environment ya da variable tanımlaman gerekmez. `GH_TOKEN` için de bir şey yapma, GitHub onu kendisi verir.

| Secret | İçeriği |
| --- | --- |
| `MSIX_CERT_PFX_BASE64` | İmza sertifikasının `.pfx` dosyası, base64 olarak |
| `MSIX_CERT_PASSWORD` | O `.pfx` dosyasının parolası |
| `GOOGLE_OAUTH_CLIENT_JSON` | Uygulamaya gömülen Google istemcisi. Nasıl oluşturulacağı [GOOGLE.md](GOOGLE.md) dosyasında. |

## Bir kez: secret'ları ekle

Komutları PowerShell 7'de sırayla çalıştır. `gh` ile depo sahibi olarak giriş yapmış olman gerekir (`gh auth status`).

**1.** İmza sertifikasını bul. Bugüne kadarki paketler `CN=YtUploader Dev` konulu sertifikayla imzalandı.

```powershell
Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | Format-List Subject, Thumbprint, NotAfter
```

**2.** Sertifikayı parolayla dışa aktar. Güçlü ve yeni bir parola yaz, bir parola yöneticisine kaydet. Dosyayı depo klasörüne koyma.

```powershell
$thumb = "SERTİFİKANIN_THUMBPRINT_DEĞERİ"
```

```powershell
$pfx = "$env:USERPROFILE\Documents\uplech-sign.pfx"
```

```powershell
Export-PfxCertificate -Cert "Cert:\CurrentUser\My\$thumb" -FilePath $pfx -Password (Read-Host "PFX parolası" -AsSecureString)
```

**3.** Dosyayı ilk secret olarak gönder. Değer ekrana yazılmaz.

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes($pfx)) | gh secret set MSIX_CERT_PFX_BASE64 --repo lechixy/Uplech
```

**4.** Parolayı ikinci secret olarak ekle. Komut parolayı sorar; 2. adımdakinin aynısını yaz.

```powershell
gh secret set MSIX_CERT_PASSWORD --repo lechixy/Uplech
```

**5.** Google istemcisini [GOOGLE.md](GOOGLE.md) 5. adımdaki gibi ekle, sonra üçünün de listede olduğuna bak.

```powershell
gh secret list --repo lechixy/Uplech
```

Komut yerine siteyi de kullanabilirsin: depo sayfasında **Settings › Secrets and variables › Actions › New repository secret**.

**6.** `uplech-sign.pfx` dosyasını güvenli bir yere yedekle, sonra Documents klasöründen sil. Bu dosyayı ele geçiren biri senin adına paket imzalayabilir. Kaybedersen yeni sertifikayla imzalanan paketler eski kurulumların üstüne yüklenemez, çünkü paketin yayıncısı sertifikanın Subject değeridir.

Sertifika kendinden imzalı olduğu için kullanıcıların `Uplech.cer` dosyasına bir kez güvenmesi gerekir. Store paketinde bu yoktur, onu Microsoft imzalar.

## Her sürümde

1. `Cargo.toml` içindeki `version` değerini değiştir, `cargo check` çalıştır ki `Cargo.lock` da güncellensin.
2. Değişikliği `main`'e birleştir. İş akışı etiketin gösterdiği commit'i derler, bu yüzden sürüm numarası `main`'e girmeden etiket oluşturma.
3. Sürüm notunu yaz. Uygulamadaki değişiklik günlüğü bu nottan gelir. İki dil için bölümleri şu satırlarla ayır; satırlar GitHub'da görünmez, uygulama kendi dilindekini gösterir:

   ```markdown
   <!-- tr -->
   - Türkçe notlar

   ---

   <!-- en -->
   - English notes
   ```

4. Sürümü yayınla. Etiket `vX.Y.Z` biçiminde ve `Cargo.toml` ile aynı olmalı. 1.0.0 için not hazır:

   ```powershell
   gh release create v1.0.0 --repo lechixy/Uplech --target main --title "Uplech 1.0.0" --notes-file docs/release-notes/1.0.0.md
   ```

5. **Actions** sekmesinden iş akışını izle. Bitince sürüm sayfasında `.msix` ve `.cer` dosyaları görünür.

Taslak ve ön sürümler uygulamada görünmez, güncelleme olarak da önerilmez.

## Sorun çıkarsa

| Hata | Çözüm |
| --- | --- |
| `Tag vX does not match Cargo.toml version` | Etiket, sürümü henüz değişmemiş bir commit'i gösteriyor. Sürümü ve etiketi sil, doğru commit'ten yeniden oluştur. |
| `Secret MSIX_CERT_PFX_BASE64 is not set` | Secret eklenmemiş ya da adı farklı yazılmış. |
| `Secret GOOGLE_OAUTH_CLIENT_JSON is not set` | Google istemcisi eklenmemiş, bkz. [GOOGLE.md](GOOGLE.md). |
| `not the JSON of a 'Desktop app' client` | Secret'taki dosya masaüstü istemcisine ait değil ya da eksik kopyalanmış. |
| `The specified network password is not correct` | `MSIX_CERT_PASSWORD`, `.pfx` parolasıyla aynı değil. 4. adımı tekrarla. |
| İmzalama adımı zaman damgasında kalıyor | DigiCert sunucusu yanıt vermiyor. İş akışını yeniden çalıştır. |

Düzeltmeden sonra yeni sürüm açman gerekmez: **Actions › Release › Run workflow** alanına mevcut etiketi yaz.
