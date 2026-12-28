import { useEffect, useState } from 'react';
import { formatDualDate, Lang } from './i18n';

interface Props {
  lang: Lang;
  onToggleLang: () => void;
  me: { username: string; csrf_token: string; server_time: string };
  onLogout: () => void;
}

type NavId =
  | 'home'
  | 'users'
  | 'resellers'
  | 'plans'
  | 'wallet'
  | 'profiles'
  | 'nodes'
  | 'tokens'
  | 'sub'
  | 'routing'
  | 'import'
  | 'settings';

const ICONS: Record<string, string> = {
  home: 'M3 11l9-8 9 8M5 10v10h14V10',
  user: 'M9 11a4 4 0 100-8 4 4 0 000 8M2 21a7 7 0 0114 0M17 11a3 3 0 100-6M18 15a5 5 0 014 5',
  shop: 'M4 8h16l-1 12H5zM9 8V6a3 3 0 016 0v2',
  tag: 'M3 12V3h9l9 9-9 9zM8 8h.1',
  wallet: 'M3 6h15v3h3v11H3zM16 14h2',
  star: 'M12 3l2 7 7 2-7 2-2 7-2-7-7-2 7-2z',
  cpu: 'M6 6h12v12H6zM9 9h6v6H9zM9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4',
  key: 'M8 19a4 4 0 100-8 4 4 0 000 8M11 12l9-9M16 7l3 3',
  gear: 'M4 7h10M18 7h2M4 17h2M10 17h10M14 4v6M6 14v6',
  route: 'M6 19a2 2 0 100-4 2 2 0 000 4M18 9a2 2 0 100-4 2 2 0 000 4M8 17h6a3 3 0 000-6h-4a3 3 0 010-6h6',
  up: 'M12 16V4M7 9l5-5 5 5M4 20h16',
  plus: 'M12 5v14M5 12h14',
  copy: 'M9 9h11v11H9zM5 15H4V4h11v1',
  trash: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5',
  ref: 'M20 8a8 8 0 00-14-2L4 8M4 3v5h5M4 16a8 8 0 0014 2l2-2M20 21v-5h-5',
  out: 'M10 4H4v16h6M14 8l4 4-4 4M8 12h10',
  menu: 'M4 6h16M4 12h16M4 18h16',
  pulse: 'M3 12h4l3-7 4 14 3-7h4',
};

function Ico({ name }: { name: string }) {
  return (
    <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
      <path d={ICONS[name] || ICONS.star} />
    </svg>
  );
}

