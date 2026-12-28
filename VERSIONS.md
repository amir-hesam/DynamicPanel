# Pinned Versions (`VERSIONS.md`)

تمام نسخه‌های هسته‌ها، زبان‌ها و ابزارهای کلیدی پروژه در این فایل ثبت و pin می‌شوند.

| Component | Version / Tag | License | Notes |
| --- | --- | --- | --- |
| Backend / Panel / Agent / CLI | Rust `1.101.0` (`stable`) | MIT / Apache-2.0 | تغییر از Go به Rust بنا بر درخواست مالک پروژه (پروژه اوپن‌سورس خواهد شد) |
| Frontend | React + TypeScript + Vite (Node 24.18.0) | MIT | Embed داخل باینری `panel` |
| Mobile / Desktop App | Flutter (SDK TBD) | BSD-3-Clause | Android & Windows (فاز ۵)، سپس macOS/Linux/iOS (فاز ۷) |
| Xray-core | `v26.12.22` | MPL-2.0 | گزینه‌های هسته روی `localhost` (gRPC HandlerService & StatsService) |
| mihomo (MetaCubeX) | `v1.19.36` | GPL-3.0 | مرجع Sudoku v1 & v2 (tsudoku)؛ اجرای مجزا در اپ و/یا سرویس مستقل |
| SUDOKU-ASCII/sudoku | `a7cb5ec` (bundled in mihomo `v1.19.36`) | GPL-3.0 | مرجع Sudoku v1؛ در `mihomo v1.19.36` هر دو نسخه v1 و v2 (`tsudoku`) موجودند |
| Go (for `sudoku-node` / `gomobile` cores) | `go1.26.8` | BSD-3-Clause | برای ساخت `sudoku-node` در صورت نیاز به wrapper روی پکیج‌های Go |
| WireGuard | Kernel (`nftables` + netlink / wgctrl equivalent) | GPL-2.0 / MIT | حالت اصلی کرنل + گزینه دوم Xray WireGuard inbound |
