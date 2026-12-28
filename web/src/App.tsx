import React, { useEffect, useState } from 'react';
import { AdminDashboard } from './AdminDashboard';
import { dict, Lang } from './i18n';
import { ResellerPortal } from './ResellerPortal';

interface SetupStatus {
  setup_completed: boolean;
  tls_ready: boolean;
  is_https: boolean;
  listen_ip: string;
  port: number;
  default_db_url: string;
  fingerprint_sha256?: string;
}

export function App() {
  const [lang, setLang] = useState<Lang>('fa');
  const t = dict[lang];
  const [status, setStatus] = useState<SetupStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Step 1
  const [certMode, setCertMode] = useState<'acme_domain' | 'acme_ip_shortlived' | 'self_signed'>('self_signed');
  const [subject, setSubject] = useState('');
  const [acmeFailed, setAcmeFailed] = useState(false);

  // Step 2
  const [pin, setPin] = useState('');
  const [dbKind, setDbKind] = useState<'sqlite' | 'postgres' | 'mysql'>('sqlite');
  const [dbUrl, setDbUrl] = useState('');
  const [dbTested, setDbTested] = useState(false);
  const [username, setUsername] = useState('admin');
  const [password, setPassword] = useState('');
  const [enableTotp, setEnableTotp] = useState(false);
  const [totpInfo, setTotpInfo] = useState<{ secret: string; uri: string } | null>(null);
  const [timezone, setTimezone] = useState('Asia/Tehran');
  const [currency, setCurrency] = useState<'TON' | 'USD' | 'IRR'>('TON');
  const [irrRate, setIrrRate] = useState('0');
  const [tonWallet, setTonWallet] = useState('');
  const [tonTestnet, setTonTestnet] = useState(false);
  const [cores, setCores] = useState<string[]>(['xray', 'wireguard', 'sudoku_v1', 'sudoku_v2']);
  const [panelUrl, setPanelUrl] = useState<string | null>(null);

  // Login / Dashboard
  const [loginUser, setLoginUser] = useState('');
  const [loginPass, setLoginPass] = useState('');
  const [loginTotp, setLoginTotp] = useState('');
  const [me, setMe] = useState<{ username: string; csrf_token: string; server_time: string } | null>(null);

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = lang === 'fa' ? 'rtl' : 'ltr';
  }, [lang]);

  useEffect(() => {
    const path = window.location.pathname;
    if (path.startsWith('/setup/')) {
      const token = path.split('/')[2] || '';
      fetch(`/api/v1/setup/status?token=${encodeURIComponent(token)}`)
        .then(async (r) => {
          const data = await r.json();
          if (!r.ok) throw new Error(data?.error?.message || 'Setup error');
          setStatus(data);
          setSubject(data.listen_ip || '');
          setDbUrl(data.default_db_url || '');
        })
        .catch((e) => setError(e.message));
    } else {
      fetch('/api/v1/auth/me')
        .then(async (r) => {
          if (r.ok) {
            setMe(await r.json());
          }
        })
        .catch(() => {});
    }
  }, []);

  const path = window.location.pathname;
  const setupToken = path.startsWith('/setup/') ? path.split('/')[2] || '' : '';
  const isResellerRoute = path.startsWith('/r/');
  const resellerSlug = isResellerRoute ? path.split('/')[2] || '' : '';

  async function handleIssueCert(e: React.FormEvent, overrideMode?: 'self_signed') {
    e.preventDefault();
    setError(null);
    setAcmeFailed(false);
    const mode = overrideMode || certMode;
    const r = await fetch('/api/v1/setup/tls', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ token: setupToken, mode, subject }),
    });
    const data = await r.json();
    if (!r.ok) {
      setError(data?.error?.message || 'TLS issuance failed');
      if (mode !== 'self_signed') setAcmeFailed(true);
      return;
    }
    if (data.https_url) {
      window.location.href = data.https_url;
    }
  }

  async function handleTestDb() {
    setError(null);
    setDbTested(false);
    const r = await fetch('/api/v1/setup/test-db', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ token: setupToken, pin, db_kind: dbKind, db_url: dbUrl }),
    });
    const data = await r.json();
    if (!r.ok) {
      setError(data?.error?.message || 'DB connection failed');
      return;
    }
    setDbTested(true);
  }

  async function handleCompleteSetup(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    const r = await fetch('/api/v1/setup/complete', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        token: setupToken,
        pin,
        db_kind: dbKind,
        db_url: dbUrl,
        admin_username: username,
        admin_password: password,
        enable_totp: enableTotp,
        language: lang,
        timezone,
        wallet_currency: currency,
        irr_rate: Number(irrRate) || 0,
        ton_wallet: tonWallet || null,
        ton_testnet: tonTestnet,
        enabled_cores: cores,
      }),
    });
    const data = await r.json();
    if (!r.ok) {
      setError(data?.error?.message || 'Setup failed');
      return;
    }
    if (data.totp_secret && data.totp_uri) {
      setTotpInfo({ secret: data.totp_secret, uri: data.totp_uri });
    }
    setPanelUrl(data.panel_url);
  }

  async function handleLogin(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    const r = await fetch('/api/v1/auth/login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ username: loginUser, password: loginPass, totp_code: loginTotp || null }),
    });
    const data = await r.json();
    if (!r.ok) {
      setError(data?.error?.message || 'Login failed');
      return;
    }
    setMe(data);
  }

  async function handleLogout() {
    if (!me) return;
    await fetch('/api/v1/auth/logout', {
      method: 'POST',
      headers: { 'X-CSRF-Token': me.csrf_token },
    });
    setMe(null);
  }

  function toggleCore(c: string) {
    setCores((prev) => (prev.includes(c) ? prev.filter((x) => x !== c) : [...prev, c]));
  }

  if (me && !path.startsWith('/setup/') && !isResellerRoute) {
    return (
      <AdminDashboard
        lang={lang}
        onToggleLang={() => setLang(lang === 'fa' ? 'en' : 'fa')}
        me={me}
        onLogout={handleLogout}
      />
    );
  }

  return (
    <div className="auth-wrap">
      <div className="auth-card">
        <div className="row" style={{ justifyContent: 'space-between' }}>
          <div className="logo" style={{ padding: 0 }}>▮▯▮ {lang === 'fa' ? 'هیدرا' : 'Hydra'}</div>
          <button type="button" onClick={() => setLang(lang === 'fa' ? 'en' : 'fa')}>
            {t.langSwitch}
          </button>
        </div>

        {error && <div className="alert-error">{error}</div>}

        {isResellerRoute ? (
          <ResellerPortal slug={resellerSlug} lang={lang} />
        ) : path.startsWith('/setup/') ? (
          panelUrl ? (
            <section className="card">
              <h2 style={{ marginTop: 0 }}>{t.setupDone}</h2>
              <p className="mono">{panelUrl}</p>
              {totpInfo && (
                <div>
                  <p>TOTP Secret: <code>{totpInfo.secret}</code></p>
                  <p className="mono">{totpInfo.uri}</p>
                </div>
              )}
              <a className="pri" style={{ textAlign: 'center', padding: 12, borderRadius: 99, textDecoration: 'none' }} href={panelUrl}>{t.goLogin}</a>
            </section>
          ) : !status ? (
            <p>...</p>
          ) : !status.tls_ready || !status.is_https ? (
            <form onSubmit={(e) => handleIssueCert(e)} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <h2 style={{ marginTop: 0 }}>{t.setupStep1}</h2>
              <label className="sw"><span>{t.certDomain}</span><input type="checkbox" checked={certMode === 'acme_domain'} onChange={() => setCertMode('acme_domain')} /></label>
              <label className="sw"><span>{t.certIpShortlived}</span><input type="checkbox" checked={certMode === 'acme_ip_shortlived'} onChange={() => setCertMode('acme_ip_shortlived')} /></label>
              <label className="sw"><span>{t.certSelfSigned}</span><input type="checkbox" checked={certMode === 'self_signed'} onChange={() => setCertMode('self_signed')} /></label>
              <label>{t.domainOrIp}
                <input value={subject} onChange={(e) => setSubject(e.target.value)} required />
              </label>
              <button className="pri" type="submit">{t.issueCert}</button>
              {acmeFailed && (
                <div>
                  <p>{t.acmeFallbackHint}</p>
                  <button type="button" onClick={(e) => handleIssueCert(e, 'self_signed')}>
                    {t.certSelfSigned}
                  </button>
                </div>
              )}
            </form>
          ) : (
            <form onSubmit={handleCompleteSetup} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <h2 style={{ marginTop: 0 }}>{t.setupStep2}</h2>
              {status.fingerprint_sha256 && <p className="mono">TLS SHA-256: {status.fingerprint_sha256}</p>}
              <label>{t.pinLabel}<input value={pin} onChange={(e) => setPin(e.target.value)} maxLength={8} required /></label>
              <label>{t.dbType}
                <select value={dbKind} onChange={(e) => setDbKind(e.target.value as 'sqlite' | 'postgres' | 'mysql')}>
                  <option value="sqlite">SQLite</option>
                  <option value="postgres">PostgreSQL</option>
                  <option value="mysql">MariaDB / MySQL</option>
                </select>
              </label>
              <label>{t.dbUrl}<input value={dbUrl} onChange={(e) => setDbUrl(e.target.value)} required /></label>
              <button type="button" onClick={handleTestDb}>{t.testDb}</button>
              {dbTested && <div className="alert-ok">{t.dbOk}</div>}
              <label>{t.adminUser}<input value={username} onChange={(e) => setUsername(e.target.value)} required /></label>
              <label>{t.adminPass}<input type="password" value={password} onChange={(e) => setPassword(e.target.value)} minLength={8} required /></label>
              <label className="sw"><span>{t.enableTotp}</span><input type="checkbox" checked={enableTotp} onChange={(e) => setEnableTotp(e.target.checked)} /></label>
              <label>{t.timezone}<input value={timezone} onChange={(e) => setTimezone(e.target.value)} /></label>
              <label>{t.currency}
                <select value={currency} onChange={(e) => setCurrency(e.target.value as 'TON' | 'USD' | 'IRR')}>
                  <option value="TON">TON</option>
                  <option value="USD">USD</option>
                  <option value="IRR">تومان (IRR)</option>
                </select>
              </label>
              {currency === 'IRR' && <label>{t.irrRate}<input type="number" value={irrRate} onChange={(e) => setIrrRate(e.target.value)} /></label>}
              <label>{t.tonWallet}<input value={tonWallet} onChange={(e) => setTonWallet(e.target.value)} /></label>
              <label className="sw"><span>{t.tonTestnet}</span><input type="checkbox" checked={tonTestnet} onChange={(e) => setTonTestnet(e.target.checked)} /></label>
              <div className="row">
                {['xray', 'wireguard', 'sudoku_v1', 'sudoku_v2'].map((c) => (
                  <label key={c} className="row"><span>{c}</span><input type="checkbox" checked={cores.includes(c)} onChange={() => toggleCore(c)} /></label>
                ))}
              </div>
              <button className="pri" type="submit">{t.completeSetup}</button>
            </form>
          )
        ) : (
          <form onSubmit={handleLogin} style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <h2 style={{ margin: 0, textAlign: 'center' }}>{t.loginTitle}</h2>
            <label>{t.adminUser}<input value={loginUser} onChange={(e) => setLoginUser(e.target.value)} required /></label>
            <label>{t.adminPass}<input type="password" value={loginPass} onChange={(e) => setLoginPass(e.target.value)} required /></label>
            <label>{t.totpCode}<input value={loginTotp} onChange={(e) => setLoginTotp(e.target.value)} /></label>
            <button className="pri" type="submit">{t.loginBtn}</button>
          </form>
        )}
      </div>
    </div>
  );
}