function Sparkline({ colorVar, seed }: { colorVar: string; seed: number }) {
  const pts = [32, 45, 38, 60, 52, 74, 65, 82].map((v, i) => [i * (300 / 7), 44 - (((v + seed * 7) % 70) / 100) * 38]);
  const d = pts.reduce((acc, [x, y], i) => (i === 0 ? `M${x},${y}` : `${acc} L${x},${y}`), '');
  const gid = `sp-${colorVar}-${seed}`;
  return (
    <svg className="spark" viewBox="0 0 300 44" preserveAspectRatio="none" style={{ height: 44, color: `var(--${colorVar})` }}>
      <defs>
        <linearGradient id={gid} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="currentColor" stopOpacity=".4" />
          <stop offset="1" stopColor="currentColor" stopOpacity="0" />
        </linearGradient>
      </defs>
      <path d={`${d} L300,44 L0,44Z`} fill={`url(#${gid})`} />
      <path d={d} fill="none" stroke="currentColor" strokeWidth="2.2" vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

export function AdminDashboard({ lang, onToggleLang, me, onLogout }: Props) {
  const fa = lang === 'fa';
  const [cur, setCur] = useState<NavId>('home');
  const [menuOpen, setMenuOpen] = useState(false);
  const [toastMsg, setToastMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [search, setSearch] = useState('');

  // Data
  const [dash, setDash] = useState<any>(null);
  const [clients, setClients] = useState<any[]>([]);
  const [inbounds, setInbounds] = useState<any[]>([]);
  const [plans, setPlans] = useState<any[]>([]);

  // Modals
  const [addClientOpen, setAddClientOpen] = useState(false);
  const [cUser, setCUser] = useState('');
  const [cPass, setCPass] = useState('');
  const [cQuota, setCQuota] = useState('50');
  const [cDevLimit, setCDevLimit] = useState('2');
  const [cOnHold, setCOnHold] = useState(false);
  const [devicesModal, setDevicesModal] = useState<{ clientId: number; devices: any[] } | null>(null);

  // Inbounds / Profiles
  const [ibTag, setIbTag] = useState('vless-reality');
  const [ibCore, setIbCore] = useState('xray');
  const [ibProto, setIbProto] = useState('vless');
  const [ibListen] = useState('0.0.0.0');
  const [ibPort, setIbPort] = useState('443');
  const [ibRaw, setIbRaw] = useState('{\n  "streamSettings": {\n    "network": "raw",\n    "security": "reality"\n  }\n}');
  const [keygenOut, setKeygenOut] = useState<string | null>(null);

  // Resellers & Plans
  const [rUser, setRUser] = useState('');
  const [rPass, setRPass] = useState('');
  const [rMax, setRMax] = useState('0');
  const [createdResellerUrl, setCreatedResellerUrl] = useState<string | null>(null);
  const [balId, setBalId] = useState('');
  const [balDelta, setBalDelta] = useState('');
  const [balReason, setBalReason] = useState('manual topup');
  const [pName, setPName] = useState('');
  const [pQuota, setPQuota] = useState('50');
  const [pDays, setPDays] = useState('30');
  const [pPrice, setPPrice] = useState('1000000000');

  // Tokens & Webhooks
  const [tName, setTName] = useState('sales-bot');
  const [tScopes, setTScopes] = useState('clients:read,clients:write,wallet:read,wallet:write');
  const [tIps, setTIps] = useState('');
  const [createdTok, setCreatedTok] = useState<string | null>(null);
  const [whUrl, setWhUrl] = useState('');
  const [whSecret, setWhSecret] = useState('');

  // Import
  const [impSrc, setImpSrc] = useState<'3xui' | 'pasarguard'>('3xui');
  const [impFile, setImpFile] = useState<File | null>(null);
  const [dryRun, setDryRun] = useState<any>(null);

  const toast = (m: string) => {
    setToastMsg(m);
    setTimeout(() => setToastMsg(null), 2200);
  };

  const headersJson = { 'Content-Type': 'application/json', 'X-CSRF-Token': me.csrf_token };

  async function api(url: string, init?: RequestInit) {
    setErr(null);
    const r = await fetch(url, init);
    const data = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(data?.error?.message || `HTTP ${r.status}`);
    return data;
  }

  async function refreshView(target = cur) {
    try {
      if (target === 'home' || target === 'nodes') setDash(await api('/api/v1/dashboard'));
      if (target === 'users') setClients((await api('/api/v1/clients')).clients || []);
      if (target === 'profiles') setInbounds((await api('/api/v1/inbounds')).inbounds || []);
    } catch (e: any) {
      setErr(e.message);
    }
  }

  useEffect(() => {
    refreshView(cur);
  }, [cur]);

  const navGroups: { title: string; items: [NavId, string, string][] }[] = [
    { title: fa ? 'نمای کلی' : 'Overview', items: [['home', fa ? 'خانه' : 'Home', 'home']] },
    {
      title: fa ? 'مدیریت' : 'Management',
      items: [
        ['users', fa ? 'کلاینت‌ها' : 'Clients', 'user'],
        ['resellers', fa ? 'نماینده‌ها' : 'Resellers', 'shop'],
        ['plans', fa ? 'پلن‌ها' : 'Plans', 'tag'],
        ['wallet', fa ? 'کیف پول' : 'Wallet', 'wallet'],
      ],
    },
    {
      title: fa ? 'سرور' : 'Server',
      items: [
        ['profiles', fa ? 'پروفایل‌های کانفیگ' : 'Config profiles', 'star'],
        ['nodes', fa ? 'سرور و هسته‌ها' : 'Server & cores', 'cpu'],
        ['tokens', fa ? 'توکن‌های API' : 'API tokens', 'key'],
      ],
    },
    {
      title: fa ? 'اشتراک' : 'Subscription',
      items: [
        ['sub', fa ? 'تنظیمات ساب' : 'Sub settings', 'gear'],
        ['routing', fa ? 'مسیریابی' : 'Routing', 'route'],
      ],
    },
    {
      title: fa ? 'ابزار' : 'Tools',
      items: [
        ['import', fa ? 'ایمپورت بک‌آپ' : 'Import backup', 'up'],
        ['settings', fa ? 'تنظیمات پنل' : 'Panel settings', 'gear'],
      ],
    },
  ];

  const currentLabel = navGroups.flatMap((g) => g.items).find((x) => x[0] === cur)?.[1] || '';

  return (
    <div className="shell">
      <aside className={menuOpen ? 'open' : ''}>
        <div className="logo">▮▯▮ {fa ? 'هیدرا' : 'Hydra'}</div>
        <nav>
          {navGroups.map((g) => (
            <div key={g.title}>
              <h4>{g.title}</h4>
              {g.items.map(([id, label, icon]) => (
                <button
                  key={id}
                  className={`nav-item ${cur === id ? 'on' : ''}`}
                  onClick={() => {
                    setCur(id);
                    setMenuOpen(false);
                    setErr(null);
                  }}
                >
                  <Ico name={icon} />
                  <span>{label}</span>
                </button>
              ))}
            </div>
          ))}
        </nav>
      </aside>

      <main>
        <header style={{ marginBottom: 18 }}>
          <button id="menu-btn" className="sq" onClick={() => setMenuOpen(!menuOpen)} aria-label="Menu">
            <Ico name="menu" />
          </button>
          <h1>{currentLabel}</h1>
          <small>{me.username}</small>
          <button className="sq" onClick={onToggleLang}>{fa ? 'EN' : 'فا'}</button>
          <button className="sq" onClick={() => { refreshView(); toast(fa ? 'تازه شد' : 'Refreshed'); }} aria-label="Refresh">
            <Ico name="ref" />
          </button>
          <button className="sq" style={{ color: 'var(--c)' }} onClick={onLogout} aria-label="Logout">
            <Ico name="out" />
          </button>
        </header>

        {err && <div className="alert-error" style={{ marginBottom: 14 }}>{err}</div>}

        {cur === 'home' && (
          <div>
            <div className="grid">
              {[
                { name: 'Xray', color: 'c', running: dash?.cores?.find((x: any) => x.core === 'xray')?.running },
                { name: 'WireGuard', color: 'g', running: dash?.cores?.find((x: any) => x.core === 'wireguard')?.running },
                { name: 'Sudoku v1', color: 'o', running: dash?.cores?.find((x: any) => x.core === 'sudoku')?.running },
                { name: 'Sudoku v2', color: 'v', running: dash?.cores?.find((x: any) => x.core === 'sudoku')?.running },
              ].map((s, idx) => (
                <div key={s.name} className="card" style={{ ['--k' as any]: `var(--${s.color})` }}>
                  <div className="row">
                    <b style={{ flex: 1 }}>{s.name}</b>
                    <span className={`tag ${s.running ? '' : 'off'}`}>{s.running ? (fa ? 'فعال' : 'Active') : (fa ? 'متوقف' : 'Stopped')}</span>
                  </div>
                  <Sparkline colorVar={s.color} seed={idx + 1} />
                </div>
              ))}
            </div>

            <h2>{fa ? 'آمار کلی' : 'Overview'}</h2>
            <div className="grid">
              <div className="card">
                <div className="stat">
                  <div className="ico" style={{ ['--k' as any]: 'var(--b)' }}><Ico name="user" /></div>
                  <div><small>{fa ? 'کل کلاینت‌ها' : 'Total Clients'}</small><div className="num">{dash?.total_clients ?? 0}</div></div>
                </div>
                <Sparkline colorVar="b" seed={5} />
              </div>
              <div className="card">
                <div className="stat">
                  <div className="ico" style={{ ['--k' as any]: 'var(--g)' }}><Ico name="pulse" /></div>
                  <div><small>{fa ? 'کلاینت‌های فعال' : 'Active Clients'}</small><div className="num">{dash?.active_clients ?? 0}</div></div>
                </div>
                <Sparkline colorVar="g" seed={6} />
              </div>
              <div className="card">
                <div className="stat">
                  <div className="ico" style={{ ['--k' as any]: 'var(--r)' }}><Ico name="out" /></div>
                  <div><small>{fa ? 'تمام‌شده / منقضی' : 'Limited / Expired'}</small><div className="num">{(dash?.limited_clients ?? 0) + (dash?.expired_clients ?? 0)}</div></div>
                </div>
                <Sparkline colorVar="r" seed={7} />
              </div>
              <div className="card">
                <div className="stat">
                  <div className="ico" style={{ ['--k' as any]: 'var(--c)' }}><Ico name="cpu" /></div>
                  <div><small>{fa ? 'مصرف کل (GB)' : 'Total Traffic (GB)'}</small><div className="num">{((dash?.total_used_bytes ?? 0) / 1024 ** 3).toFixed(2)}</div></div>
                </div>
                <Sparkline colorVar="c" seed={8} />
              </div>
            </div>

            <div className="split">
              <div className="card">
                <h2 style={{ margin: 0 }}>{fa ? 'زمان سرور و وضعیت' : 'Server Status'}</h2>
                <p style={{ color: 'var(--mut)' }}>{formatDualDate(me.server_time, lang)}</p>
                <div className="row">
                  <button className="pri" onClick={() => setCur('users')}>{fa ? 'مدیریت کلاینت‌ها' : 'Manage Clients'}</button>
                  <button onClick={() => setCur('profiles')}>{fa ? 'پیکربندی هسته‌ها' : 'Configure Cores'}</button>
                </div>
              </div>
              <div className="card">
                <h2 style={{ margin: 0 }}>{fa ? 'کلاینت‌ها' : 'Clients'}</h2>
                <div className="donut"><span className="num">{dash?.total_clients ?? 0}</span></div>
                <div className="row" style={{ justifyContent: 'center' }}>
                  <span className="key" style={{ ['--k' as any]: 'var(--c)' }}>Xray</span>
                  <span className="key" style={{ ['--k' as any]: 'var(--g)' }}>WireGuard</span>
                  <span className="key" style={{ ['--k' as any]: 'var(--o)' }}>Sudoku v1</span>
                  <span className="key" style={{ ['--k' as any]: 'var(--v)' }}>Sudoku v2</span>
                </div>
              </div>
            </div>
          </div>
        )}

        {cur === 'users' && (
          <div>
            <div className="row">
              <input placeholder={fa ? 'جستجو' : 'Search'} value={search} onChange={(e) => setSearch(e.target.value)} />
              <button className="pri" onClick={() => setAddClientOpen(true)}><Ico name="plus" />{fa ? 'افزودن کلاینت' : 'Add Client'}</button>
            </div>
            <div className="card scroll" style={{ marginTop: 14 }}>
              <table>
                <thead>
                  <tr>
                    <th>{fa ? 'نام کاربری' : 'Username'}</th>
                    <th>{fa ? 'مصرف (GB)' : 'Usage (GB)'}</th>
                    <th>{fa ? 'وضعیت' : 'Status'}</th>
                    <th>{fa ? 'لینک ساب' : 'Sub'}</th>
                    <th>{fa ? 'عملیات' : 'Actions'}</th>
                  </tr>
                </thead>
                <tbody>
                  {clients
                    .filter((c) => !search || c.username.toLowerCase().includes(search.toLowerCase()))
                    .map((c) => (
                      <tr key={c.id}>
                        <td><bdi>{c.username}</bdi></td>
                        <td><bdi>{(c.used_bytes / 1024 ** 3).toFixed(2)} / {(c.quota_bytes / 1024 ** 3).toFixed(2)}</bdi></td>
                        <td>
                          <button
                            className={`tag ${c.status === 'active' ? '' : c.status === 'on_hold' ? 'hold' : 'off'}`}
                            onClick={async () => {
                              const next = c.status === 'active' ? 'disabled' : 'active';
                              await api(`/api/v1/clients/${c.id}/status`, { method: 'POST', headers: headersJson, body: JSON.stringify({ status: next }) });
                              refreshView('users');
                            }}
                          >
                            {c.status}
                          </button>
                        </td>
                        <td><a className="mono" href={`/s/${c.sub_token}`} target="_blank" rel="noreferrer">/s/{c.sub_token.slice(0, 8)}…</a></td>
                        <td className="acts">
                          <button className="act" title="Copy Sub" onClick={() => { navigator.clipboard?.writeText(`${window.location.origin}/s/${c.sub_token}`); toast(fa ? 'کپی شد' : 'Copied'); }}>
                            <Ico name="copy" />
                          </button>
                          <button className="act" title="Devices" onClick={async () => { const d = await api(`/api/v1/clients/${c.id}/devices`); setDevicesModal({ clientId: c.id, devices: d.devices || [] }); }}>
                            <Ico name="cpu" />
                          </button>
                          <button className="act del" title="Delete" onClick={async () => { await api(`/api/v1/clients/${c.id}`, { method: 'DELETE', headers: headersJson }); toast(fa ? 'حذف شد' : 'Deleted'); refreshView('users'); }}>
                            <Ico name="trash" />
                          </button>
                        </td>
                      </tr>
                    ))}
                </tbody>
              </table>
              {clients.length === 0 && <p>{fa ? 'موردی نیست. از دکمه افزودن شروع کنید.' : 'Nothing here yet. Use Add Client.'}</p>}
            </div>
          </div>
        )}

        {cur === 'resellers' && (
          <div className="grid">
            <form className="card" onSubmit={async (e) => {
              e.preventDefault();
              try {
                const r = await api('/api/v1/admin/resellers', { method: 'POST', headers: headersJson, body: JSON.stringify({ username: rUser, password: rPass, max_clients: Number(rMax) || 0 }) });
                setCreatedResellerUrl(`${window.location.origin}${r.login_path} (ID: ${r.id})`);
                setRUser(''); setRPass('');
                toast(fa ? 'ساخته شد' : 'Created');
              } catch (ex: any) { setErr(ex.message); }
            }}>
              <h2 style={{ marginTop: 0 }}>{fa ? 'افزودن نماینده' : 'Add Reseller'}</h2>
              <label>{fa ? 'نام کاربری' : 'Username'}<input value={rUser} onChange={(e) => setRUser(e.target.value)} required /></label>
              <label>{fa ? 'رمز عبور' : 'Password'}<input type="password" value={rPass} onChange={(e) => setRPass(e.target.value)} required /></label>
              <label>{fa ? 'سقف کلاینت' : 'Max Clients'}<input type="number" value={rMax} onChange={(e) => setRMax(e.target.value)} /></label>
              <button className="pri" type="submit">{fa ? 'ساخت نماینده' : 'Create Reseller'}</button>
              {createdResellerUrl && <div className="alert-ok mono">{createdResellerUrl}</div>}
            </form>

            <form className="card" onSubmit={async (e) => {
              e.preventDefault();
              try {
                const d = await api(`/api/v1/admin/resellers/${balId}/balance`, { method: 'POST', headers: headersJson, body: JSON.stringify({ delta_minor: Number(balDelta), reason: balReason }) });
                toast(`Balance: ${d.balance_minor}`);
              } catch (ex: any) { setErr(ex.message); }
            }}>
              <h2 style={{ marginTop: 0 }}>{fa ? 'تغییر موجودی' : 'Adjust Balance'}</h2>
              <label>Reseller ID<input type="number" value={balId} onChange={(e) => setBalId(e.target.value)} required /></label>
              <label>Delta (+/-)<input type="number" value={balDelta} onChange={(e) => setBalDelta(e.target.value)} required /></label>
              <label>Reason<input value={balReason} onChange={(e) => setBalReason(e.target.value)} required /></label>
              <button className="pri" type="submit">{fa ? 'ذخیره تغییرات' : 'Save'}</button>
            </form>
          </div>
        )}

        {cur === 'plans' && (
          <form className="card" onSubmit={async (e) => {
            e.preventDefault();
            try {
              const res = await api('/api/v1/admin/plans', {
                method: 'POST', headers: headersJson,
                body: JSON.stringify({
                  name: pName, quota_bytes: Math.round((Number(pQuota) || 0) * 1024 ** 3),
                  duration_secs: (Number(pDays) || 30) * 86400, price_minor: Number(pPrice),
                  allowed_cores: ['xray', 'wireguard', 'sudoku_v1', 'sudoku_v2'], allowed_inbounds: [],
                }),
              });
              setPlans([...plans, { id: res.id, name: pName, quota: pQuota, days: pDays, price: pPrice }]);
              setPName('');
              toast(fa ? 'پلن ساخته شد' : 'Plan created');
            } catch (ex: any) { setErr(ex.message); }
          }}>
            <h2 style={{ marginTop: 0 }}>{fa ? 'ساخت پلن جدید' : 'Create Plan'}</h2>
            <div className="grid">
              <label>{fa ? 'نام' : 'Name'}<input value={pName} onChange={(e) => setPName(e.target.value)} required /></label>
              <label>{fa ? 'حجم (GB)' : 'Traffic (GB)'}<input type="number" value={pQuota} onChange={(e) => setPQuota(e.target.value)} /></label>
              <label>{fa ? 'مدت (روز)' : 'Days'}<input type="number" value={pDays} onChange={(e) => setPDays(e.target.value)} /></label>
              <label>{fa ? 'قیمت (واحد پایه)' : 'Price (minor)'}<input type="number" value={pPrice} onChange={(e) => setPPrice(e.target.value)} /></label>
            </div>
            <button className="pri" type="submit">{fa ? 'ساخت پلن' : 'Create Plan'}</button>
          </form>
        )}

        {cur === 'wallet' && (
          <div className="card">
            <h2 style={{ marginTop: 0 }}>{fa ? 'کیف پول و شارژ TON' : 'Wallet & TON Top-up'}</h2>
            <p style={{ color: 'var(--mut)' }}>
              {fa ? 'نمایندگان از پرتال اختصاصی خود (/r/<slug>) می‌توانند فاکتور TON بسازند و تراکنش‌ها توسط ton-watcher به‌صورت خودکار تأیید می‌شوند.' : 'Resellers can generate TON invoices from their /r/<slug> portal, verified automatically by ton-watcher.'}
            </p>
          </div>
        )}

        {cur === 'profiles' && (
          <div>
            <form className="card" onSubmit={async (e) => {
              e.preventDefault();
              try {
                await api('/api/v1/inbounds', {
                  method: 'POST', headers: headersJson,
                  body: JSON.stringify({ tag: ibTag, core: ibCore, protocol: ibProto, listen: ibListen, port: Number(ibPort), settings_json: JSON.parse(ibRaw), raw_config: ibRaw }),
                });
                toast(fa ? 'JSON معتبر است و ذخیره شد' : 'Valid JSON, saved');
                refreshView('profiles');
              } catch (ex: any) { setErr(ex.message); }
            }}>
              <div className="grid">
                <label>Tag<input value={ibTag} onChange={(e) => setIbTag(e.target.value)} required /></label>
                <label>Core
                  <select value={ibCore} onChange={(e) => setIbCore(e.target.value)}>
                    <option value="xray">Xray</option>
                    <option value="wireguard">WireGuard</option>
                    <option value="sudoku_v1">Sudoku v1</option>
                    <option value="sudoku_v2">Sudoku v2</option>
                  </select>
                </label>
                <label>Protocol<input value={ibProto} onChange={(e) => setIbProto(e.target.value)} required /></label>
                <label>Port<input type="number" value={ibPort} onChange={(e) => setIbPort(e.target.value)} required /></label>
              </div>
              <textarea value={ibRaw} onChange={(e) => setIbRaw(e.target.value)} spellCheck={false} />
              <div className="row">
                <button type="button" onClick={async () => {
                  try { await api('/api/v1/inbounds/validate', { method: 'POST', headers: headersJson, body: JSON.stringify({ core: ibCore, config_json: JSON.parse(ibRaw) }) }); toast(fa ? 'معتبر است' : 'Valid'); }
                  catch (ex: any) { setErr(ex.message); }
                }}>{fa ? 'تست کانفیگ' : 'Validate'}</button>
                <button type="submit" className="pri">{fa ? 'بررسی و ذخیره' : 'Validate and save'}</button>
              </div>
            </form>

            <div className="card scroll">
              <table>
                <thead><tr><th>Tag</th><th>Core</th><th>Protocol</th><th>Listen:Port</th><th></th></tr></thead>
                <tbody>
                  {inbounds.map((ib) => (
                    <tr key={ib.id}>
                      <td>{ib.tag}</td><td>{ib.core}</td><td>{ib.protocol}</td><td>{ib.listen}:{ib.port}</td>
                      <td><button className="act del" onClick={async () => { await api(`/api/v1/inbounds/${ib.id}`, { method: 'DELETE', headers: headersJson }); refreshView('profiles'); }}><Ico name="trash" /></button></td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {cur === 'nodes' && (
          <div className="card">
            <h2 style={{ marginTop: 0 }}>{fa ? 'تولید کلید هسته‌ها' : 'Core Key Generator'}</h2>
            <div className="row">
              {['reality', 'wireguard', 'sudoku_v1', 'sudoku_v2'].map((k) => (
                <button key={k} onClick={async () => {
                  try { setKeygenOut(JSON.stringify(await api('/api/v1/cores/keygen', { method: 'POST', headers: headersJson, body: JSON.stringify({ kind: k }) }), null, 2)); }
                  catch (ex: any) { setErr(ex.message); }
                }}>{k}</button>
              ))}
            </div>
            {keygenOut && <pre className="mono">{keygenOut}</pre>}
          </div>
        )}

        {cur === 'tokens' && (
          <div className="grid">
            <form className="card" onSubmit={async (e) => {
              e.preventDefault();
              try {
                const d = await api('/api/v1/tokens', { method: 'POST', headers: headersJson, body: JSON.stringify({ name: tName, scopes: tScopes.split(',').map((s) => s.trim()).filter(Boolean), ip_allowlist: tIps.split(',').map((s) => s.trim()).filter(Boolean) }) });
                setCreatedTok(d.token);
              } catch (ex: any) { setErr(ex.message); }
            }}>
              <h2 style={{ marginTop: 0 }}>{fa ? 'ساخت توکن API' : 'Create API Token'}</h2>
              <label>Name<input value={tName} onChange={(e) => setTName(e.target.value)} required /></label>
              <label>Scopes<input value={tScopes} onChange={(e) => setTScopes(e.target.value)} /></label>
              <label>IP Allowlist<input value={tIps} onChange={(e) => setTIps(e.target.value)} /></label>
              <button className="pri" type="submit">{fa ? 'ساخت توکن' : 'Create'}</button>
              {createdTok && <div className="alert-ok mono">{createdTok}</div>}
              <a className="btn-secondary" href="/api/v1/docs" target="_blank" rel="noreferrer" style={{ textAlign: 'center', padding: 10, borderRadius: 14, color: 'var(--c)' }}>OpenAPI / Swagger UI</a>
            </form>

            <form className="card" onSubmit={async (e) => {
              e.preventDefault();
              try {
                await api('/api/v1/webhooks', { method: 'POST', headers: headersJson, body: JSON.stringify({ url: whUrl, secret: whSecret, events: ['client.created', 'client.limited', 'client.expired', 'wallet.topup', 'purchase.completed'] }) });
                toast(fa ? 'ذخیره شد' : 'Saved');
              } catch (ex: any) { setErr(ex.message); }
            }}>
              <h2 style={{ marginTop: 0 }}>Webhook (HMAC-SHA256)</h2>
              <label>URL<input value={whUrl} onChange={(e) => setWhUrl(e.target.value)} required /></label>
              <label>Secret<input value={whSecret} onChange={(e) => setWhSecret(e.target.value)} required /></label>
              <button className="pri" type="submit">{fa ? 'ذخیره تغییرات' : 'Save'}</button>
            </form>
          </div>
        )}

        {(cur === 'sub' || cur === 'routing' || cur === 'settings') && (
          <div className="card">
            <h2 style={{ marginTop: 0 }}>{currentLabel}</h2>
            <p style={{ color: 'var(--mut)' }}>
              {fa ? 'لینک ساب عمومی روی مسیر /s/<token> فعال است و کانفیگ‌های Sudoku هرگز در خروجی عمومی قرار نمی‌گیرند.' : 'Public subscription is served at /s/<token>. Sudoku configs are strictly excluded from public outputs.'}
            </p>
          </div>
        )}

        {cur === 'import' && (
          <div className="card" style={{ textAlign: 'center', borderStyle: 'dashed' }}>
            <h2>{fa ? 'فایل بک‌آپ 3x-ui یا PasarGuard' : '3x-ui or PasarGuard backup file'}</h2>
            <div className="row" style={{ justifyContent: 'center' }}>
              <select value={impSrc} onChange={(e) => setImpSrc(e.target.value as '3xui' | 'pasarguard')}>
                <option value="3xui">3x-ui (x-ui.db)</option>
                <option value="pasarguard">PasarGuard (.zip)</option>
              </select>
              <input type="file" onChange={(e) => setImpFile(e.target.files?.[0] || null)} />
              <button className="pri" onClick={async () => {
                if (!impFile) return setErr(fa ? 'اول فایل را انتخاب کنید.' : 'Choose a file first.');
                try {
                  const buf = new Uint8Array(await impFile.arrayBuffer());
                  let bin = '';
                  for (let i = 0; i < buf.length; i++) bin += String.fromCharCode(buf[i]);
                  setDryRun(await api('/api/v1/admin/import/dry-run', { method: 'POST', headers: headersJson, body: JSON.stringify({ source: impSrc, file_name: impFile.name, data_base64: btoa(bin) }) }));
                } catch (ex: any) { setErr(ex.message); }
              }}>{fa ? 'اجرای آزمایشی' : 'Dry run'}</button>
            </div>
            {dryRun && (
              <div style={{ textAlign: 'start' }}>
                <pre className="mono">{JSON.stringify(dryRun.report, null, 2)}</pre>
                <button className="pri" onClick={async () => {
                  await api(`/api/v1/admin/import/${dryRun.job_id}/confirm`, { method: 'POST', headers: headersJson });
                  setDryRun(null);
                  toast(fa ? 'ایمپورت انجام شد' : 'Imported');
                }}>{fa ? 'تأیید و ایمپورت' : 'Confirm Import'}</button>
              </div>
            )}
          </div>
        )}
      </main>

      {addClientOpen && (
        <div className="modal-backdrop">
          <form className="modal-box" onSubmit={async (e) => {
            e.preventDefault();
            try {
              await api('/api/v1/clients', {
                method: 'POST', headers: headersJson,
                body: JSON.stringify({ username: cUser, password: cPass, quota_bytes: Math.round((Number(cQuota) || 0) * 1024 ** 3), device_limit: Number(cDevLimit) || 0, on_hold: cOnHold, hold_duration_secs: cOnHold ? 30 * 86400 : null }),
              });
              setAddClientOpen(false); setCUser(''); setCPass('');
              toast(fa ? 'ساخته شد' : 'Created');
              refreshView('users');
            } catch (ex: any) { setErr(ex.message); }
          }}>
            <h2 style={{ marginTop: 0 }}>{fa ? 'افزودن کلاینت' : 'Add Client'}</h2>
            <label>{fa ? 'نام کاربری' : 'Username'}<input value={cUser} onChange={(e) => setCUser(e.target.value)} required /></label>
            <label>{fa ? 'رمز عبور' : 'Password'}<input value={cPass} onChange={(e) => setCPass(e.target.value)} required /></label>
            <label>{fa ? 'حجم (GB)' : 'Traffic (GB)'}<input type="number" value={cQuota} onChange={(e) => setCQuota(e.target.value)} /></label>
            <label>{fa ? 'محدودیت دستگاه' : 'Device Limit'}<input type="number" value={cDevLimit} onChange={(e) => setCDevLimit(e.target.value)} /></label>
            <label className="sw">{fa ? 'شروع از اولین اتصال (on_hold)' : 'On Hold'}<input type="checkbox" checked={cOnHold} onChange={(e) => setCOnHold(e.target.checked)} /></label>
            <div className="row">
              <button className="pri" style={{ flex: 1 }} type="submit">{fa ? 'ساخت کلاینت' : 'Create'}</button>
              <button type="button" onClick={() => setAddClientOpen(false)}>{fa ? 'انصراف' : 'Cancel'}</button>
            </div>
          </form>
        </div>
      )}

      {devicesModal && (
        <div className="modal-backdrop">
          <div className="modal-box">
            <h2 style={{ marginTop: 0 }}>{fa ? 'دستگاه‌های متصل' : 'Devices'}</h2>
            {devicesModal.devices.map((d) => (
              <div key={d.device_id} className="row" style={{ justifyContent: 'space-between' }}>
                <span className="mono">{d.device_name} ({d.platform})</span>
                <button className="act del" onClick={async () => {
                  await api(`/api/v1/clients/${devicesModal.clientId}/devices/${encodeURIComponent(d.device_id)}`, { method: 'DELETE', headers: headersJson });
                  const upd = await api(`/api/v1/clients/${devicesModal.clientId}/devices`);
                  setDevicesModal({ clientId: devicesModal.clientId, devices: upd.devices || [] });
                }}><Ico name="trash" /></button>
              </div>
            ))}
            {devicesModal.devices.length === 0 && <small>{fa ? 'دستگاهی ثبت نشده است.' : 'No devices registered.'}</small>}
            <button onClick={() => setDevicesModal(null)}>{fa ? 'بستن' : 'Close'}</button>
          </div>
        </div>
      )}

      {toastMsg && <div className="toast">{toastMsg}</div>}
    </div>
  );
}
