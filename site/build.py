"""Builds the public site into dist/site: a home page and the privacy policy,
both in English and Turkish. Google's app verification needs them on one
domain (docs/GOOGLE.md). The policy comes from PRIVACY.md and PRIVACY.tr.md,
so the site cannot fall behind them.

    pip install markdown
    python site/build.py
"""

import re
import shutil
from html import escape
from pathlib import Path

import markdown

# The content="..." code of Search Console's "HTML tag" method. Not a secret.
SEARCH_CONSOLE = "dGHp-nKu0UAL4mZMNj1B8EGvg05vIuD--dZT_yBJ_U0"

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "dist" / "site"
REPO = "https://github.com/lechixy/Uplech"
TERMS = "https://www.youtube.com/t/terms"

TEXT = {
    "en": {
        "home": "index.html", "policy": "privacy.html", "source": "PRIVACY.md",
        "other": "tr", "other_label": "Türkçe",
        "policy_label": "Privacy policy", "download": "Download for Windows",
        "title": "Uplech: upload your videos to YouTube from Windows",
        "h1": "Upload to YouTube without watching a browser tab",
        "lead": "Uplech is a free, open source Windows app. Add your videos to its queue or choose a folder to watch. It uploads them to your YouTube channel and tells you when they are ready.",
        "video": "Three uploads in the queue, the folder sync page, and the light and dark themes",
        "simulated": "The uploads in this video are simulated.",
        "features_h": "What it does",
        "features": [
            ("Queue", "Sends up to 20 videos at once and shows speed and time left."),
            ("Resume", "Continues where an upload stopped after a lost connection or a restart."),
            ("Folder sync", "Uploads new videos from the folders you choose while the app is running."),
            ("Video details", "Title, description, visibility, category, tags, playlist, publishing time, thumbnail, and captions."),
            ("Processing", "Follows YouTube's processing and notifies you when the video can be watched."),
            ("No server", "Videos go from your computer to YouTube. No ads and no analytics."),
        ],
        "data_h": "How Uplech uses your Google account",
        "data": "You sign in on Google's page in your browser, so Uplech never sees your password. It asks for three permissions:",
        "cols": ("Permission", "What Uplech does with it"),
        "scopes": [
            ("youtube.upload", "Uploads the videos you add and sets the thumbnails you choose."),
            ("youtube.readonly", "Reads the processing status of your uploads and the names of your playlists."),
            ("youtube.force-ssl", "Adds an uploaded video to the playlist you choose and uploads your caption file."),
        ],
        "after": 'Your sign-in stays on your computer, in Windows Credential Manager. <strong>Settings › Sign out</strong> deletes it and withdraws the permission. You can also do that on <a href="https://security.google.com/settings/security/permissions">Google\'s permissions page</a>. The <a href="privacy.html">privacy policy</a> has the details.',
        "terms": "YouTube Terms of Service", "contact": "Contact",
        "legal": "Uplech is an independent project and is not affiliated with, endorsed by, or sponsored by YouTube or Google.",
    },
    "tr": {
        "home": "tr.html", "policy": "privacy.tr.html", "source": "PRIVACY.tr.md",
        "other": "en", "other_label": "English",
        "policy_label": "Gizlilik politikası", "download": "Windows için indir",
        "title": "Uplech: videolarını Windows'tan YouTube'a yükle",
        "h1": "Tarayıcı sekmesi beklemeden YouTube'a yükle",
        "lead": "Uplech ücretsiz ve açık kaynak bir Windows uygulaması. Videolarını kuyruğa ekle ya da izlenecek bir klasör seç. Uplech onları YouTube kanalına yükler, hazır olunca haber verir.",
        "video": "Kuyrukta üç yükleme, klasör senkronu sayfası, açık ve koyu tema",
        "simulated": "Videodaki yüklemeler temsilîdir.",
        "features_h": "Neler yapar",
        "features": [
            ("Kuyruk", "Aynı anda 20 videoya kadar gönderir, hızı ve kalan süreyi gösterir."),
            ("Kaldığı yerden sürdürme", "Bağlantı kopsa da bilgisayar yeniden başlasa da yükleme durduğu yerden devam eder."),
            ("Klasör senkronu", "Uygulama açıkken seçtiğin klasörlere gelen yeni videoları yükler."),
            ("Video bilgileri", "Başlık, açıklama, görünürlük, kategori, etiket, oynatma listesi, yayın zamanı, küçük resim ve altyazı."),
            ("İşlenme takibi", "YouTube'un işlemesini izler, video izlenebilir olunca bildirim gönderir."),
            ("Arada sunucu yok", "Videolar bilgisayarından YouTube'a gider. Reklam ve kullanım takibi yok."),
        ],
        "data_h": "Uplech Google hesabını nasıl kullanır",
        "data": "Girişi tarayıcında, Google'ın sayfasında yaparsın; Uplech şifreni görmez. Üç izin ister:",
        "cols": ("İzin", "Uplech bununla ne yapar"),
        "scopes": [
            ("youtube.upload", "Eklediğin videoları yükler, seçtiğin küçük resmi ayarlar."),
            ("youtube.readonly", "Yüklediklerinin işlenme durumunu ve oynatma listelerinin adlarını okur."),
            ("youtube.force-ssl", "Yüklenen videoyu seçtiğin oynatma listesine ekler, altyazı dosyanı yükler."),
        ],
        "after": 'Girişin bilgisayarında, Windows Kimlik Bilgisi Yöneticisi\'nde durur. <strong>Ayarlar › Çıkış yap</strong> onu siler ve izni geri alır. İzni <a href="https://security.google.com/settings/security/permissions">Google\'ın izinler sayfasından</a> da kaldırabilirsin. Ayrıntılar <a href="privacy.tr.html">gizlilik politikasında</a>.',
        "terms": "YouTube Hizmet Şartları", "contact": "İletişim",
        "legal": "Uplech bağımsız bir projedir; YouTube veya Google ile bağı yoktur, onlar tarafından onaylanmaz veya desteklenmez.",
    },
}


