# راهنمای جامع پیاده‌سازی تایید خودکار پرداخت با ارز دیجیتال TON (Toncoin)

این مستند یک الگوی استاندارد، تست‌شده و مستقل از فریم‌ورک برای **ساخت فاکتور، تولید Memo اختصاصی و تایید آنی و خودکار تراکنش‌های شبکه TON** است که می‌توانید از آن در ربات‌های تلگرام، وب‌اپلیکیشن‌ها و سیستم‌های فروشگاهی (PHP، Node.js، Python و...) استفاده کنید.

---

## ۱. معماری و چرخه کار (Payment Lifecycle)

```text
[1] کاربر مبلغ را انتخاب می‌کند
       ↓
[2] سرور یک Memo یکتا (فقط عدد/حروف) می‌سازد + فاکتور را با وضعیت pending ذخیره می‌کند (انقضا: ۳۰ دقیقه)
       ↓
[3] نمایش آدرس ولت + مبلغ دقیق TON + Memo + لینک مستقیم Tonkeeper / QR Code
       ↓
[4] کاربر تراکنش را ارسال می‌کند
       ↓
[5] تایید خودکار (کرون‌جاب هر ۱ دقیقه + دکمه «بررسی پرداخت» توسط کاربر)
       ├─ Engine 1: استعلام از TonCenter
       └─ Engine 2 (Fallback): استعلام از TonAPI.io
       ↓
[6] تطبیق Memo + مبلغ + زمان تراکنش + قفل ضدتکرار (tx_hash) → شارژ حساب / تحویل محصول
```

---

## ۲. قوانین مهم برای Memo، مبلغ و لینک پرداخت

### الف) قانون ساخت Memo (کامنت تراکنش)
- **فقط از اعداد (یا حروف انگلیسی و اعداد) استفاده کنید.**
- از کاراکترهایی مثل `_`، `-`، فاصله یا نمادهای خاص **استفاده نکنید** (بسیاری از کیف‌پول‌ها و صرافی‌ها روی کاراکترهای خاص یا طول زیاد کامنت محدودیت یا تغییر فرمت دارند).
- بهترین حالت: یک **عدد تصادفی ۶ تا ۸ رقمی یکتا** (`random_int(100000, 999999)`).
- قبل از ذخیره، یکتا بودن `memo` در جدول پرداخت‌ها را بررسی کنید.
- هنگام مقایسه کامنت دریافتی از بلاک‌چین، حتماً اعداد فارسی/عربی (`۰-۹`, `٠-٩`) را به انگلیسی تبدیل و `trim()` کنید.

### ب) تبدیل واحد TON به NanoTON
در بلاک‌چین TON کوچک‌ترین واحد `NanoTON` است:
$$1 \text{ TON} = 10^9 \text{ NanoTON} = 1,000,000,000 \text{ NanoTON}$$
- برای جلوگیری از خطای اعشار در PHP از `bcmul` / `bcdiv` (یا `round($ton * 1e9)`) استفاده کنید.

### ج) ساخت لینک پرداخت مستقیم (Tonkeeper & Deep Link)
```text
# لینک استاندارد همه کیف‌پول‌های TON:
ton://transfer/<WALLET_ADDRESS>?amount=<NANO_TON>&text=<MEMO>

# لینک مستقیم Tonkeeper (مناسب مینی‌اپ و موبایل):
https://app.tonkeeper.com/transfer/<WALLET_ADDRESS>?amount=<NANO_TON>&text=<MEMO>
```
> نکته: حتماً `<MEMO>` را `urlencode` کنید و آدرس ولت را با Regex اعتبارسنجی کنید (`(EQ|UQ)[A-Za-z0-9_-]{46}` یا `0:[a-fA-F0-9]{64}`).

---

## ۳. ساختار جدول دیتابیس پیشنهادی

```sql
CREATE TABLE crypto_payments (
    id INTEGER PRIMARY KEY AUTOINCREMENT, -- در MySQL: BIGINT AUTO_INCREMENT PRIMARY KEY
    user_id BIGINT NOT NULL,
    amount_ton VARCHAR(32) NOT NULL,
    amount_fiat BIGINT NOT NULL,        -- مبلغ به تومان / دلار
    memo VARCHAR(64) NOT NULL UNIQUE,   -- کد یکتای فاکتور
    wallet_address VARCHAR(128) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'pending', -- pending | confirmed | expired
    tx_hash VARCHAR(128) NULL UNIQUE,   -- جلوگیری قطعی از ثبت مجدد یک تراکنش
    created_at INT NOT NULL,
    expires_at INT NOT NULL,
    confirmed_at INT NULL
);
```

