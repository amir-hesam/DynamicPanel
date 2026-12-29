import { useState } from 'react';
import { Lang } from './i18n';

interface Props {
  lang: Lang;
  csrf: string;
  inbounds: any[];
  onClose: () => void;
  onSaved: () => void;
  onToast: (msg: string) => void;
  onError: (msg: string) => void;
}

const randStr = (len = 8) => Array.from(crypto.getRandomValues(new Uint8Array(len)), (b) => b.toString(36)).join('').slice(0, len);
const randUuid = () => crypto.randomUUID ? crypto.randomUUID() : `${randStr(8)}-${randStr(4)}-4${randStr(3)}-a${randStr(3)}-${randStr(12)}`;

export function ClientModal({ lang, csrf, inbounds, onClose, onSaved, onToast, onError }: Props) {
  const fa = lang === 'fa';
  const [tab, setTab] = useState<'basics' | 'credentials' | 'links'>('basics');

  // Basics
  const [email, setEmail] = useState(`user_${randStr(6)}`);
  const [quotaGb, setQuotaGb] = useState<number>(0);
  const [ipLimit, setIpLimit] = useState<number>(0);
  const [hwidLimit, setHwidLimit] = useState<number>(0);
  const [startAfterFirst, setStartAfterFirst] = useState<boolean>(false);
  const [expiry, setExpiry] = useState<string>('');
  const [durationDays, setDurationDays] = useState<number>(30);
  const [trafficReset, setTrafficReset] = useState<string>('none');
  const [autoRenew, setAutoRenew] = useState<'disabled' | 'fixed' | 'weekly' | 'monthly'>('disabled');
  const [renewDays, setRenewDays] = useState<number>(30);
  const [renewWeekday, setRenewWeekday] = useState<string>('Monday');
  const [renewDay, setRenewDay] = useState<number>(1);
  const [maxRenewals, setMaxRenewals] = useState<number>(0);
  const [comment, setComment] = useState<string>('');
  const [group, setGroup] = useState<string>('');
  const [hostOverride, setHostOverride] = useState<string>('default');
  const [tgId, setTgId] = useState<number>(0);
  const [attachedInbounds, setAttachedInbounds] = useState<number[]>(inbounds.map((i) => i.id));
  const [enabled, setEnabled] = useState<boolean>(true);

  // Credentials
  const [uuid, setUuid] = useState<string>(randUuid());
  const [password, setPassword] = useState<string>(randStr(12));
  const [subId, setSubId] = useState<string>(randStr(16));
  const [hysteriaAuth, setHysteriaAuth] = useState<string>(randStr(16));

  // Links
  const [extLinks, setExtLinks] = useState<{ enabled: boolean; url: string; remark: string; expiry: string }[]>([]);
  const [extSubs, setExtSubs] = useState<{ enabled: boolean; url: string; remark: string; prefix: string; expiry: string }[]>([]);

  async function handleCreate() {
    try {
      const meta = {
        hwidLimit, autoRenew, renewDays, renewWeekday, renewDay, maxRenewals,
        group, hostOverride, tgId, attachedInbounds, extLinks, extSubs, enabled,
      };
      const noteText = comment ? `${comment} | ${JSON.stringify(meta)}` : JSON.stringify(meta);
      const body: Record<string, any> = {
        username: email.trim(),
        password,
        quota_bytes: Math.round(quotaGb * 1024 * 1024 * 1024),
        device_limit: ipLimit,
        reset_period: trafficReset,
        on_hold: startAfterFirst,
        hold_duration_secs: startAfterFirst ? durationDays * 86400 : null,
        expires_at: !startAfterFirst && expiry ? new Date(expiry).toISOString() : null,
        note: noteText,
        uuid,
        sub_token: subId,
        hysteria_auth: hysteriaAuth,
      };
      const r = await fetch('/api/v1/clients', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': csrf },
        body: JSON.stringify(body),
      });
      const d = await r.json();
      if (!r.ok) throw new Error(d?.error?.message || 'Failed to create client');
      onToast(fa ? 'کلاینت با موفقیت ساخته شد' : 'Client created');
      onSaved();
      onClose();
    } catch (e: any) {
      onError(e.message);
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-box wide" onClick={(e) => e.stopPropagation()}>
        <div className="sec-title">
          <h2 style={{ margin: 0, fontSize: 18 }}>{fa ? 'افزودن کلاینت جدید' : 'Add Client'}</h2>
          <button type="button" className="act" onClick={onClose}>✕</button>
        </div>

        <div className="tabs">
          <button type="button" className={`tab ${tab === 'basics' ? 'on' : ''}`} onClick={() => setTab('basics')}>{fa ? 'پایه' : 'Basics'}</button>
          <button type="button" className={`tab ${tab === 'credentials' ? 'on' : ''}`} onClick={() => setTab('credentials')}>{fa ? 'اطلاعات اتصال' : 'Credentials'}</button>
          <button type="button" className={`tab ${tab === 'links' ? 'on' : ''}`} onClick={() => setTab('links')}>{fa ? 'لینک‌های خارجی' : 'Links'}</button>
        </div>

        {tab === 'basics' && (
          <div className="sub-box">
            <div className="grid">
              <label>{fa ? 'نام / ایمیل کلاینت' : 'Email'}
                <div className="inline-row">
                  <input value={email} onChange={(e) => setEmail(e.target.value)} required />
                  <button type="button" onClick={() => setEmail(`user_${randStr(6)}`)}>↻</button>
                </div>
              </label>
              <label>{fa ? 'محدودیت حجم (GB)' : 'Traffic Limit (GB)'}
                <input type="number" value={quotaGb} onChange={(e) => setQuotaGb(Number(e.target.value))} />
              </label>
              <label>{fa ? 'محدودیت IP' : 'IP Limit'}
                <input type="number" value={ipLimit} onChange={(e) => setIpLimit(Number(e.target.value))} />
              </label>
              <label>{fa ? 'محدودیت HWID' : 'HWID Limit'}
                <input type="number" value={hwidLimit} onChange={(e) => setHwidLimit(Number(e.target.value))} />
              </label>
              {startAfterFirst ? (
                <label>{fa ? 'مدت پس از اولین اتصال (روز)' : 'Duration (days)'}
                  <input type="number" value={durationDays} onChange={(e) => setDurationDays(Number(e.target.value))} />
                </label>
              ) : (
                <label>{fa ? 'تاریخ انقضا' : 'Expiry'}
                  <input type="datetime-local" value={expiry} onChange={(e) => setExpiry(e.target.value)} />
                </label>
              )}
              <label>{fa ? 'ریست ترافیک' : 'Traffic Reset'}
                <select value={trafficReset} onChange={(e) => setTrafficReset(e.target.value)}>
                  <option value="none">Never</option>
                  <option value="hourly">Hourly</option>
                  <option value="daily">Daily</option>
                  <option value="weekly">Weekly</option>
                  <option value="monthly">Monthly</option>
                </select>
              </label>
              <label>{fa ? 'تمدید خودکار' : 'Auto renewal'}
                <select value={autoRenew} onChange={(e) => setAutoRenew(e.target.value as any)}>
                  <option value="disabled">Disabled</option>
                  <option value="fixed">Fixed interval (days)</option>
                  <option value="weekly">Calendar weekly</option>
                  <option value="monthly">Calendar monthly</option>
                </select>
              </label>
              {autoRenew === 'fixed' && (
                <>
                  <label>Auto Renew (days)<input type="number" value={renewDays} onChange={(e) => setRenewDays(Number(e.target.value))} /></label>
                  <label>Max renewals<input type="number" value={maxRenewals} onChange={(e) => setMaxRenewals(Number(e.target.value))} /></label>
                </>
              )}
              {autoRenew === 'weekly' && (
                <>
                  <label>Renew on weekday
                    <select value={renewWeekday} onChange={(e) => setRenewWeekday(e.target.value)}>
                      {['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'].map((d) => <option key={d} value={d}>{d}</option>)}
                    </select>
                  </label>
                  <label>Max renewals<input type="number" value={maxRenewals} onChange={(e) => setMaxRenewals(Number(e.target.value))} /></label>
                </>
              )}
              {autoRenew === 'monthly' && (
                <>
                  <label>Renew on day<input type="number" min={1} max={31} value={renewDay} onChange={(e) => setRenewDay(Number(e.target.value))} /></label>
                  <label>Max renewals<input type="number" value={maxRenewals} onChange={(e) => setMaxRenewals(Number(e.target.value))} /></label>
                </>
              )}
              <label>{fa ? 'توضیحات (Comment)' : 'Comment'}<input value={comment} onChange={(e) => setComment(e.target.value)} /></label>
              <label>{fa ? 'گروه (Group)' : 'Group'}<input value={group} onChange={(e) => setGroup(e.target.value)} placeholder="e.g. customer-a" /></label>
              <label>Host Rule Override
                <select value={hostOverride} onChange={(e) => setHostOverride(e.target.value)}>
                  <option value="default">Default (inbound rule)</option>
                </select>
              </label>
              <label>Telegram user ID<input type="number" value={tgId} onChange={(e) => setTgId(Number(e.target.value))} /></label>
            </div>

            <label className="sw"><span>{fa ? 'شروع پس از اولین استفاده (On-Hold)' : 'Start After First Use'}</span><input type="checkbox" checked={startAfterFirst} onChange={(e) => setStartAfterFirst(e.target.checked)} /></label>
            <label className="sw"><span>{fa ? 'فعال (Enabled)' : 'Enabled'}</span><input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} /></label>

            <div className="sub-box">
              <div className="sec-title">
                <span>{fa ? 'اینباندهای متصل (Attached inbounds)' : 'Attached inbounds'}</span>
                <div className="row">
                  <button type="button" onClick={() => setAttachedInbounds(inbounds.map((i) => i.id))}>Select all</button>
                  <button type="button" onClick={() => setAttachedInbounds([])}>Clear all</button>
                </div>
              </div>
              <div className="chips">
                {inbounds.map((ib) => (
                  <button
                    key={ib.id}
                    type="button"
                    className={`chip ${attachedInbounds.includes(ib.id) ? 'on' : ''}`}
                    onClick={() => setAttachedInbounds(attachedInbounds.includes(ib.id) ? attachedInbounds.filter((x) => x !== ib.id) : [...attachedInbounds, ib.id])}
                  >
                    {ib.tag} ({ib.protocol}:{ib.port})
                  </button>
                ))}
              </div>
            </div>
          </div>
        )}

        {tab === 'credentials' && (
          <div className="sub-box">
            <div className="grid">
              <label>UUID
                <div className="inline-row">
                  <input value={uuid} onChange={(e) => setUuid(e.target.value)} />
                  <button type="button" onClick={() => setUuid(randUuid())}>Regenerate</button>
                </div>
              </label>
              <label>Password
                <div className="inline-row">
                  <input value={password} onChange={(e) => setPassword(e.target.value)} />
                  <button type="button" onClick={() => setPassword(randStr(12))}>Regenerate</button>
                </div>
              </label>
              <label>Subscription ID
                <div className="inline-row">
                  <input value={subId} onChange={(e) => setSubId(e.target.value)} />
                  <button type="button" onClick={() => setSubId(randStr(16))}>Regenerate</button>
                </div>
              </label>
              <label>Hysteria Auth
                <div className="inline-row">
                  <input value={hysteriaAuth} onChange={(e) => setHysteriaAuth(e.target.value)} />
                  <button type="button" onClick={() => setHysteriaAuth(randStr(16))}>Regenerate</button>
                </div>
              </label>
            </div>
          </div>
        )}

        {tab === 'links' && (
          <div className="sub-box">
            <div className="sec-title">
              <span>External Links</span>
              <button type="button" onClick={() => setExtLinks([...extLinks, { enabled: true, url: '', remark: '', expiry: '' }])}>+ Add External Link</button>
            </div>
            {extLinks.map((l, i) => (
              <div key={i} className="inline-row">
                <input type="checkbox" checked={l.enabled} onChange={(e) => { const n = [...extLinks]; n[i].enabled = e.target.checked; setExtLinks(n); }} />
                <input value={l.url} placeholder="vless:// · vmess:// · trojan:// · ss:// · hysteria2:// · wireguard://" onChange={(e) => { const n = [...extLinks]; n[i].url = e.target.value; setExtLinks(n); }} />
                <input value={l.remark} placeholder="Remark" onChange={(e) => { const n = [...extLinks]; n[i].remark = e.target.value; setExtLinks(n); }} />
                <input value={l.expiry} placeholder="Expiry" onChange={(e) => { const n = [...extLinks]; n[i].expiry = e.target.value; setExtLinks(n); }} />
                <button type="button" className="act del" onClick={() => setExtLinks(extLinks.filter((_, idx) => idx !== i))}>✕</button>
              </div>
            ))}

            <div className="sec-title" style={{ marginTop: 10 }}>
              <span>External Subscriptions</span>
              <button type="button" onClick={() => setExtSubs([...extSubs, { enabled: true, url: '', remark: '', prefix: '', expiry: '' }])}>+ Add External Subscription</button>
            </div>
            {extSubs.map((s, i) => (
              <div key={i} className="inline-row">
                <input type="checkbox" checked={s.enabled} onChange={(e) => { const n = [...extSubs]; n[i].enabled = e.target.checked; setExtSubs(n); }} />
                <input value={s.url} placeholder="https://provider.example/sub/..." onChange={(e) => { const n = [...extSubs]; n[i].url = e.target.value; setExtSubs(n); }} />
                <input value={s.remark} placeholder="Remark" onChange={(e) => { const n = [...extSubs]; n[i].remark = e.target.value; setExtSubs(n); }} />
                <input value={s.prefix} placeholder="Name prefix" onChange={(e) => { const n = [...extSubs]; n[i].prefix = e.target.value; setExtSubs(n); }} />
                <button type="button" className="act del" onClick={() => setExtSubs(extSubs.filter((_, idx) => idx !== i))}>✕</button>
              </div>
            ))}
          </div>
        )}

        <div className="row" style={{ justifyContent: 'flex-end', marginTop: 8 }}>
          <button type="button" onClick={onClose}>{fa ? 'لغو' : 'Cancel'}</button>
          <button type="button" className="pri" onClick={handleCreate}>{fa ? 'ساخت کلاینت' : 'Create'}</button>
        </div>
      </div>
    </div>
  );
}
