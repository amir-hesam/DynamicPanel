import React, { useState } from 'react';
import { Lang } from './i18n';

export function ResellerPortal({ slug, lang }: { slug: string; lang: Lang }) {
  const fa = lang === 'fa';
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [session, setSession] = useState<{ reseller_id: number; username: string; balance_minor: number; csrf_token: string } | null>(null);
  const [clients, setClients] = useState<any[]>([]);
  const [err, setErr] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);

  // Purchase
  const [planId, setPlanId] = useState('1');
  const [cUser, setCUser] = useState('');
  const [cPass, setCPass] = useState('');

  // TON Invoice
  const [tonNano, setTonNano] = useState('1000000000');
  const [tonWallet, setTonWallet] = useState('');
  const [invoice, setInvoice] = useState<any>(null);

  // Branding
  const [brandName, setBrandName] = useState('');
  const [primaryColor, setPrimaryColor] = useState('#2563eb');
  const [supportUrl, setSupportUrl] = useState('');

  async function handleLogin(e: React.FormEvent) {
    e.preventDefault();
    setErr(null);
    const r = await fetch('/api/v1/reseller/login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ slug, username, password }),
    });
    const d = await r.json();
    if (!r.ok) { setErr(d?.error?.message || 'Login failed'); return; }
    setSession(d);
    const cl = await fetch('/api/v1/reseller/clients').then((x) => x.json());
    setClients(cl.clients || []);
  }

  if (!session) {
    return (
      <form className="card" style={{ maxWidth: 420, margin: '40px auto' }} onSubmit={handleLogin}>
        <h2>{fa ? 'ورود نماینده' : 'Reseller Sign In'}</h2>
        {err && <div className="alert-error">{err}</div>}
        <label>{fa ? 'نام کاربری' : 'Username'} <input value={username} onChange={(e) => setUsername(e.target.value)} required /></label>
        <label>{fa ? 'رمز عبور' : 'Password'} <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} required /></label>
        <button className="pri" type="submit" style={{ marginTop: 12 }}>{fa ? 'ورود' : 'Sign In'}</button>
      </form>
    );
  }

  const hdrs = { 'Content-Type': 'application/json', 'X-CSRF-Token': session.csrf_token };

  return (
    <div>
      {err && <div className="alert-error">{err}</div>}
      {msg && <div className="alert-ok">{msg}</div>}
      <div className="card" style={{ marginBottom: 14 }}>
        <div className="sub">{session.username}</div>
        <div className="num">{fa ? 'موجودی:' : 'Balance:'} {session.balance_minor}</div>
      </div>

      <div className="g3" style={{ marginBottom: 14 }}>
        <form className="card" onSubmit={async (e) => {
          e.preventDefault(); setErr(null); setMsg(null);
          const r = await fetch('/api/v1/reseller/clients/purchase', {
            method: 'POST', headers: hdrs,
            body: JSON.stringify({ plan_id: Number(planId), username: cUser, password: cPass }),
          });
          const d = await r.json();
          if (!r.ok) { setErr(d?.error?.message || 'Purchase failed'); return; }
          setSession({ ...session, balance_minor: d.balance_minor });
          setMsg(fa ? 'کلاینت با موفقیت خریداری شد.' : 'Client purchased.');
          const cl = await fetch('/api/v1/reseller/clients').then((x) => x.json());
          setClients(cl.clients || []);
        }}>
          <strong>{fa ? 'خرید پلن و ساخت کلاینت' : 'Purchase Client'}</strong>
          <label>Plan ID <input type="number" value={planId} onChange={(e) => setPlanId(e.target.value)} required /></label>
          <label>Username <input value={cUser} onChange={(e) => setCUser(e.target.value)} required /></label>
          <label>Password <input value={cPass} onChange={(e) => setCPass(e.target.value)} required /></label>
          <button className="pri" type="submit" style={{ marginTop: 10 }}>{fa ? 'خرید' : 'Buy'}</button>
        </form>

        <form className="card" onSubmit={async (e) => {
          e.preventDefault(); setErr(null);
          const r = await fetch('/api/v1/reseller/wallet/invoices', {
            method: 'POST', headers: hdrs,
            body: JSON.stringify({ amount_nanoton: Number(tonNano), wallet_address: tonWallet }),
          });
          const d = await r.json();
          if (!r.ok) { setErr(d?.error?.message || 'Invoice failed'); return; }
          setInvoice(d);
        }}>
          <strong>{fa ? 'شارژ کیف پول با TON' : 'TON Wallet Topup'}</strong>
          <label>Amount (NanoTON) <input type="number" value={tonNano} onChange={(e) => setTonNano(e.target.value)} required /></label>
          <label>Wallet Address <input value={tonWallet} onChange={(e) => setTonWallet(e.target.value)} required /></label>
          <button className="pri" type="submit" style={{ marginTop: 10 }}>{fa ? 'ساخت فاکتور' : 'Create Invoice'}</button>
          {invoice && (
            <div className="alert-ok mono">
              <div>Memo: {invoice.memo}</div>
              <a href={invoice.tonkeeper_link} target="_blank" rel="noreferrer">Tonkeeper</a>
            </div>
          )}
        </form>

        <form className="card" onSubmit={async (e) => {
          e.preventDefault(); setErr(null);
          const r = await fetch('/api/v1/reseller/branding', {
            method: 'POST', headers: hdrs,
            body: JSON.stringify({ brand_name: brandName, primary_color: primaryColor, support_url: supportUrl }),
          });
          if (r.ok) setMsg(fa ? 'برندینگ ذخیره شد.' : 'Branding saved.');
        }}>
          <strong>{fa ? 'تنظیمات برند و تم اپ' : 'Branding & App Theme'}</strong>
          <label>{fa ? 'نام برند' : 'Brand Name'} <input value={brandName} onChange={(e) => setBrandName(e.target.value)} required /></label>
          <label>{fa ? 'رنگ اصلی' : 'Primary Color'} <input value={primaryColor} onChange={(e) => setPrimaryColor(e.target.value)} /></label>
          <label>{fa ? 'لینک پشتیبانی' : 'Support URL'} <input value={supportUrl} onChange={(e) => setSupportUrl(e.target.value)} /></label>
          <button className="pri" type="submit" style={{ marginTop: 10 }}>{fa ? 'ذخیره' : 'Save'}</button>
        </form>
      </div>

      <div className="card">
        <strong>{fa ? 'کلاینت‌های من' : 'My Clients'}</strong>
        <div className="scroll" style={{ marginTop: 10 }}>
        <table>
          <thead><tr><th>User</th><th>Status</th><th>Sub</th></tr></thead>
          <tbody>
            {clients.map((c) => (
              <tr key={c.id}>
                <td>{c.username}</td><td>{c.status}</td>
                <td><a className="mono" href={`/s/${c.sub_token}`} target="_blank" rel="noreferrer">/s/{c.sub_token.slice(0, 8)}…</a></td>
              </tr>
            ))}
          </tbody>
        </table>
        </div>
      </div>
    </div>
  );
}