---

## ۴. معماری دو موتوره (Dual-Engine Blockchain Query)

برای اینکه سیستم در صورت قطعی یا محدودیت سرعت (Rate Limit) یک سرویس از کار نیفتد، همیشه از دو سرویس‌دهنده پشت‌سرهم استفاده کنید:

### موتور اول: `TonCenter` (پیشنهادی اصلی)
- **Endpoint لیست تراکنش‌ها:**
  ```http
  GET https://toncenter.com/api/v2/getTransactions?address=<WALLET>&limit=35
  ```
- **هدر احراز هویت (اختیاری):**
  ```http
  X-API-Key: <TONCENTER_API_KEY>
  ```
  *(نکته مهم: اگر کلید خطای `API key` داد، یک بار بدون هدر `X-API-Key` روی حالت عمومی درخواست بزنید.)*
- **محل داده‌ها در JSON خروجی (`result[]`):**
  - زمان تراکنش (Unix): `tx.utime`
  - مبلغ واریزی (NanoTON): `tx.in_msg.value`
  - کامنت (Memo): `tx.in_msg.message` یا اگر خالی بود `base64_decode(tx.in_msg.msg_data.text)`
  - هش تراکنش: `tx.transaction_id.hash`
  - آدرس فرستنده: `tx.in_msg.source`

### موتور دوم: `TonAPI.io` (پشتیبان خودکار / Fallback)
- **Endpoint لیست تراکنش‌ها:**
  ```http
  GET https://tonapi.io/v2/blockchain/accounts/<WALLET>/transactions?limit=35
  ```
- **هدر احراز هویت (اختیاری):**
  ```http
  Authorization: Bearer <TONAPI_TOKEN>
  ```
- **محل داده‌ها در JSON خروجی (`transactions[]`):**
  - زمان تراکنش (Unix): `tx.utime`
  - مبلغ واریزی (NanoTON): `tx.in_msg.value`
  - کامنت (Memo): `tx.in_msg.decoded_body.text` یا `tx.in_msg.message`
  - هش تراکنش: `tx.hash`
  - آدرس فرستنده: `tx.in_msg.source.address`

---

## ۵. قوانین امنیتی و ضدتقلب هنگام تایید تراکنش

برای تایید خودکار یک فاکتور، **هر ۵ شرط زیر** باید همزمان برقرار باشند:

1. **فیلتر زمانی (`utime`):**
   - `tx.utime >= (invoice.created_at - 90)` (با ۹۰ ثانیه تلرانس اختلاف ساعت، تراکنش‌های قدیمی‌تر نادیده گرفته شوند).
2. **وجود پیام ورودی (`in_msg`):**
   - فقط تراکنش‌های ورودی (`in_msg` غیرخالی و `value > 0`) بررسی شوند.
3. **تطبیق دقیق Memo:**
   - مقایسه غیرحساس به حروف بزرگ/کوچک و پس از نرمال‌سازی ارقام فارسی/عربی (`strcasecmp` یا مقایسه کامل).
4. **بررسی حداقل مبلغ دریافتی:**
   - `received_ton >= (expected_ton * 0.97)` (در نظر گرفتن ۲ تا ۳ درصد تلرانس کارمزد/تبدیل، یا مقایسه دقیق `>= expected_ton` در صورت نیاز).
5. **قفل اتمیک و ضدتکرار (Atomic Double-Spend Guard):**
   - ستون `tx_hash` در دیتابیس باید `UNIQUE` باشد.
   - هنگام تایید، کوئری UPDATE را شرطی بنویسید و تعداد ردیف تغییریافته (`rowCount`) را چک کنید:
     ```sql
     UPDATE crypto_payments
     SET status = 'confirmed', tx_hash = ?, confirmed_at = ?
     WHERE id = ? AND status = 'pending';
     ```
   - فقط اگر `rowCount === 1` بود موجودی کاربر را افزایش دهید؛ این کار جلوی شارژ دوگانه در اجرای همزمان کرون و کلیک کاربر را می‌گیرد.

---

## ۶. دریافت نرخ لحظه‌ای TON (Price Feed)

