export type Lang = 'fa' | 'en';

export function formatDualDate(iso: string, lang: Lang): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  if (lang === 'fa') {
    return new Intl.DateTimeFormat('fa-IR-u-ca-persian', {
      dateStyle: 'medium',
      timeStyle: 'short',
    }).format(d);
  }
  return new Intl.DateTimeFormat('en-US', {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(d);
}

export const dict = {
  fa: {
    title: 'داینامیک‌پنل',
    setupStep1: 'مرحله ۱: انتخاب گواهی TLS',
    setupStep2: 'مرحله ۲: پیکربندی نهایی (HTTPS)',
    certDomain: 'دامنه (Let\'s Encrypt)',
    certIpShortlived: 'فقط IP (Let\'s Encrypt کوتاه‌مدت ۶ روزه)',
    certSelfSigned: 'گواهی Self-Signed',
    domainOrIp: 'دامنه یا IP سرور',
    issueCert: 'صدور گواهی و انتقال به HTTPS',
    acmeFallbackHint: 'در صورت خطای ACME می‌توانید گواهی Self-Signed بسازید.',
    pinLabel: 'PIN هشت‌رقمی ترمینال',
    dbType: 'نوع دیتابیس',
    dbUrl: 'رشته اتصال دیتابیس',
    testDb: 'تست اتصال دیتابیس',
    dbOk: 'اتصال دیتابیس برقرار است.',
    adminUser: 'نام کاربری مدیر',
    adminPass: 'رمز عبور مدیر',
    enableTotp: 'فعال‌سازی TOTP (تأیید دومرحله‌ای)',
    timezone: 'منطقه زمانی',
    currency: 'ارز کیف پول',
    irrRate: 'نرخ دستی تومان (به دلار)',
    tonWallet: 'آدرس ولت TON (اختیاری)',
    tonTestnet: 'حالت Testnet',
    cores: 'هسته‌های فعال',
    completeSetup: 'تکمیل راه‌اندازی',
    setupDone: 'راه‌اندازی کامل شد! مسیر مخفی پنل:',
    goLogin: 'ورود به پنل',
    loginTitle: 'ورود مدیر کل',
    totpCode: 'کد ۶ رقمی TOTP (در صورت فعال بودن)',
    loginBtn: 'ورود',
    logout: 'خروج',
    dashboardTitle: 'داشبورد مدیریت',
    serverTime: 'زمان سرور',
    langSwitch: 'English',
  },
  en: {
    title: 'DynamicPanel',
    setupStep1: 'Step 1: TLS Certificate Setup',
    setupStep2: 'Step 2: Final Configuration (HTTPS)',
    certDomain: 'Domain (Let\'s Encrypt)',
    certIpShortlived: 'IP Only (Let\'s Encrypt shortlived ~6d)',
    certSelfSigned: 'Self-Signed Certificate',
    domainOrIp: 'Server Domain or IP',
    issueCert: 'Issue Certificate & Switch to HTTPS',
    acmeFallbackHint: 'If ACME fails, you can fall back to Self-Signed.',
    pinLabel: '8-digit Terminal PIN',
    dbType: 'Database Type',
    dbUrl: 'Database Connection URL',
    testDb: 'Test Connection',
    dbOk: 'Database connection succeeded.',
    adminUser: 'Admin Username',
    adminPass: 'Admin Password',
    enableTotp: 'Enable TOTP (2FA)',
    timezone: 'Timezone',
    currency: 'Wallet Currency',
    irrRate: 'Manual IRR Rate (per USD)',
    tonWallet: 'TON Wallet Address (optional)',
    tonTestnet: 'Testnet Mode',
    cores: 'Enabled Cores',
    completeSetup: 'Complete Setup',
    setupDone: 'Setup completed! Secret panel URL:',
    goLogin: 'Go to Login',
    loginTitle: 'Admin Sign In',
    totpCode: '6-digit TOTP Code (if enabled)',
    loginBtn: 'Sign In',
    logout: 'Sign Out',
    dashboardTitle: 'Admin Dashboard',
    serverTime: 'Server Time',
    langSwitch: 'فارسی',
  },
} as const;
