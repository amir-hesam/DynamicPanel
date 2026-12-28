# گزارش فنی فاز ۰ (Phase 0 Technical Report)

تاریخ: 2026-12-28

## ۱. نتایج آزمایش‌های اجرایی Sudoku نسخه ۱ و ۲ (`SD-05`)

تست‌های اجرایی در [v1_v2_live_test.go](file:///d:/DynamicPanel/experiments/phase0/sudoku-node-poc/v1_v2_live_test.go) با استفاده از کد واقعی `MetaCubeX/mihomo` نسخه `v1.19.36` و Go `1.26.8` نوشته و اجرا شدند:

```text
=== RUN   TestSudokuV1LiveAddRemoveAndTraffic
--- PASS: TestSudokuV1LiveAddRemoveAndTraffic (0.06s)
=== RUN   TestSudokuV2LiveAddRemoveAndTraffic
--- PASS: TestSudokuV2LiveAddRemoveAndTraffic (0.02s)
PASS
ok  	github.com/dynamicpanel/sudoku-node-poc	2.757s
```

### یافته‌های کلیدی از سورس `mihomo v1.19.36`:
1. **Sudoku v1 (`transport/sudoku`):**
   - هر کاربر می‌تواند یک `split private key` مجزا (`sudokucrypto.SplitPrivateKey`) از کلید master سرور داشته باشد.
   - پس از `ServerHandshake`، شناسه یکتای کاربر در `meta.UserHash` (`sha256(keyBytes)[:8]`) برگردانده می‌شود.
   - جدول کلاینت باید با `sudoku.ClientAEADSeed(userKey)` ساخته شود و پس از `ClientHandshake` پیام `KIPTypeOpenTCP` ارسال گردد.
   - **نتیجه:** با یک wrapper سبک در `sudoku-node`، افزودن/حذف زنده کاربر بدون ری‌استارت، قطع فوری اتصال‌های باز کاربر حذف‌شده و شمارش دقیق بایت‌های `tx`/`rx` برای هر کاربر به‌طور کامل عملی و تست‌شده است.
2. **Sudoku v2 / `tsudoku` (`transport/sudoku/tsudoku`):**
   - `tsudoku.Server` در حالت پیش‌فرض متد `AddUser`/`RemoveUser` ندارد (`users` هنگام `NewServer` ساخته می‌شود).
   - **نتیجه:** با نگهداری `atomic.Pointer[tsudoku.Server]` روی یک `net.Listener` ثابت و ردیابی اتصال‌های باز هر کاربر، افزودن و حذف زنده کاربر بدون ری‌استارت لیسنر و بدون قطع سایر کاربران، قطع فوری اتصال کاربر حذف‌شده (و رد اتصال جدید 0-RTT هنگام `Read`) و شمارش دقیق ترافیک هر کاربر با موفقیت اثبات شد.
   - **نکته تولید:** در نسخه نهایی `sudoku-node`، برای حفظ `replayCache` (`seen`) هنگام تغییر لیست کاربران، یک wrapper مستقیم روی `tsudoku/session` با `sync.RWMutex` اضافه می‌کنیم.

---

## ۲. وضعیت بررسی دو هسته در Android (`APP-04`)

- با توجه به تداخل دو کتابخانه `gomobile` در یک پروسه Android، معماری اپ بر پایه اجرای دو پروسه مجزا (`xray-core` و `mihomo`) همراه `tun2socks` طراحی شده است.
- **وضعیت اجرا در این محیط:** Flutter و Android SDK روی سیستم فعلی نصب نیستند؛ بنابراین ساخت و تست APK واقعی روی شبیه‌ساز/دستگاه Android در زمان آماده‌سازی محیط Flutter (پیش از فاز ۵ یا با نصب SDK) اجرا خواهد شد.

---

## ۳. وضعیت خواندن بک‌آپ‌های نمونه (`3x-ui` و `PasarGuard`)

- مطابق بخش ۱۶ SRS، فایل‌های بک‌آپ نمونه و بدون اطلاعات حساس باید توسط مالک پروژه ارائه شوند. در دایرکتوری فعلی هنوز فایل بک‌آپی قرار داده نشده است.

---

## ۴. آمادگی برای فاز ۱ (پشته Rust)

- فایل‌های پایه مخزن ایجاد شدند: [VERSIONS.md](file:///d:/DynamicPanel/VERSIONS.md)، [0001-rust-backend-and-licensing.md](file:///d:/DynamicPanel/docs/adr/0001-rust-backend-and-licensing.md)، [0002-multi-core-and-sudoku-isolation.md](file:///d:/DynamicPanel/docs/adr/0002-multi-core-and-sudoku-isolation.md).
- **نیازمندی محیطی برای فاز ۱:** روی سیستم فعلی هنوز `rustc`/`cargo` نصب نیست و سرویس Docker Desktop نیز در حال اجرا نیست. برای ساخت و تست کدهای Rust در فاز ۱، نصب `rustup` (یا روشن کردن Docker Desktop) لازم است.