- **منبع اول (TonAPI):**
  ```http
  GET https://tonapi.io/v2/rates?tokens=ton&currencies=usd
  ```
  مسیر مقدار: `data.rates.TON.prices.USD`
- **منبع دوم (CoinGecko Fallback):**
  ```http
  GET https://api.coingecko.com/api/v3/simple/price?ids=the-open-network&vs_currencies=usd
  ```
  مسیر مقدار: `data['the-open-network'].usd`

---

## ۷. نمونه پیاده‌سازی آماده

### الف) کلاس آماده در PHP
فایل آماده [TonAPI.php](../TonAPI.php) در همین مخزن شامل تمامی متدهای زیر است و بدون هیچ کتابخانه خارجی کار می‌کند:
- `TonAPI::generateMemo()` — تولید Memo عددی ۶ رقمی بدون علائم خاص
- `TonAPI::cleanWalletAddress($addr)` — استخراج و تمیزسازی آدرس ولت
- `TonAPI::toNano($ton)` / `TonAPI::fromNano($nano)` — تبدیل دقیق واحد
- `$ton->testWallet($wallet)` — تست اتصال و دریافت موجودی ولت
- `$ton->verifyPayment($wallet, $memo, $expectedTon, $createdAt)` — بررسی دو موتوره تراکنش‌ها

نمونه استفاده در کرون‌جاب (هر ۱ دقیقه):
```php
$pending = $db->getPendingCryptoPayments();
foreach ($pending as $inv) {
    $res = $ton->verifyPayment(
        $inv['wallet_address'],
        $inv['memo'],
        (float)$inv['amount_ton'],
        (int)$inv['created_at']
    );

    if (!empty($res['found']) && !empty($res['tx_hash'])) {
        // آپدیت اتمیک: فقط در صورت pending بودن تایید و شارژ شود
        $updated = $db->confirmCryptoPayment((int)$inv['id'], $res['tx_hash']);
        if ($updated) {
            $db->creditUser($inv['user_id'], (int)$inv['amount_fiat']);
        }
    }
}
```

### ب) نمونه تابع در Node.js / TypeScript
```ts
export function normalizeDigits(str: string): string {
  const fa = '۰۱۲۳۴۵۶۷۸۹';
  const ar = '٠١٢٣٤٥٦٧٨٩';
  return str
    .replace(/[۰-۹]/g, (d) => String(fa.indexOf(d)))
    .replace(/[٠-٩]/g, (d) => String(ar.indexOf(d)))
    .trim();
}

export function generateNumericMemo(): string {
  return String(Math.floor(100000 + Math.random() * 900000));
}

export async function verifyTonPayment({
  wallet,
  expectedMemo,
  expectedTon,
  minTimestamp = 0,
  tonCenterKey,
  tonApiKey,
}: {
  wallet: string;
  expectedMemo: string;
  expectedTon: number;
  minTimestamp?: number;
  tonCenterKey?: string;
  tonApiKey?: string;
}) {
  const memoNorm = normalizeDigits(expectedMemo);

  // 1) TonCenter
  try {
    const headers: Record<string, string> = {};
    if (tonCenterKey) headers['X-API-Key'] = tonCenterKey;
    const r = await fetch(
      `https://toncenter.com/api/v2/getTransactions?address=${encodeURIComponent(wallet)}&limit=35`,
      { headers }
    );
    const json = await r.json();
    if (json?.ok && Array.isArray(json.result)) {
      for (const tx of json.result) {
        const utime = Number(tx.utime || 0);
        if (minTimestamp > 0 && utime < minTimestamp - 90) continue;
        const inMsg = tx.in_msg;
        if (!inMsg) continue;
        const receivedTon = Number(inMsg.value || 0) / 1e9;
        let comment = inMsg.message || '';
        if (!comment && inMsg.msg_data?.text) {
          try {
            comment = Buffer.from(inMsg.msg_data.text, 'base64').toString('utf8');
          } catch {}
        }
        if (normalizeDigits(comment).toLowerCase() === memoNorm.toLowerCase() && receivedTon >= expectedTon * 0.97) {
          return { found: true, provider: 'toncenter', txHash: tx.transaction_id?.hash, receivedTon };
        }
      }
    }
  } catch {}

  // 2) TonAPI.io Fallback
  try {
    const headers: Record<string, string> = {};
    if (tonApiKey) headers['Authorization'] = `Bearer ${tonApiKey}`;
    const r = await fetch(
      `https://tonapi.io/v2/blockchain/accounts/${encodeURIComponent(wallet)}/transactions?limit=35`,
      { headers }
    );
    const json = await r.json();
    if (Array.isArray(json?.transactions)) {
      for (const tx of json.transactions) {
        const utime = Number(tx.utime || 0);
        if (minTimestamp > 0 && utime < minTimestamp - 90) continue;
        const inMsg = tx.in_msg;
        if (!inMsg) continue;
        const receivedTon = Number(inMsg.value || 0) / 1e9;
        const comment = inMsg.decoded_body?.text || inMsg.message || '';
        if (normalizeDigits(comment).toLowerCase() === memoNorm.toLowerCase() && receivedTon >= expectedTon * 0.97) {
          return { found: true, provider: 'tonapi', txHash: tx.hash, receivedTon };
        }
      }
    }
  } catch {}

  return { found: false };
}
```

### ج) نمونه تابع در Python
```python
import random, re, base64, requests