def page(lang, title, body, kind):
    t = TEXT[lang]
    other = TEXT[t["other"]][kind]
    verify = f'<meta name="google-site-verification" content="{escape(SEARCH_CONSOLE)}">\n' if SEARCH_CONSOLE else ""
    return f"""<!DOCTYPE html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
{verify}<title>{escape(title)}</title>
<meta name="description" content="{escape(t['lead'])}">
<link rel="icon" href="logo-120.png">
<link rel="stylesheet" href="style.css">
</head>
<body>
<header><div class="wrap">
<img src="logo-120.png" alt=""><a href="{t['home']}"><strong>Uplech</strong></a>
<nav><a href="{t['policy']}">{t['policy_label']}</a><a href="{REPO}">GitHub</a><a href="{other}" hreflang="{t['other']}" lang="{t['other']}">{t['other_label']}</a></nav>
</div></header>
<main class="wrap">
{body}
</main>
<footer><div class="wrap">
<nav><a href="{t['policy']}">{t['policy_label']}</a><a href="{TERMS}">{t['terms']}</a><a href="{REPO}/issues">{t['contact']}</a></nav>
<p>{t['legal']}</p>
</div></footer>
</body>
</html>
"""


def home(lang):
    t = TEXT[lang]
    features = "\n".join(f"<div><h3>{escape(h)}</h3><p>{escape(p)}</p></div>" for h, p in t["features"])
    scopes = "\n".join(f"<tr><td><code>{s}</code></td><td>{escape(p)}</td></tr>" for s, p in t["scopes"])
    return f"""<h1>{t['h1']}</h1>
<p class="lead">{t['lead']}</p>
<a class="button" href="{REPO}/releases">{t['download']}</a>
<video controls muted playsinline preload="metadata" poster="poster.webp" aria-label="{escape(t['video'])}"><source src="demo.mp4" type="video/mp4"></video>
<p class="note">{t['simulated']}</p>
<h2>{t['features_h']}</h2>
<div class="features">
{features}
</div>
<h2>{t['data_h']}</h2>
<p>{t['data']}</p>
<div class="scroll"><table><thead><tr><th>{t['cols'][0]}</th><th>{t['cols'][1]}</th></tr></thead><tbody>
{scopes}
</tbody></table></div>
<p>{t['after']}</p>"""


def policy(lang):
    text = (ROOT / TEXT[lang]["source"]).read_text(encoding="utf-8")
    # The language links at the top are in the page header here.
    text = re.sub(r"^.*\]\(PRIVACY[^)]*\).*\n", "", text, count=1, flags=re.M)
    html = markdown.markdown(text, extensions=["tables"])
    html = html.replace("<table>", '<div class="scroll"><table>').replace("</table>", "</table></div>")
    return f'<div class="policy">{html}</div>'


def main():
    shutil.rmtree(OUT, ignore_errors=True)
    OUT.mkdir(parents=True)
    for lang, t in TEXT.items():
        (OUT / t["home"]).write_text(page(lang, t["title"], home(lang), "home"), encoding="utf-8")
        title = f"{t['policy_label']} · Uplech"
        (OUT / t["policy"]).write_text(page(lang, title, policy(lang), "policy"), encoding="utf-8")
    for name in ("style.css", "logo-120.png"):
        shutil.copy(ROOT / "site" / name, OUT)
    assets = ROOT / ".github" / "assets"
    shutil.copy(assets / "demo.mp4", OUT)
    shutil.copy(assets / "queue.webp", OUT / "poster.webp")


if __name__ == "__main__":
    main()
