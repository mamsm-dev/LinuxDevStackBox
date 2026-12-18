<p align="center"><img src="src-tauri/icons/128x128@2x.png" alt="LinuxDevStackBox" width="128"></p>

<div dir="rtl">

<p align="center"><img src="docs/images/banner.jpg" alt="LinuxDevStackBox - محیط مدیریت توسعه برای لینوکس" width="100%"></p>

# LinuxDevStackBox

[English](README.md) · [فارسی](README.fa.md)

![License: MIT](https://img.shields.io/github/license/mamsm-dev/LinuxDevStackBox?style=flat-square)
![Linux](https://img.shields.io/badge/Linux-AppImage%20%7C%20deb%20%7C%20rpm%20%7C%20Arch-FCC624?style=flat-square&logo=linux&logoColor=black)
![Release](https://img.shields.io/github/v/release/mamsm-dev/LinuxDevStackBox?style=flat-square)

**محیط توسعه وب محلی برای لینوکس، مناسب PHP و Node.js.** Apache، MySQL/MariaDB، PostgreSQL، Redis، MongoDB، Mailpit، phpMyAdmin، PHP و برنامه‌های Node.js شما در یک برنامه دسکتاپ که به‌صورت AppImage، `.deb`، `.rpm` و بسته Arch ارائه می‌شود. جایگزینی رایگان و مدرن برای XAMPP/LAMPP.

LinuxDevStackBox نسخه لینوکسی پروژه [DevStackBox](https://github.com/DevStackBox/DevStackBox) است (که در اصل برای ویندوز نوشته شده بود؛ سازنده: Nomad Programmer) و توسط [mamsm-dev](https://github.com/mamsm-dev) نگهداری می‌شود. با Tauri (Rust) و React ساخته شده است.

> **وضعیت:** پورت اولیه. برنامه روی Arch Linux اجرا می‌شود و سرویس‌ها کار می‌کنند؛ بسته‌های `.deb` و `.rpm` و فرایند به‌روزرسانی روی سیستم‌های واقعی کم تست شده‌اند. مشکلات را در [Issues](https://github.com/mamsm-dev/LinuxDevStackBox/issues) گزارش کنید.

## امکانات

- راه‌اندازی، توقف و پایش Apache، MySQL/MariaDB و PHP از یک پنجره، همراه با آیکون سینی سیستم
- چند نسخه PHP (از ۸.۲ تا ۸.۵) با امکان انتخاب برای هر پروژه
- مدیریت پروژه‌ها و ویرچوال‌هاست (دامنه‌های `.test` از طریق `/etc/hosts`)
- HTTPS محلی با CA ساخته‌شده روی سیستم خودتان
- مدیریت پایگاه داده (ساخت، ایمپورت، اکسپورت، بکاپ، کاربران و دسترسی‌ها) و phpMyAdmin همراه برنامه
- پشتیبانی اختیاری از PostgreSQL: نمونه‌ی مستقل روی پورت ۵۴۳۲ با شروع/توقف، لاگ، ویرایش تنظیمات، دیتابیس‌ها، نقش‌ها، بکاپ/ریستور و نصب و اجرای pgAdmin 4
- برنامه‌های Node.js: پوشه‌ی پروژه را اضافه کنید، با یک کلیک اجرا کنید، لاگ ببینید و دامنه‌ی `.test` بدهید (پروکسی معکوس Apache با پشتیبانی WebSocket)
- سرویس‌های اختیاری توسعه: Redis، MongoDB و Mailpit (گیرنده‌ی ایمیل محلی) با شروع/توقف و لاگ
- ویرایشگر تنظیمات با بکاپ، نمایش لاگ‌ها، بکاپ کامل و ترمینال داخلی
- ایمپورت از XAMPP/LAMPP (مسیر `/opt/lampp`)
- رابط فارسی (راست‌به‌چپ) و انگلیسی؛ بدون ارسال هیچ داده‌ای (telemetry)

## نصب

بسته مناسب توزیع خودتان را از [آخرین ریلیز](https://github.com/mamsm-dev/LinuxDevStackBox/releases/latest) دانلود کنید:

| توزیع | فایل | نصب |
| --- | --- | --- |
| Debian / Ubuntu / Mint | `.deb` | `sudo apt install ./LinuxDevStackBox_*.deb` |
| Fedora / openSUSE / RHEL | `.rpm` | `sudo dnf install ./LinuxDevStackBox-*.rpm` |
| Arch / Manjaro / EndeavourOS | `.pkg.tar.zst` | `sudo pacman -U linuxdevstackbox-*.pkg.tar.zst` |
| هر توزیعی | `.AppImage` | `chmod +x LinuxDevStackBox_*.AppImage && ./LinuxDevStackBox_*.AppImage` |

بسته‌های `.deb`، `.rpm` و Arch خودشان Apache، MariaDB/MySQL و `php-cgi` را به‌عنوان وابستگی نصب می‌کنند. فایل **AppImage آن‌ها را همراه ندارد** و باید خودتان نصب کنید:

| جزء | Debian/Ubuntu | Fedora | Arch |
| --- | --- | --- | --- |
| Apache | `apache2` | `httpd` | `apache` |
| پایگاه داده | `mariadb-server` یا `mysql-server` | `mariadb-server` | `mariadb` |
| PHP | `php-cgi php-cli php-mysql` | `php-cgi php-cli php-mysqlnd` | `php php-cgi` |

PostgreSQL اختیاری است و همراه بسته‌ها نصب نمی‌شود: بسته `postgresql` (دبیان/اوبونتو و Arch) یا `postgresql-server` (فدورا) و برای PHP بسته `php-pgsql` را نصب کنید، یا `bash scripts/install-deps.sh postgres` را اجرا کنید. برنامه نمونه‌ی مستقل خودش را با پوشه‌ی داده‌ی جدا اجرا می‌کند؛ پس سرویس `postgresql` خود توزیع (که آن هم از پورت ۵۴۳۲ استفاده می‌کند) باید غیرفعال بماند. pgAdmin 4 از داخل خود برنامه در یک محیط پایتون جدا نصب می‌شود (به `python3` همراه `venv` و اینترنت نیاز دارد).

یا `bash scripts/install-deps.sh` را اجرا کنید. این دستور سرویس‌های خود توزیع (Apache/MariaDB) را هم غیرفعال می‌کند تا با برنامه تداخل نداشته باشند (مثلاً روی پورت ۳۳۰۶).

نکات AppImage: اگر اجرا نشد، FUSE را نصب کنید (`sudo apt install libfuse2`). اگر پنجره خالی (سیاه) بود، با `WEBKIT_DISABLE_DMABUF_RENDERER=1` اجرا کنید.

## به‌روزرسانی

هنگام اجرا، برنامه [آخرین ریلیز گیت‌هاب](https://github.com/mamsm-dev/LinuxDevStackBox/releases/latest) را بررسی می‌کند. اگر نسخه جدیدتری باشد اطلاع می‌دهد و می‌پرسد که به‌روزرسانی کند یا نه. در بسته‌های بومی (`.deb`، `.rpm`، Arch) فایل دانلود، با `SHA256SUMS.txt` بررسی و با `pkexec` نصب می‌شود؛ AppImage خودش را جایگزین می‌کند. می‌توانید رد کنید و به کارتان ادامه دهید. تنها درخواست برنامه، به API عمومی گیت‌هاب است.

## استفاده

- Apache و MySQL را از داشبورد روشن کنید، سپس `http://localhost:8080/` و `http://localhost:8080/phpmyadmin/` را باز کنید. پورت واقعی در خود برنامه نمایش داده می‌شود.
- Apache روی پورت ۸۰۸۰ (و HTTPS روی ۸۴۴۳) اجرا می‌شود، مگر اینکه سیستم شما اجازه پورت‌های زیر ۱۰۲۴ را بدهد (`sudo sysctl net.ipv4.ip_unprivileged_port_start=80`).
- پروژه‌های وب در `~/LinuxDevStackBox/www` هستند. تنظیمات، لاگ‌ها و پایگاه‌های داده در `~/.local/share/linuxdevstackbox` ذخیره می‌شوند.
- ویرایش `/etc/hosts` و اعتماد به گواهی HTTPS از طریق `pkexec` رمز عبور شما را می‌پرسد.
- نسخه‌های دیگر PHP توسط برنامه دانلود نمی‌شوند. با مدیر بسته توزیع خود نصب کنید (مثلاً `php8.4-cgi` از PPA سرژ ondřej) تا خودکار شناسایی شوند.

## ساخت از روی سورس

</div>

```bash
bash scripts/install-deps.sh build   # وابستگی‌های بیلد Tauri + پکیج‌های اجرا
npm ci
bash scripts/build-appimage.sh       # AppImage: src-tauri/target/release/bundle/appimage/
BUNDLES=appimage,deb,rpm node scripts/build-release.mjs   # همه بسته‌ها
```

<div dir="rtl">

برای توسعه از `npm run tauri:dev` استفاده کنید. به Rust، Node.js نسخه ۱۸ به بالا، webkit2gtk-4.1، libayatana-appindicator و librsvg2 نیاز دارید.

## ریلیزها

ریلیزها با GitHub Actions ساخته می‌شوند. یک تگ مثل `v0.2.0` را push کنید یا workflow به نام **Release packages** را دستی اجرا کنید؛ فایل‌های AppImage، `.deb`، `.rpm`، بسته Arch و `SHA256SUMS.txt` به ریلیز اضافه می‌شوند. هر نسخه ریلیز و تگ جداگانه دارد و نسخه‌های قبلی در [Releases](https://github.com/mamsm-dev/LinuxDevStackBox/releases) می‌مانند؛ اجرای دوباره‌ی یک تگ فقط فایل‌های همان ریلیز را جایگزین می‌کند.

## سایت

صفحه معرفی محصول روی شاخه `gh-pages` است (HTML/CSS/JS ساده، فارسی و انگلیسی، ریسپانسیو). برای فعال‌سازی: **Settings → Pages → Deploy from a branch → `gh-pages` / root**.

## مشارکت

راهنما: [CONTRIBUTING.md](CONTRIBUTING.md). گزارش مشکلات امنیتی: [SECURITY.md](SECURITY.md). حریم خصوصی: [PRIVACY.md](PRIVACY.md). تغییرات: [CHANGELOG.md](CHANGELOG.md).

## مجوز

MIT. حق نشر (c) 2026 پروژه DevStackBox (نسخه اصلی) و mamsm-dev (پورت لینوکس). متن کامل در [LICENSE](LICENSE).

</div>
