import React, { useEffect, useState } from 'react';
import { formatDualDate, Lang } from './i18n';

interface Props {
  lang: Lang;
  me: { username: string; csrf_token: string; server_time: string };
  onLogout: () => void;
}

type Tab = 'dashboard' | 'inbounds' | 'clients' | 'resellers' | 'api' | 'import';

export function AdminDashboard({ lang, me, onLogout }: Props) {
  const fa = lang === 'fa';
  const [tab, setTab] = useState<Tab>('dashboard');
  const [err, setErr] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);

  // Dashboard
  const [dash, setDash] = useState<any>(null);

  // Inbounds
  const [inbounds, setInbounds] = useState<any[]>([]);
  const [ibTag, setIbTag] = useState('vless-reality');
  const [ibCore, setIbCore] = useState('xray');
  const [ibProto, setIbProto] = useState('vless');
  const [ibListen, setIbListen] = useState('0.0.0.0');
  const [ibPort, setIbPort] = useState('443');
  const [ibRaw, setIbRaw] = useState('{\n  "streamSettings": {\n    "network": "tcp",\n    "security": "none"\n  }\n}');
  const [keygenResult, setKeygenResult] = useState<string | null>(null);

  // Clients
  const [clients, setClients] = useState<any[]>([]);
  const [selectedIds, setSelectedIds] = useState<number[]>([]);
  const [cUser, setCUser] = useState('');
  const [cPass, setCPass] = useState('');
  const [cQuotaGb, setCQuotaGb] = useState('50');
  const [cDeviceLimit, setCDeviceLimit] = useState('2');
  const [cOnHold, setCOnHold] = useState(false);
  const [cHoldDays, setCHoldDays] = useState('30');
  const [devicesModal, setDevicesModal] = useState<{ clientId: number; devices: any[] } | null>(null);

  // Plans & Resellers
  const [pName, setPName] = useState('');
  const [pQuotaGb, setPQuotaGb] = useState('50');
  const [pDays, setPDays] = useState('30');
  const [pPrice, setPPrice] = useState('1000000000');
  const [rUser, setRUser] = useState('');
  const [rPass, setRPass] = useState('');
  const [rMaxClients, setRMaxClients] = useState('0');
  const [createdReseller, setCreatedReseller] = useState<string | null>(null);
  const [balResellerId, setBalResellerId] = useState('');
  const [balDelta, setBalDelta] = useState('');
  const [balReason, setBalReason] = useState('manual topup');

  // API & Webhooks
  const [tokName, setTokName] = useState('sales-bot');
  const [tokScopes, setTokScopes] = useState('clients:read,clients:write,wallet:read,wallet:write');
  const [tokIps, setTokIps] = useState('');
  const [createdToken, setCreatedToken] = useState<string | null>(null);
  const [whUrl, setWhUrl] = useState('');
  const [whSecret, setWhSecret] = useState('');

  // Importer
  const [impSource, setImpSource] = useState<'3xui' | 'pasarguard'>('3xui');
  const [impFile, setImpFile] = useState<File | null>(null);
  const [dryRunRes, setDryRunRes] = useState<any>(null);

  const headersJson = {
    'Content-Type': 'application/json',
    'X-CSRF-Token': me.csrf_token,
  };

  async function api(url: string, init?: RequestInit) {
    setErr(null);
    const r = await fetch(url, init);
    const data = await r.json().catch(() => ({}));
    if (!r.ok) {
      throw new Error(data?.error?.message || `HTTP ${r.status}`);
    }
    return data;
  }

  async function loadDashboard() {
    try { setDash(await api('/api/v1/dashboard')); } catch (e: any) { setErr(e.message); }
  }
  async function loadInbounds() {
    try {
      const d = await api('/api/v1/inbounds');
      setInbounds(d.inbounds || []);
    } catch (e: any) { setErr(e.message); }
  }
  async function loadClients() {
    try {
      const d = await api('/api/v1/clients');
      setClients(d.clients || []);
    } catch (e: any) { setErr(e.message); }
  }

  useEffect(() => {
    if (tab === 'dashboard') loadDashboard();
    if (tab === 'inbounds') loadInbounds();
    if (tab === 'clients') loadClients();
  }, [tab]);

  async function handleCreateInbound(e: React.FormEvent) {
    e.preventDefault();
    setMsg(null);
    try {
      const parsed = JSON.parse(ibRaw);
      await api('/api/v1/inbounds', {
        method: 'POST',
        headers: headersJson,
        body: JSON.stringify({
          tag: ibTag, core: ibCore, protocol: ibProto,
          listen: ibListen, port: Number(ibPort),
          settings_json: parsed, raw_config: ibRaw,
        }),
      });
      setMsg(fa ? 'اینباند ساخته و اعمال شد.' : 'Inbound created and applied.');
      loadInbounds();
    } catch (e: any) { setErr(e.message); }
  }

  async function handleValidateInbound() {
    setMsg(null);
    try {
      await api('/api/v1/inbounds/validate', {
        method: 'POST',
        headers: headersJson,
        body: JSON.stringify({ core: ibCore, config_json: JSON.parse(ibRaw) }),
      });
      setMsg(fa ? 'کانفیگ معتبر است.' : 'Config is valid.');
    } catch (e: any) { setErr(e.message); }
  }

  async function handleKeygen(kind: string) {
    try {
      const k = await api('/api/v1/cores/keygen', {
        method: 'POST',
        headers: headersJson,
        body: JSON.stringify({ kind }),
      });
      setKeygenResult(JSON.stringify(k, null, 2));
    } catch (e: any) { setErr(e.message); }
  }

  async function handleCreateClient(e: React.FormEvent) {
    e.preventDefault();
    setMsg(null);
    try {
      const quotaBytes = Math.round((Number(cQuotaGb) || 0) * 1024 * 1024 * 1024);
      const holdSecs = cOnHold ? (Number(cHoldDays) || 30) * 86400 : null;
      await api('/api/v1/clients', {
        method: 'POST',
        headers: headersJson,
        body: JSON.stringify({
          username: cUser, password: cPass,
          quota_bytes: quotaBytes,
          device_limit: Number(cDeviceLimit) || 0,
          on_hold: cOnHold,
          hold_duration_secs: holdSecs,
        }),
      });
      setCUser(''); setCPass('');
      setMsg(fa ? 'کلاینت ساخته شد.' : 'Client created.');
      loadClients();
    } catch (e: any) { setErr(e.message); }
  }

  async function handleBulk(action: string) {
    if (selectedIds.length === 0) return;
    try {
      await api('/api/v1/clients/bulk', {
        method: 'POST',
        headers: headersJson,
        body: JSON.stringify({ action, ids: selectedIds }),
      });
      setSelectedIds([]);
      loadClients();
    } catch (e: any) { setErr(e.message); }
  }

  async function handleDryRun(e: React.FormEvent) {
    e.preventDefault();
    if (!impFile) return;
    setMsg(null);
    try {
      const buf = await impFile.arrayBuffer();
      const bytes = new Uint8Array(buf);
      let bin = '';
      for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
      const b64 = btoa(bin);
      const d = await api('/api/v1/admin/import/dry-run', {
        method: 'POST',
        headers: headersJson,
        body: JSON.stringify({ source: impSource, file_name: impFile.name, data_base64: b64 }),
      });
      setDryRunRes(d);
    } catch (e: any) { setErr(e.message); }
  }

  async function handleConfirmImport() {
    if (!dryRunRes) return;
    try {
      await api(`/api/v1/admin/import/${dryRunRes.job_id}/confirm`, {
        method: 'POST',
        headers: headersJson,
      });
      setMsg(fa ? 'ایمپورت با موفقیت انجام شد!' : 'Import completed successfully!');
      setDryRunRes(null);
    } catch (e: any) { setErr(e.message); }
  }

  return (
    <div>
      <div className="nav-tabs">
        {([
          ['dashboard', fa ? 'داشبورد' : 'Dashboard'],
          ['inbounds', fa ? 'هسته‌ها و اینباندها' : 'Cores & Inbounds'],
          ['clients', fa ? 'کلاینت‌ها' : 'Clients'],
          ['resellers', fa ? 'پلن و نمایندگان' : 'Plans & Resellers'],
          ['api', fa ? 'API و وب‌هوک' : 'API & Webhooks'],
          ['import', fa ? 'ایمپورت بک‌آپ' : 'Import Backup'],
        ] as [Tab, string][]).map(([k, label]) => (
          <button key={k} className={`tab ${tab === k ? 'active' : ''}`} onClick={() => { setTab(k); setErr(null); setMsg(null); }}>
            {label}
          </button>
        ))}
        <button className="btn-secondary" onClick={onLogout}>{fa ? 'خروج' : 'Sign Out'}</button>
      </div>

      {err && <div className="alert-error">{err}</div>}
      {msg && <div className="alert-ok">{msg}</div>}

      {tab === 'dashboard' && (
        <div>
          <div className="grid">
            <div className="stat-card"><div className="label">{fa ? 'کل کلاینت‌ها' : 'Total Clients'}</div><div className="value">{dash?.total_clients ?? 0}</div></div>
            <div className="stat-card"><div className="label">{fa ? 'فعال' : 'Active'}</div><div className="value">{dash?.active_clients ?? 0}</div></div>
            <div className="stat-card"><div className="label">{fa ? 'تمام‌شده (حجم/زمان)' : 'Limited / Expired'}</div><div className="value">{(dash?.limited_clients ?? 0) + (dash?.expired_clients ?? 0)}</div></div>
            <div className="stat-card"><div className="label">{fa ? 'مصرف کل (GB)' : 'Total Traffic (GB)'}</div><div className="value">{((dash?.total_used_bytes ?? 0) / (1024 ** 3)).toFixed(2)}</div></div>
          </div>
          <div className="card">
            <strong>{fa ? 'وضعیت هسته‌ها' : 'Core Status'}</strong>
            <div className="row">
              {(dash?.cores || []).map((c: any) => (
                <span key={c.core} className={`badge ${c.running ? 'active' : 'disabled'}`}>
                  {c.core}: {c.running ? 'running' : 'stopped'}
                </span>
              ))}
              {(!dash?.cores || dash.cores.length === 0) && <span>{fa ? 'در حال اتصال به node-agent...' : 'Waiting for node-agent...'}</span>}
            </div>
            <div className="label">{fa ? 'زمان سرور' : 'Server Time'}: {formatDualDate(me.server_time, lang)}</div>
          </div>
        </div>
      )}

      {tab === 'inbounds' && (
        <div>
          <div className="card">
            <strong>{fa ? 'تولید کلید هسته‌ها' : 'Core Key Generator'}</strong>
            <div className="row">
              <button className="btn-secondary" onClick={() => handleKeygen('reality')}>REALITY + UUID</button>
              <button className="btn-secondary" onClick={() => handleKeygen('wireguard')}>WireGuard</button>
              <button className="btn-secondary" onClick={() => handleKeygen('sudoku_v1')}>Sudoku v1</button>
              <button className="btn-secondary" onClick={() => handleKeygen('sudoku_v2')}>Sudoku v2</button>
            </div>
            {keygenResult && <pre className="mono">{keygenResult}</pre>}
          </div>

          <form className="card" onSubmit={handleCreateInbound}>
            <strong>{fa ? 'افزودن Inbound جدید (فرم + ویرایشگر خام JSON)' : 'Add Inbound (Form + Raw JSON)'}</strong>
            <div className="grid">
              <label>Tag <input value={ibTag} onChange={(e) => setIbTag(e.target.value)} required /></label>
              <label>Core
                <select value={ibCore} onChange={(e) => setIbCore(e.target.value)}>
                  <option value="xray">Xray</option>
                  <option value="wireguard">WireGuard</option>
                  <option value="sudoku_v1">Sudoku v1</option>
                  <option value="sudoku_v2">Sudoku v2 (tsudoku)</option>
                </select>
              </label>
              <label>Protocol <input value={ibProto} onChange={(e) => setIbProto(e.target.value)} required /></label>
              <label>Listen <input value={ibListen} onChange={(e) => setIbListen(e.target.value)} required /></label>
              <label>Port <input type="number" value={ibPort} onChange={(e) => setIbPort(e.target.value)} required /></label>
            </div>
            <label>Raw Settings JSON
              <textarea className="mono" value={ibRaw} onChange={(e) => setIbRaw(e.target.value)} />
            </label>
            <div className="row">
              <button type="button" className="btn-secondary" onClick={handleValidateInbound}>{fa ? 'تست کانفیگ' : 'Validate'}</button>
              <button type="submit" className="btn-primary">{fa ? 'ذخیره و اعمال' : 'Save & Apply'}</button>
            </div>
          </form>

          <div className="card table-wrap">
            <table>
              <thead><tr><th>Tag</th><th>Core</th><th>Protocol</th><th>Listen:Port</th><th></th></tr></thead>
              <tbody>
                {inbounds.map((ib) => (
                  <tr key={ib.id}>
                    <td>{ib.tag}</td><td>{ib.core}</td><td>{ib.protocol}</td><td>{ib.listen}:{ib.port}</td>
                    <td><button className="btn-danger" onClick={async () => { await api(`/api/v1/inbounds/${ib.id}`, { method: 'DELETE', headers: headersJson }); loadInbounds(); }}>{fa ? 'حذف' : 'Delete'}</button></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {tab === 'clients' && (
        <div>
          <form className="card" onSubmit={handleCreateClient}>
            <strong>{fa ? 'ساخت کلاینت جدید' : 'Create Client'}</strong>
            <div className="grid">
              <label>{fa ? 'نام کاربری' : 'Username'} <input value={cUser} onChange={(e) => setCUser(e.target.value)} required /></label>
              <label>{fa ? 'رمز عبور' : 'Password'} <input value={cPass} onChange={(e) => setCPass(e.target.value)} required /></label>
              <label>{fa ? 'حجم (GB, 0=نامحدود)' : 'Quota (GB)'} <input type="number" value={cQuotaGb} onChange={(e) => setCQuotaGb(e.target.value)} /></label>
              <label>{fa ? 'محدودیت دستگاه' : 'Device Limit'} <input type="number" value={cDeviceLimit} onChange={(e) => setCDeviceLimit(e.target.value)} /></label>
            </div>
            <div className="row">
              <label className="row"><input type="checkbox" checked={cOnHold} onChange={(e) => setCOnHold(e.target.checked)} /> {fa ? 'شروع از اولین اتصال (on_hold)' : 'On Hold'}</label>
              {cOnHold && <input type="number" value={cHoldDays} onChange={(e) => setCHoldDays(e.target.value)} placeholder="Days" style={{ width: 90 }} />}
              <button type="submit" className="btn-primary">{fa ? 'ساخت کلاینت' : 'Create'}</button>
            </div>
          </form>

          <div className="card">
            <div className="row">
              <strong>{fa ? 'عملیات گروهی:' : 'Bulk:'}</strong>
              <button className="btn-secondary" onClick={() => handleBulk('enable')}>{fa ? 'فعال' : 'Enable'}</button>
              <button className="btn-secondary" onClick={() => handleBulk('disable')}>{fa ? 'غیرفعال' : 'Disable'}</button>
              <button className="btn-secondary" onClick={() => handleBulk('reset')}>{fa ? 'ریست حجم' : 'Reset'}</button>
              <button className="btn-danger" onClick={() => handleBulk('delete')}>{fa ? 'حذف' : 'Delete'}</button>
            </div>
            <div className="table-wrap">
              <table>
                <thead><tr><th></th><th>{fa ? 'نام' : 'User'}</th><th>{fa ? 'وضعیت' : 'Status'}</th><th>{fa ? 'مصرف' : 'Usage'}</th><th>Sub</th><th></th></tr></thead>
                <tbody>
                  {clients.map((c) => (
                    <tr key={c.id}>
                      <td><input type="checkbox" checked={selectedIds.includes(c.id)} onChange={(e) => setSelectedIds(e.target.checked ? [...selectedIds, c.id] : selectedIds.filter((x) => x !== c.id))} /></td>
                      <td>{c.username}</td>
                      <td><span className={`badge ${c.status}`}>{c.status}</span></td>
                      <td>{(c.used_bytes / (1024 ** 3)).toFixed(2)} / {(c.quota_bytes / (1024 ** 3)).toFixed(2)} GB</td>
                      <td><a className="mono" href={`/s/${c.sub_token}`} target="_blank" rel="noreferrer">/s/{c.sub_token.slice(0, 8)}…</a></td>
                      <td className="row">
                        <button className="btn-secondary" onClick={async () => {
                          const d = await api(`/api/v1/clients/${c.id}/devices`);
                          setDevicesModal({ clientId: c.id, devices: d.devices || [] });
                        }}>{fa ? 'دستگاه‌ها' : 'Devices'}</button>
                        <button className="btn-secondary" onClick={async () => { await api(`/api/v1/clients/${c.id}/reset`, { method: 'POST', headers: headersJson }); loadClients(); }}>{fa ? 'ریست' : 'Reset'}</button>
                        <button className="btn-danger" onClick={async () => { await api(`/api/v1/clients/${c.id}`, { method: 'DELETE', headers: headersJson }); loadClients(); }}>{fa ? 'حذف' : 'Del'}</button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>

          {devicesModal && (
            <div className="card">
              <div className="row" style={{ justifyContent: 'space-between' }}>
                <strong>{fa ? 'دستگاه‌های متصل' : 'Registered Devices'}</strong>
                <button className="btn-secondary" onClick={() => setDevicesModal(null)}>X</button>
              </div>
              {devicesModal.devices.map((d) => (
                <div key={d.device_id} className="row">
                  <span className="mono">{d.device_name} ({d.platform}) — {d.device_id}</span>
                  <button className="btn-danger" onClick={async () => {
                    await api(`/api/v1/clients/${devicesModal.clientId}/devices/${encodeURIComponent(d.device_id)}`, { method: 'DELETE', headers: headersJson });
                    const upd = await api(`/api/v1/clients/${devicesModal.clientId}/devices`);
                    setDevicesModal({ clientId: devicesModal.clientId, devices: upd.devices || [] });
                  }}>{fa ? 'حذف دستگاه' : 'Remove'}</button>
                </div>
              ))}
              {devicesModal.devices.length === 0 && <span>{fa ? 'دستگاهی ثبت نشده' : 'No devices'}</span>}
            </div>
          )}
        </div>
      )}

      {tab === 'resellers' && (
        <div className="grid">
          <form className="card" onSubmit={async (e) => {
            e.preventDefault();
            try {
              await api('/api/v1/admin/plans', {
                method: 'POST', headers: headersJson,
                body: JSON.stringify({
                  name: pName,
                  quota_bytes: Math.round((Number(pQuotaGb) || 0) * 1024 ** 3),
                  duration_secs: (Number(pDays) || 30) * 86400,
                  price_minor: Number(pPrice),
                  allowed_cores: ['xray', 'wireguard', 'sudoku_v1', 'sudoku_v2'],
                  allowed_inbounds: [],
                }),
              });
              setMsg(fa ? 'پلن ساخته شد.' : 'Plan created.');
              setPName('');
            } catch (e: any) { setErr(e.message); }
          }}>
            <strong>{fa ? 'ساخت پلن فروش' : 'Create Plan'}</strong>
            <label>{fa ? 'نام پلن' : 'Name'} <input value={pName} onChange={(e) => setPName(e.target.value)} required /></label>
            <label>{fa ? 'حجم (GB)' : 'Quota (GB)'} <input type="number" value={pQuotaGb} onChange={(e) => setPQuotaGb(e.target.value)} /></label>
            <label>{fa ? 'مدت (روز)' : 'Days'} <input type="number" value={pDays} onChange={(e) => setPDays(e.target.value)} /></label>
            <label>{fa ? 'قیمت (کوچک‌ترین واحد)' : 'Price (minor units)'} <input type="number" value={pPrice} onChange={(e) => setPPrice(e.target.value)} /></label>
            <button className="btn-primary" type="submit">{fa ? 'ذخیره پلن' : 'Save Plan'}</button>
          </form>

          <form className="card" onSubmit={async (e) => {
            e.preventDefault();
            try {
              const r = await api('/api/v1/admin/resellers', {
                method: 'POST', headers: headersJson,
                body: JSON.stringify({ username: rUser, password: rPass, max_clients: Number(rMaxClients) || 0 }),
              });
              setCreatedReseller(`${window.location.origin}${r.login_path} (ID: ${r.id})`);
              setRUser(''); setRPass('');
            } catch (e: any) { setErr(e.message); }
          }}>
            <strong>{fa ? 'ساخت نماینده' : 'Create Reseller'}</strong>
            <label>{fa ? 'نام کاربری' : 'Username'} <input value={rUser} onChange={(e) => setRUser(e.target.value)} required /></label>
            <label>{fa ? 'رمز عبور' : 'Password'} <input value={rPass} onChange={(e) => setRPass(e.target.value)} required /></label>
            <label>{fa ? 'سقف کلاینت (0=نامحدود)' : 'Max Clients'} <input type="number" value={rMaxClients} onChange={(e) => setRMaxClients(e.target.value)} /></label>
            <button className="btn-primary" type="submit">{fa ? 'ساخت نماینده' : 'Create Reseller'}</button>
            {createdReseller && <div className="alert-ok mono">{createdReseller}</div>}
          </form>

          <form className="card" onSubmit={async (e) => {
            e.preventDefault();
            try {
              const d = await api(`/api/v1/admin/resellers/${balResellerId}/balance`, {
                method: 'POST', headers: headersJson,
                body: JSON.stringify({ delta_minor: Number(balDelta), reason: balReason }),
              });
              setMsg(`Balance: ${d.balance_minor}`);
            } catch (e: any) { setErr(e.message); }
          }}>
            <strong>{fa ? 'تنظیم موجودی نماینده' : 'Adjust Reseller Balance'}</strong>
            <label>Reseller ID <input type="number" value={balResellerId} onChange={(e) => setBalResellerId(e.target.value)} required /></label>
            <label>Delta (+/- minor units) <input type="number" value={balDelta} onChange={(e) => setBalDelta(e.target.value)} required /></label>
            <label>Reason <input value={balReason} onChange={(e) => setBalReason(e.target.value)} required /></label>
            <button className="btn-primary" type="submit">{fa ? 'اعمال موجودی' : 'Apply'}</button>
          </form>
        </div>
      )}

      {tab === 'api' && (
        <div className="grid">
          <form className="card" onSubmit={async (e) => {
            e.preventDefault();
            try {
              const d = await api('/api/v1/tokens', {
                method: 'POST', headers: headersJson,
                body: JSON.stringify({
                  name: tokName,
                  scopes: tokScopes.split(',').map((s) => s.trim()).filter(Boolean),
                  ip_allowlist: tokIps.split(',').map((s) => s.trim()).filter(Boolean),
                }),
              });
              setCreatedToken(d.token);
            } catch (e: any) { setErr(e.message); }
          }}>
            <strong>{fa ? 'ساخت توکن API ربات' : 'Create API Bearer Token'}</strong>
            <label>Name <input value={tokName} onChange={(e) => setTokName(e.target.value)} required /></label>
            <label>Scopes <input value={tokScopes} onChange={(e) => setTokScopes(e.target.value)} /></label>
            <label>IP Allowlist (comma-separated) <input value={tokIps} onChange={(e) => setTokIps(e.target.value)} /></label>
            <button className="btn-primary" type="submit">{fa ? 'ساخت توکن' : 'Create Token'}</button>
            {createdToken && <div className="alert-ok mono">{createdToken}</div>}
            <a className="btn-secondary" href="/api/v1/docs" target="_blank" rel="noreferrer">OpenAPI / Swagger UI</a>
          </form>

          <form className="card" onSubmit={async (e) => {
            e.preventDefault();
            try {
              await api('/api/v1/webhooks', {
                method: 'POST', headers: headersJson,
                body: JSON.stringify({
                  url: whUrl, secret: whSecret,
                  events: ['client.created', 'client.limited', 'client.expired', 'wallet.topup', 'purchase.completed'],
                }),
              });
              setMsg(fa ? 'وب‌هوک ثبت شد.' : 'Webhook registered.');
            } catch (e: any) { setErr(e.message); }
          }}>
            <strong>{fa ? 'ثبت Webhook (HMAC-SHA256)' : 'Register Webhook'}</strong>
            <label>URL <input value={whUrl} onChange={(e) => setWhUrl(e.target.value)} required /></label>
            <label>Secret <input value={whSecret} onChange={(e) => setWhSecret(e.target.value)} required /></label>
            <button className="btn-primary" type="submit">{fa ? 'ثبت' : 'Save'}</button>
          </form>
        </div>
      )}

      {tab === 'import' && (
        <div className="card">
          <form onSubmit={handleDryRun} className="card" style={{ margin: 0 }}>
            <strong>{fa ? 'ایمپورت بک‌آپ (Dry-Run و سپس تأیید)' : 'Import Backup (Dry-Run & Confirm)'}</strong>
            <label>{fa ? 'منبع بک‌آپ' : 'Source'}
              <select value={impSource} onChange={(e) => setImpSource(e.target.value as '3xui' | 'pasarguard')}>
                <option value="3xui">3x-ui (x-ui.db)</option>
                <option value="pasarguard">PasarGuard (.zip)</option>
              </select>
            </label>
            <input type="file" onChange={(e) => setImpFile(e.target.files?.[0] || null)} required />
            <button className="btn-primary" type="submit">{fa ? 'بررسی اولیه (Dry-Run)' : 'Run Dry-Run'}</button>
          </form>
          {dryRunRes && (
            <div className="card">
              <pre className="mono">{JSON.stringify(dryRunRes.report, null, 2)}</pre>
              <button className="btn-primary" onClick={handleConfirmImport}>{fa ? 'تأیید و اجرای ایمپورت' : 'Confirm Import'}</button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