def normalize_digits(s: str) -> str:
    trans = str.maketrans("۰۱۲۳۴۵۶۷۸۹٠١٢٣٤٥٦٧٨٩", "01234567890123456789")
    return s.translate(trans).strip()

def generate_memo() -> str:
    return str(random.randint(100000, 999999))

def verify_ton_payment(wallet: str, expected_memo: str, expected_ton: float, min_ts: int = 0, toncenter_key: str = "", tonapi_key: str = "") -> dict:
    memo_norm = normalize_digits(expected_memo).lower()

    # 1) TonCenter
    try:
        headers = {"X-API-Key": toncenter_key} if toncenter_key else {}
        r = requests.get(f"https://toncenter.com/api/v2/getTransactions", params={"address": wallet, "limit": 35}, headers=headers, timeout=12)
        data = r.json()
        if data.get("ok"):
            for tx in data.get("result", []):
                utime = int(tx.get("utime", 0))
                if min_ts > 0 and utime < (min_ts - 90):
                    continue
                in_msg = tx.get("in_msg") or {}
                received_ton = int(in_msg.get("value", 0)) / 1e9
                comment = in_msg.get("message") or ""
                if not comment and in_msg.get("msg_data", {}).get("text"):
                    try:
                        comment = base64.b64decode(in_msg["msg_data"]["text"]).decode("utf-8", errors="ignore")
                    except Exception:
                        pass
                if normalize_digits(comment).lower() == memo_norm and received_ton >= expected_ton * 0.97:
                    return {"found": True, "provider": "toncenter", "tx_hash": tx.get("transaction_id", {}).get("hash"), "received_ton": received_ton}
    except Exception:
        pass

    # 2) TonAPI.io Fallback
    try:
        headers = {"Authorization": f"Bearer {tonapi_key}"} if tonapi_key else {}
        r = requests.get(f"https://tonapi.io/v2/blockchain/accounts/{wallet}/transactions", params={"limit": 35}, headers=headers, timeout=12)
        for tx in r.json().get("transactions", []):
            utime = int(tx.get("utime", 0))
            if min_ts > 0 and utime < (min_ts - 90):
                continue
            in_msg = tx.get("in_msg") or {}
            received_ton = int(in_msg.get("value", 0)) / 1e9
            comment = (in_msg.get("decoded_body") or {}).get("text") or in_msg.get("message") or ""
            if normalize_digits(comment).toLowerCase() == memo_norm and received_ton >= expected_ton * 0.97:
                return {"found": True, "provider": "tonapi", "tx_hash": tx.get("hash"), "received_ton": received_ton}
    except Exception:
        pass

    return {"found": False}
```

---

## ۸. چک‌لیست عیب‌یابی سریع (Troubleshooting)
- **تراکنش در بلاک‌چین هست ولی تایید نمی‌شود:** بررسی کنید Memo در کامنت تراکنش دقیقاً ثبت شده باشد، زمان سرور (Timezone / NTP) درست باشد و مبلغ ارسالی حداقل ۹۷٪ مبلغ فاکتور باشد.
- **خطای `API key` در TonCenter:** کلید TonCenter را با کلید TonAPI اشتباه وارد نکرده باشید؛ کلیدهای TonCenter معمولاً ۶۴ کاراکتر هگز هستند.
- **تایید تکراری در کرون و دکمه بررسی دستی:** حتماً روی ستون `tx_hash` محدودیت `UNIQUE` بگذارید و `UPDATE` را مشروط به `status = 'pending'` انجام دهید.
