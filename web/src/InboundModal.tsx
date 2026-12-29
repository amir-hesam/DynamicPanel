import { useEffect, useMemo, useState } from 'react';
import { Lang } from './i18n';

export type InboundProtocol =
  | 'vless' | 'vmess' | 'trojan' | 'shadowsocks' | 'wireguard'
  | 'hysteria' | 'http' | 'mixed' | 'tunnel' | 'tun'
  | 'mtproto' | 'amneziawg' | 'tuic' | 'masque';

export type Transmission = 'raw' | 'kcp' | 'ws' | 'grpc' | 'httpupgrade' | 'xhttp' | 'xdrive';
export type SecurityType = 'none' | 'tls' | 'reality';
type TabKey = 'basics' | 'protocol' | 'stream' | 'security' | 'sniffing' | 'advanced';

interface Props {
  lang: Lang;
  csrf: string;
  initial?: any | null; // null = create, object = edit/clone
  isClone?: boolean;
  existingInbounds: any[];
  onClose: () => void;
  onSaved: () => void;
  onToast: (msg: string) => void;
  onError: (msg: string) => void;
}

const PROTOCOLS: InboundProtocol[] = [
  'vless', 'vmess', 'trojan', 'shadowsocks', 'wireguard',
  'hysteria', 'http', 'mixed', 'tunnel', 'tun',
  'mtproto', 'amneziawg', 'tuic', 'masque',
];

const SS_METHODS = [
  '2022-blake3-aes-256-gcm', '2022-blake3-aes-128-gcm',
  'aes-256-gcm', 'chacha20-poly1305', 'chacha20-ietf-poly1305', 'xchacha20-ietf-poly1305',
];

const UTLS_LIST = [
  'none', 'chrome', 'firefox', 'safari', 'ios', 'android',
  'edge', '360', 'qq', 'random', 'randomized', 'randomizednoalpn', 'unsafe',
];

const CIPHERS = [
  'Auto', 'semi-python', 'real-firefox',
  'TLS_AES_128_GCM_SHA256', 'TLS_AES_256_GCM_SHA384', 'TLS_CHACHA20_POLY1305_SHA256',
  'TLS_ECDHE_ECDSA_WITH_AES_128_CBC_SHA', 'TLS_ECDHE_ECDSA_WITH_AES_256_CBC_SHA',
  'TLS_ECDHE_RSA_WITH_AES_128_CBC_SHA', 'TLS_ECDHE_RSA_WITH_AES_256_CBC_SHA',
  'TLS_ECDHE_ECDSA_WITH_AES_128_GCM_SHA256', 'TLS_ECDHE_ECDSA_WITH_AES_256_GCM_SHA384',
  'TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256', 'TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384',
  'TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256', 'TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256',
];

const ECH_PRESETS = [
  'cloudflare-ech.com+https://dns.alidns.com/dns-query',
  'cloudflare-ech.com+https://doh.pub/dns-query',
  'cloudflare-ech.com+https://dns.google/dns-query',
  'cloudflare-ech.com+https://cloudflare-dns.com/dns-query',
  'cloudflare-ech.com+https://dns.quad9.net/dns-query',
  'cloudflare-ech.com+https://dns.nextdns.io',
  'Custom combination...',
];

const randHex = (n = 8) => Array.from(crypto.getRandomValues(new Uint8Array(n)), (b) => b.toString(16).padStart(2, '0')).join('');
const randB64 = (n = 32) => btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(n))));

function tabsForProtocol(p: InboundProtocol): TabKey[] {
  if (['http', 'mixed', 'tun'].includes(p)) return ['basics', 'protocol', 'sniffing', 'advanced'];
  if (['amneziawg', 'tuic', 'mtproto'].includes(p)) return ['basics', 'protocol', 'advanced'];
  if (['wireguard', 'tunnel'].includes(p)) return ['basics', 'protocol', 'stream', 'sniffing', 'advanced'];
  return ['basics', 'protocol', 'stream', 'security', 'sniffing', 'advanced'];
}

export function InboundModal({ lang, csrf, initial, isClone, existingInbounds, onClose, onSaved, onToast, onError }: Props) {
  const fa = lang === 'fa';
  const isEdit = Boolean(initial && !isClone);

  const parsedInit = useMemo(() => {
    if (!initial) return {};
    try { return JSON.parse(initial.raw_config || initial.settings_json || '{}'); } catch { return {}; }
  }, [initial]);

  const initStream = parsedInit.streamSettings || {};
  const initSettings = parsedInit.settings || {};
  const initSniff = parsedInit.sniffing || {};
  const initTls = initStream.tlsSettings || {};
  const initReality = initStream.realitySettings || {};
  const initSock = initStream.sockopt || {};
  const initMeta = parsedInit._meta || {};

  const [tab, setTab] = useState<TabKey>('basics');
  const [advSec, setAdvSec] = useState<'all' | 'settings' | 'stream' | 'sniffing'>('all');
  const [manualJson, setManualJson] = useState<string | null>(null);

  // Basics
  const [enabled, setEnabled] = useState<boolean>(initial ? Boolean(initial.enabled) : true);
  const [remark, setRemark] = useState<string>(initial ? (isClone ? `${initial.tag}-copy` : initial.tag) : 'vless-reality');
  const [core, setCore] = useState<string>(initial?.core || 'xray');
  const [protocol, setProtocol] = useState<InboundProtocol>((initial?.protocol as InboundProtocol) || 'vless');
  const [listen, setListen] = useState<string>(initial?.listen || '');
  const [shareStrategy, setShareStrategy] = useState<'listen' | 'custom'>(initMeta.shareStrategy || 'listen');
  const [customShareAddr, setCustomShareAddr] = useState<string>(initMeta.customShareAddr || '');
  const [subSort, setSubSort] = useState<number>(initMeta.subSort ?? 1);
  const [excludeSub, setExcludeSub] = useState<boolean>(Boolean(initMeta.excludeSub));
  const [disableXtlsFlow, setDisableXtlsFlow] = useState<boolean>(Boolean(initMeta.disableXtlsFlow));
  const [port, setPort] = useState<number>(initial?.port || 443);
  const [totalFlowGb, setTotalFlowGb] = useState<number>(initMeta.totalFlowGb ?? 0);
  const [trafficReset, setTrafficReset] = useState<string>(initMeta.trafficReset || 'never');
  const [duration, setDuration] = useState<string>(initMeta.duration || '');

  // Protocol-specific
  const [vlessDecryption, setVlessDecryption] = useState<string>(initSettings.decryption || 'none');
  const [vlessEncryption, setVlessEncryption] = useState<string>(initSettings.encryption || 'none');
  const [vlessKeyAlgo, setVlessKeyAlgo] = useState<string>('X25519 (native)');
  const [vlessGenKey, setVlessGenKey] = useState<string>('');
  const [visionSeed, setVisionSeed] = useState<[number, number, number, number]>(initSettings.testseed || [900, 500, 900, 256]);
  const [fallbacks, setFallbacks] = useState<any[]>(initSettings.fallbacks || []);

  // Shadowsocks
  const [ssMethod, setSsMethod] = useState<string>(initSettings.method || '2022-blake3-aes-256-gcm');
  const [ssPassword, setSsPassword] = useState<string>(initSettings.password || randB64(24));
  const [ssNetwork, setSsNetwork] = useState<string>(initSettings.network || 'tcp,udp');
  const [ssIvCheck, setSsIvCheck] = useState<boolean>(Boolean(initSettings.ivCheck));

  // WireGuard / AmneziaWG
  const [wgSecret, setWgSecret] = useState<string>(initSettings.secretKey || '');
  const [wgPublic, setWgPublic] = useState<string>(initSettings.publicKey || '');
  const [wgSubnet, setWgSubnet] = useState<string>(initSettings.subnet || (protocol === 'amneziawg' ? '10.8.1.0' : '10.0.0.0'));
  const [wgCidr, setWgCidr] = useState<number>(initSettings.subnetCidr ?? 24);
  const [wgMtu, setWgMtu] = useState<number>(initSettings.mtu ?? 1420);
  const [wgDns, setWgDns] = useState<string>(initSettings.dns || '1.1.1.1, 1.0.0.1');
  const [wgNoKernel, setWgNoKernel] = useState<boolean>(Boolean(initSettings.noKernelTun));
  const [awgExtIf, setAwgExtIf] = useState<string>(initSettings.extIf || '');
  const [awgIpv6, setAwgIpv6] = useState<boolean>(Boolean(initSettings.enableIpv6));
  const [awgIpv6Sub, setAwgIpv6Sub] = useState<string>(initSettings.ipv6Subnet || 'fd86:ea04:1115::/64');
  const [awgObfs, setAwgObfs] = useState<Record<string, any>>(initSettings.obfs || {
    Jc: 4, Jmin: 40, Jmax: 70, S1: 0, S2: 0, S3: 0, S4: 0,
    H1: 1, H2: 2, H3: 3, H4: 4, I1: '', I2: '', I3: '', I4: '', I5: '',
    HeaderProtectionKey: '', ContentPaddingAddition: 0,
    RekeyAfterTime: 120, RekeyTimeout: 5, RejectAfterTime: 180, KeepaliveTimeout: 10,
    MaxHandshakeAttempts: 15, RandomTrailers: true, DisableCookies: true,
  });

  // HTTP / Mixed
  const [accounts, setAccounts] = useState<{ user: string; pass: string }[]>(initSettings.accounts || []);
  const [allowTransparent, setAllowTransparent] = useState<boolean>(Boolean(initSettings.allowTransparent));
  const [mixedAuth, setMixedAuth] = useState<string>(initSettings.auth || 'password');
  const [mixedUdp, setMixedUdp] = useState<boolean>(initSettings.udp ?? true);

  // Tunnel (Dokodemo)
  const [tunAddr, setTunAddr] = useState<string>(initSettings.address || '');
  const [tunPort, setTunPort] = useState<number>(initSettings.port ?? 0);
  const [tunNet, setTunNet] = useState<string>(initSettings.network || 'tcp,udp');
  const [tunFollow, setTunFollow] = useState<boolean>(Boolean(initSettings.followRedirect));
  const [portMap, setPortMap] = useState<{ key: string; val: string }[]>(initSettings.portMap || []);

  // TUN
  const [tunIfName, setTunIfName] = useState<string>(initSettings.name || 'xray0');
  const [tunAdapter, setTunAdapter] = useState<string>(initSettings.adapter || '');
  const [tunMtu, setTunMtu] = useState<number>(initSettings.MTU ?? 1500);
  const [tunUserLevel, setTunUserLevel] = useState<number>(initSettings.userLevel ?? 0);
  const [tunAutoOut, setTunAutoOut] = useState<string>(initSettings.autoOutboundsInterface || 'auto');
  const [tunSysDns, setTunSysDns] = useState<boolean>(Boolean(initSettings.systemDns));
  const [tunBlockLeaks, setTunBlockLeaks] = useState<string>(initSettings.blockLeaks || 'all');

  // MTProto
  const [mtpSni, setMtpSni] = useState<string>(initSettings.fakeTlsSni || 'www.cloudflare.com');
  const [mtpFrontIp, setMtpFrontIp] = useState<string>(initSettings.frontIp || '');
  const [mtpFrontPort, setMtpFrontPort] = useState<number>(initSettings.frontPort ?? 443);
  const [mtpFrontProxy, setMtpFrontProxy] = useState<boolean>(Boolean(initSettings.frontProxy));
  const [mtpAcceptProxy, setMtpAcceptProxy] = useState<boolean>(Boolean(initSettings.acceptProxy));
  const [mtpIpPref, setMtpIpPref] = useState<string>(initSettings.ipPref || 'prefer-ipv6');
  const [mtpDebug, setMtpDebug] = useState<boolean>(Boolean(initSettings.debug));
  const [mtpMaxConn, setMtpMaxConn] = useState<number>(initSettings.maxConn ?? 0);
  const [mtpMaxHand, setMtpMaxHand] = useState<number>(initSettings.maxHandshakes ?? 0);
  const [mtpRouteXray, setMtpRouteXray] = useState<boolean>(Boolean(initSettings.routeXray));
  const [mtpPub4, setMtpPub4] = useState<string>(initSettings.pub4 || '');
  const [mtpPub6, setMtpPub6] = useState<string>(initSettings.pub6 || '');

  // TUIC
  const [tuicPubKey, setTuicPubKey] = useState<string>(initSettings.certificate || '/root/cert.pem');
  const [tuicPrivKey, setTuicPrivKey] = useState<string>(initSettings.privateKey || '/root/privkey.pem');
  const [tuicCong, setTuicCong] = useState<string>(initSettings.congestionControl || 'bbr');
  const [tuicAlpn, setTuicAlpn] = useState<string[]>(initSettings.alpn || ['h3', 'spdy/3.1']);
  const [tuicSni, setTuicSni] = useState<string>(initSettings.sni || '');
  const [tuicUdpMode, setTuicUdpMode] = useState<string>(initSettings.udpRelayMode || 'native');
  const [tuicZeroRtt, setTuicZeroRtt] = useState<boolean>(initSettings.zeroRttHandshake ?? true);
  const [tuicLog, setTuicLog] = useState<string>(initSettings.logLevel || 'info');
  const [tuicIdle, setTuicIdle] = useState<number>(initSettings.maxIdleTime ?? 15);
  const [tuicAuthTo, setTuicAuthTo] = useState<number>(initSettings.authTimeout ?? 3);
  const [tuicMaxPkt, setTuicMaxPkt] = useState<number>(initSettings.maxUdpPacketSize ?? 1500);

  // MASQUE
  const [masquePool, setMasquePool] = useState<string>(initSettings.addressPool || '10.14.0.1/24, fd14::1/64');
  const [masqueMtu, setMasqueMtu] = useState<number>(initSettings.mtu ?? 1280);

  // Stream
  const [network, setNetwork] = useState<Transmission>((initStream.network as Transmission) || 'raw');
  const [rawProxyProto, setRawProxyProto] = useState<boolean>(Boolean(initStream.rawSettings?.acceptProxyProtocol));
  const [rawHttpObfs, setRawHttpObfs] = useState<boolean>(initStream.rawSettings?.header?.type === 'http');
  const [rawReqPath, setRawReqPath] = useState<string>(initStream.rawSettings?.header?.request?.path?.[0] || '/');
  const [rawReqMethod, setRawReqMethod] = useState<string>(initStream.rawSettings?.header?.request?.method || 'GET');
  const [rawRespStatus, setRawRespStatus] = useState<string>(initStream.rawSettings?.header?.response?.status || '200');

  // mKCP
  const [kcpMtu, setKcpMtu] = useState<number>(initStream.kcpSettings?.mtu ?? 1350);
  const [kcpTti, setKcpTti] = useState<number>(initStream.kcpSettings?.tti ?? 20);
  const [kcpUp, setKcpUp] = useState<number>(initStream.kcpSettings?.uplinkCapacity ?? 5);
  const [kcpDown, setKcpDown] = useState<number>(initStream.kcpSettings?.downlinkCapacity ?? 20);
  const [kcpCwnd, setKcpCwnd] = useState<number>(initStream.kcpSettings?.cwndMultiplier ?? 1);
  const [kcpWin, setKcpWin] = useState<number>(initStream.kcpSettings?.maxSendingWindow ?? 2097152);

  // WS / HTTPUpgrade
  const [wsProxy, setWsProxy] = useState<boolean>(Boolean(initStream.wsSettings?.acceptProxyProtocol));
  const [wsHost, setWsHost] = useState<string>(initStream.wsSettings?.host || initStream.httpupgradeSettings?.host || '');
  const [wsPath, setWsPath] = useState<string>(initStream.wsSettings?.path || initStream.httpupgradeSettings?.path || '/');
  const [wsHb, setWsHb] = useState<number>(initStream.wsSettings?.heartbeatPeriod ?? 0);

  // gRPC
  const [grpcService, setGrpcService] = useState<string>(initStream.grpcSettings?.serviceName || '');
  const [grpcAuth, setGrpcAuth] = useState<string>(initStream.grpcSettings?.authority || '');
  const [grpcMulti, setGrpcMulti] = useState<boolean>(Boolean(initStream.grpcSettings?.multiMode));

  // XHTTP
  const [xhttpHost, setXhttpHost] = useState<string>(initStream.xhttpSettings?.host || '');
  const [xhttpPath, setXhttpPath] = useState<string>(initStream.xhttpSettings?.path || '/');
  const [xhttpMode, setXhttpMode] = useState<string>(initStream.xhttpSettings?.mode || 'auto');
  const [xhttpMaxUp, setXhttpMaxUp] = useState<number>(initStream.xhttpSettings?.scMaxEachPostBytes ?? 1000000);
  const [xhttpBufUp, setXhttpBufUp] = useState<number>(initStream.xhttpSettings?.scMaxBufferedPosts ?? 30);
  const [xhttpMinInt, setXhttpMinInt] = useState<number>(initStream.xhttpSettings?.scMinPostsIntervalMs ?? 30);
  const [xhttpPad, setXhttpPad] = useState<string>(initStream.xhttpSettings?.xPaddingBytes || '100-1000');
  const [xhttpMethod, setXhttpMethod] = useState<string>(initStream.xhttpSettings?.uplinkHTTPMethod || '');
  const [xhttpSepDl, setXhttpSepDl] = useState<boolean>(Boolean(initStream.xhttpSettings?.downloadSettings));
  const [xhttpDlAddr, setXhttpDlAddr] = useState<string>(initStream.xhttpSettings?.downloadSettings?.address || '');
  const [xhttpDlPort, setXhttpDlPort] = useState<number>(initStream.xhttpSettings?.downloadSettings?.port ?? 443);
  const [xhttpDlPath, setXhttpDlPath] = useState<string>(initStream.xhttpSettings?.downloadSettings?.xhttpSettings?.path || '/');
  const [xhttpDlSec, setXhttpDlSec] = useState<SecurityType>('tls');
  const [xhttpDlSni, setXhttpDlSni] = useState<string>('');
  const [xhttpPadObfs, setXhttpPadObfs] = useState<boolean>(Boolean(initStream.xhttpSettings?.xPaddingObfsMode));
  const [xhttpSessPlace, setXhttpSessPlace] = useState<string>(initStream.xhttpSettings?.sessionPlacement || '');
  const [xhttpSeqPlace, setXhttpSeqPlace] = useState<string>(initStream.xhttpSettings?.seqPlacement || '');
  const [xhttpNoSse, setXhttpNoSse] = useState<boolean>(Boolean(initStream.xhttpSettings?.noSSEHeader));
  const [xhttpNoGrpc, setXhttpNoGrpc] = useState<boolean>(Boolean(initStream.xhttpSettings?.noGRPCHeader));
  const [xhttpXmux, setXhttpXmux] = useState<boolean>(Boolean(initStream.xhttpSettings?.xmux));
  const [xmuxMaxConn, setXmuxMaxConn] = useState<string>(String(initStream.xhttpSettings?.xmux?.maxConnections ?? 3));
  const [xmuxMaxReq, setXmuxMaxReq] = useState<string>(String(initStream.xhttpSettings?.xmux?.cMaxReuseTimes ?? '600-900'));
  const [xmuxMaxSecs, setXmuxMaxSecs] = useState<string>(String(initStream.xhttpSettings?.xmux?.hMaxReusableSecs ?? '1800-3000'));
  const [quicOn, setQuicOn] = useState<boolean>(Boolean(initStream.quicParams));
  const [quicCong, setQuicCong] = useState<string>(initStream.quicParams?.congestion || 'bbr');
  const [quicIdle, setQuicIdle] = useState<number>(initStream.quicParams?.maxIdleTimeout ?? 30);
  const [quicKeep, setQuicKeep] = useState<number>(initStream.quicParams?.keepAlivePeriod ?? 10);

  // XDRIVE
  const [xdriveSvc, setXdriveSvc] = useState<string>('gdrive');
  const [xdriveFolder, setXdriveFolder] = useState<string>('/var/lib/xdrive');
  const [xdriveFrontAddr, setXdriveFrontAddr] = useState<string>('www.googleapis.com');
  const [xdriveFrontPort, setXdriveFrontPort] = useState<number>(443);
  const [xdriveSeg, setXdriveSeg] = useState<number>(524288);

  // Hysteria2 stream
  const [hyIdle, setHyIdle] = useState<number>(initStream.hysteriaSettings?.idleTimeout ?? 60);
  const [hyMasq, setHyMasq] = useState<boolean>(Boolean(initStream.hysteriaSettings?.masquerade));
  const [hyMasqType, setHyMasqType] = useState<string>(initStream.hysteriaSettings?.masquerade?.type || '404');
  const [hyMasqUrl, setHyMasqUrl] = useState<string>(initStream.hysteriaSettings?.masquerade?.url || '');

  // Masque stream
  const [masquePath, setMasquePath] = useState<string>(initStream.masqueSettings?.path || '/.well-known/masque/ip/*/*/');

  // Sockopt & Masks
  const [sockOn, setSockOn] = useState<boolean>(Boolean(initStream.sockopt));
  const [realIpMode, setRealIpMode] = useState<'off' | 'cf' | 'proxy'>('off');
  const [sockMark, setSockMark] = useState<number>(initSock.mark ?? 0);
  const [sockTfo, setSockTfo] = useState<boolean>(Boolean(initSock.tcpFastOpen));
  const [sockProxy, setSockProxy] = useState<boolean>(Boolean(initSock.acceptProxyProtocol));
  const [sockCong, setSockCong] = useState<string>(initSock.tcpcongestion || 'bbr');
  const [sockTproxy, setSockTproxy] = useState<string>(initSock.tproxy || 'off');
  const [sockV6Only, setSockV6Only] = useState<boolean>(Boolean(initSock.v6only));
  const [tcpMasks, setTcpMasks] = useState<any[]>(initStream.tcpMasks || []);
  const [udpMasks, setUdpMasks] = useState<any[]>(initStream.udpMasks || []);

  // Security
  const [security, setSecurity] = useState<SecurityType>((initStream.security as SecurityType) || 'none');
  const [tlsSni, setTlsSni] = useState<string>(initTls.serverName || '');
  const [tlsCipher, setTlsCipher] = useState<string>(initTls.cipherSuites || 'Auto');
  const [tlsMinVer, setTlsMinVer] = useState<string>(initTls.minVersion || '1.2');
  const [tlsMaxVer, setTlsMaxVer] = useState<string>(initTls.maxVersion || '1.3');
  const [tlsUtls, setTlsUtls] = useState<string>(initTls.fingerprint || 'chrome');
  const [tlsAlpn, setTlsAlpn] = useState<string[]>(initTls.alpn || ['h2', 'http/1.1']);
  const [tlsCurves, setTlsCurves] = useState<string[]>(initTls.curvePreferences || ['X25519', 'P-256']);
  const [tlsRejectSni, setTlsRejectSni] = useState<boolean>(Boolean(initTls.rejectUnknownSni));
  const [tlsDisableRoot, setTlsDisableRoot] = useState<boolean>(Boolean(initTls.disableSystemRoot));
  const [tlsSessRes, setTlsSessRes] = useState<boolean>(Boolean(initTls.enableSessionResumption));
  const [tlsCerts, setTlsCerts] = useState<any[]>(initTls.certificates || [{ mode: 'file', certificateFile: '', keyFile: '', ocspStapling: 0, oneTimeLoading: false, usage: 'encipherment' }]);
  const [tlsMasterLog, setTlsMasterLog] = useState<string>(initTls.masterKeyLog || '');
  const [echConfig, setEchConfig] = useState<string>(initTls.echConfigList || '');
  const [echPreset, setEchPreset] = useState<string>(ECH_PRESETS[0]);
  const [echKey, setEchKey] = useState<string>(initTls.echServerKeys || '');
  const [tlsPinned, setTlsPinned] = useState<string>(initTls.pinnedPeerCertificateChainSha256?.[0] || '');
  const [tlsVerifyName, setTlsVerifyName] = useState<string>(initTls.verifyPeerCertByName?.[0] || '');

  // Reality
  const [relShow, setRelShow] = useState<boolean>(Boolean(initReality.show));
  const [relXver, setRelXver] = useState<number>(initReality.xver ?? 0);
  const [relUtls, setRelUtls] = useState<string>(initReality.fingerprint || 'chrome');
  const [relTarget, setRelTarget] = useState<string>(initReality.target || initReality.dest || 'www.cloudflare.com:443');
  const [relSni, setRelSni] = useState<string>((initReality.serverNames || ['www.cloudflare.com']).join(', '));
  const [relMaxTime, setRelMaxTime] = useState<number>(initReality.maxTimeDiff ?? 0);
  const [relMinVer, setRelMinVer] = useState<string>(initReality.minClientVer || '');
  const [relMaxVer, setRelMaxVer] = useState<string>(initReality.maxClientVer || '');
  const [relShortIds, setRelShortIds] = useState<string>((initReality.shortIds || [randHex(4)]).join(', '));
  const [relSpiderX, setRelSpiderX] = useState<string>(initReality.spiderX || '/');
  const [relPub, setRelPub] = useState<string>(initReality.publicKey || '');
  const [relPriv, setRelPriv] = useState<string>(initReality.privateKey || '');
  const [relMldsaSeed, setRelMldsaSeed] = useState<string>(initReality.mldsa65Seed || '');
  const [relMldsaVerify, setRelMldsaVerify] = useState<string>(initReality.mldsa65Verify || '');
  const [relAutoReplace, setRelAutoReplace] = useState<boolean>(Boolean(initMeta.realityAutoReplace));

  // Sniffing
  const [sniffOn, setSniffOn] = useState<boolean>(Boolean(initSniff.enabled));
  const [sniffDest, setSniffDest] = useState<string[]>(initSniff.destOverride || ['http', 'tls', 'quic']);
  const [sniffMetaOnly, setSniffMetaOnly] = useState<boolean>(Boolean(initSniff.metadataOnly));
  const [sniffRouteOnly, setSniffRouteOnly] = useState<boolean>(Boolean(initSniff.routeOnly));
  const [sniffIpsEx, setSniffIpsEx] = useState<string>((initSniff.ipsExcluded || []).join(', '));
  const [sniffDomEx, setSniffDomEx] = useState<string>((initSniff.domainsExcluded || []).join(', '));

  const availTabs = tabsForProtocol(protocol);
  useEffect(() => {
    if (!availTabs.includes(tab)) setTab('basics');
  }, [protocol]);

  // Build full Xray/core inbound JSON from state
  const builtInbound = useMemo(() => {
    const settings: Record<string, any> = {};
    if (protocol === 'vless') {
      settings.decryption = vlessDecryption || 'none';
      if (vlessEncryption && vlessEncryption !== 'none') settings.encryption = vlessEncryption;
      if (security !== 'none') settings.testseed = visionSeed;
      if (fallbacks.length) settings.fallbacks = fallbacks;
      settings.clients = initSettings.clients || [];
    } else if (protocol === 'vmess' || protocol === 'trojan') {
      settings.clients = initSettings.clients || [];
      if (fallbacks.length) settings.fallbacks = fallbacks;
    } else if (protocol === 'shadowsocks') {
      settings.method = ssMethod;
      settings.password = ssPassword;
      settings.network = ssNetwork;
      if (ssIvCheck) settings.ivCheck = true;
      settings.clients = initSettings.clients || [];
    } else if (protocol === 'wireguard' || protocol === 'amneziawg') {
      settings.secretKey = wgSecret;
      settings.publicKey = wgPublic;
      settings.subnet = wgSubnet;
      settings.subnetCidr = wgCidr;
      settings.mtu = wgMtu;
      settings.dns = wgDns;
      settings.noKernelTun = wgNoKernel;
      if (protocol === 'amneziawg') {
        settings.extIf = awgExtIf;
        settings.enableIpv6 = awgIpv6;
        settings.ipv6Subnet = awgIpv6Sub;
        settings.obfs = awgObfs;
      }
    } else if (protocol === 'http') {
      settings.accounts = accounts;
      settings.allowTransparent = allowTransparent;
    } else if (protocol === 'mixed') {
      settings.auth = mixedAuth;
      settings.accounts = accounts;
      settings.udp = mixedUdp;
    } else if (protocol === 'tunnel') {
      settings.address = tunAddr;
      settings.port = tunPort;
      settings.network = tunNet;
      settings.followRedirect = tunFollow;
      if (portMap.length) settings.portMap = portMap;
    } else if (protocol === 'tun') {
      settings.name = tunIfName;
      settings.adapter = tunAdapter;
      settings.MTU = tunMtu;
      settings.userLevel = tunUserLevel;
      settings.autoOutboundsInterface = tunAutoOut;
      settings.systemDns = tunSysDns;
      settings.blockLeaks = tunBlockLeaks;
    } else if (protocol === 'mtproto') {
      settings.fakeTlsSni = mtpSni;
      settings.frontIp = mtpFrontIp;
      settings.frontPort = mtpFrontPort;
      settings.frontProxy = mtpFrontProxy;
      settings.acceptProxy = mtpAcceptProxy;
      settings.ipPref = mtpIpPref;
      settings.debug = mtpDebug;
      settings.maxConn = mtpMaxConn;
      settings.maxHandshakes = mtpMaxHand;
      settings.routeXray = mtpRouteXray;
      settings.pub4 = mtpPub4;
      settings.pub6 = mtpPub6;
    } else if (protocol === 'tuic') {
      settings.certificate = tuicPubKey;
      settings.privateKey = tuicPrivKey;
      settings.congestionControl = tuicCong;
      settings.alpn = tuicAlpn;
      settings.sni = tuicSni;
      settings.udpRelayMode = tuicUdpMode;
      settings.zeroRttHandshake = tuicZeroRtt;
      settings.logLevel = tuicLog;
      settings.maxIdleTime = tuicIdle;
      settings.authTimeout = tuicAuthTo;
      settings.maxUdpPacketSize = tuicMaxPkt;
    } else if (protocol === 'masque') {
      settings.addressPool = masquePool;
      settings.mtu = masqueMtu;
    }

    const streamSettings: Record<string, any> = { network, security };
    if (network === 'raw') {
      streamSettings.rawSettings = {
        acceptProxyProtocol: rawProxyProto,
        ...(rawHttpObfs ? {
          header: {
            type: 'http',
            request: { version: '1.1', method: rawReqMethod, path: [rawReqPath] },
            response: { version: '1.1', status: rawRespStatus, reason: 'OK' },
          },
        } : {}),
      };
    } else if (network === 'kcp') {
      streamSettings.kcpSettings = {
        mtu: kcpMtu, tti: kcpTti, uplinkCapacity: kcpUp, downlinkCapacity: kcpDown,
        cwndMultiplier: kcpCwnd, maxSendingWindow: kcpWin,
      };
    } else if (network === 'ws') {
      streamSettings.wsSettings = { acceptProxyProtocol: wsProxy, host: wsHost, path: wsPath, heartbeatPeriod: wsHb };
    } else if (network === 'grpc') {
      streamSettings.grpcSettings = { serviceName: grpcService, authority: grpcAuth, multiMode: grpcMulti };
    } else if (network === 'httpupgrade') {
      streamSettings.httpupgradeSettings = { acceptProxyProtocol: wsProxy, host: wsHost, path: wsPath };
    } else if (network === 'xhttp') {
      streamSettings.xhttpSettings = {
        host: xhttpHost, path: xhttpPath, mode: xhttpMode,
        scMaxEachPostBytes: xhttpMaxUp, scMaxBufferedPosts: xhttpBufUp, scMinPostsIntervalMs: xhttpMinInt,
        xPaddingBytes: xhttpPad, ...(xhttpMethod ? { uplinkHTTPMethod: xhttpMethod } : {}),
        xPaddingObfsMode: xhttpPadObfs, ...(xhttpSessPlace ? { sessionPlacement: xhttpSessPlace } : {}),
        ...(xhttpSeqPlace ? { seqPlacement: xhttpSeqPlace } : {}),
        noSSEHeader: xhttpNoSse, noGRPCHeader: xhttpNoGrpc,
        ...(xhttpXmux ? { xmux: { maxConnections: xmuxMaxConn, cMaxReuseTimes: xmuxMaxReq, hMaxReusableSecs: xmuxMaxSecs } } : {}),
        ...(xhttpSepDl ? { downloadSettings: { address: xhttpDlAddr, port: xhttpDlPort, security: xhttpDlSec, sni: xhttpDlSni, xhttpSettings: { path: xhttpDlPath } } } : {}),
      };
    } else if (network === 'xdrive') {
      streamSettings.xdriveSettings = {
        service: xdriveSvc, remoteFolder: xdriveFolder, frontAddress: xdriveFrontAddr, frontPort: xdriveFrontPort, segmentSize: xdriveSeg,
      };
    }

    if (protocol === 'hysteria') {
      streamSettings.hysteriaSettings = {
        version: 2, idleTimeout: hyIdle,
        ...(hyMasq ? { masquerade: { type: hyMasqType, url: hyMasqUrl } } : {}),
      };
    } else if (protocol === 'masque') {
      streamSettings.masqueSettings = { path: masquePath };
    }

    if (quicOn) streamSettings.quicParams = { congestion: quicCong, maxIdleTimeout: quicIdle, keepAlivePeriod: quicKeep };
    if (sockOn) {
      streamSettings.sockopt = {
        mark: sockMark, tcpFastOpen: sockTfo, acceptProxyProtocol: sockProxy,
        tcpcongestion: sockCong, tproxy: sockTproxy, v6only: sockV6Only,
        ...(realIpMode !== 'off' ? { realClientIp: realIpMode } : {}),
      };
    }
    if (tcpMasks.length) streamSettings.tcpMasks = tcpMasks;
    if (udpMasks.length) streamSettings.udpMasks = udpMasks;

    if (security === 'tls') {
      streamSettings.tlsSettings = {
        serverName: tlsSni,
        ...(tlsCipher !== 'Auto' ? { cipherSuites: tlsCipher } : {}),
        minVersion: tlsMinVer, maxVersion: tlsMaxVer,
        ...(tlsUtls !== 'none' ? { fingerprint: tlsUtls } : {}),
        alpn: tlsAlpn, curvePreferences: tlsCurves,
        rejectUnknownSni: tlsRejectSni, disableSystemRoot: tlsDisableRoot, enableSessionResumption: tlsSessRes,
        certificates: tlsCerts,
        ...(tlsMasterLog ? { masterKeyLog: tlsMasterLog } : {}),
        ...(echConfig ? { echConfigList: echConfig } : {}),
        ...(echKey ? { echServerKeys: echKey } : {}),
        ...(tlsPinned ? { pinnedPeerCertificateChainSha256: [tlsPinned] } : {}),
        ...(tlsVerifyName ? { verifyPeerCertByName: [tlsVerifyName] } : {}),
      };
    } else if (security === 'reality') {
      streamSettings.realitySettings = {
        show: relShow, xver: relXver, fingerprint: relUtls,
        target: relTarget, dest: relTarget,
        serverNames: relSni.split(',').map((s) => s.trim()).filter(Boolean),
        maxTimeDiff: relMaxTime,
        ...(relMinVer ? { minClientVer: relMinVer } : {}),
        ...(relMaxVer ? { maxClientVer: relMaxVer } : {}),
        shortIds: relShortIds.split(',').map((s) => s.trim()),
        spiderX: relSpiderX, privateKey: relPriv, publicKey: relPub,
        ...(relMldsaSeed ? { mldsa65Seed: relMldsaSeed, mldsa65Verify: relMldsaVerify } : {}),
      };
    }

    const sniffing = {
      enabled: sniffOn,
      ...(sniffOn ? {
        destOverride: sniffDest,
        metadataOnly: sniffMetaOnly,
        routeOnly: sniffRouteOnly,
        ...(sniffIpsEx.trim() ? { ipsExcluded: sniffIpsEx.split(',').map((s) => s.trim()).filter(Boolean) } : {}),
        ...(sniffDomEx.trim() ? { domainsExcluded: sniffDomEx.split(',').map((s) => s.trim()).filter(Boolean) } : {}),
      } : {}),
    };

    return {
      tag: remark,
      listen: listen || '0.0.0.0',
      port,
      protocol,
      settings,
      ...(availTabs.includes('stream') ? { streamSettings } : {}),
      ...(availTabs.includes('sniffing') ? { sniffing } : {}),
      _meta: { shareStrategy, customShareAddr, subSort, excludeSub, disableXtlsFlow, totalFlowGb, trafficReset, duration, realityAutoReplace: relAutoReplace },
    };
  }, [
    remark, listen, port, protocol, security, network, enabled, core,
    vlessDecryption, vlessEncryption, visionSeed, fallbacks,
    ssMethod, ssPassword, ssNetwork, ssIvCheck,
    wgSecret, wgPublic, wgSubnet, wgCidr, wgMtu, wgDns, wgNoKernel, awgExtIf, awgIpv6, awgIpv6Sub, awgObfs,
    accounts, allowTransparent, mixedAuth, mixedUdp,
    tunAddr, tunPort, tunNet, tunFollow, portMap,
    tunIfName, tunAdapter, tunMtu, tunUserLevel, tunAutoOut, tunSysDns, tunBlockLeaks,
    mtpSni, mtpFrontIp, mtpFrontPort, mtpFrontProxy, mtpAcceptProxy, mtpIpPref, mtpDebug, mtpMaxConn, mtpMaxHand, mtpRouteXray, mtpPub4, mtpPub6,
    tuicPubKey, tuicPrivKey, tuicCong, tuicAlpn, tuicSni, tuicUdpMode, tuicZeroRtt, tuicLog, tuicIdle, tuicAuthTo, tuicMaxPkt,
    masquePool, masqueMtu,
    rawProxyProto, rawHttpObfs, rawReqPath, rawReqMethod, rawRespStatus,
    kcpMtu, kcpTti, kcpUp, kcpDown, kcpCwnd, kcpWin,
    wsProxy, wsHost, wsPath, wsHb, grpcService, grpcAuth, grpcMulti,
    xhttpHost, xhttpPath, xhttpMode, xhttpMaxUp, xhttpBufUp, xhttpMinInt, xhttpPad, xhttpMethod,
    xhttpSepDl, xhttpDlAddr, xhttpDlPort, xhttpDlPath, xhttpDlSec, xhttpDlSni, xhttpPadObfs,
    xhttpSessPlace, xhttpSeqPlace, xhttpNoSse, xhttpNoGrpc, xhttpXmux, xmuxMaxConn, xmuxMaxReq, xmuxMaxSecs,
    quicOn, quicCong, quicIdle, quicKeep,
    xdriveSvc, xdriveFolder, xdriveFrontAddr, xdriveFrontPort, xdriveSeg,
    hyIdle, hyMasq, hyMasqType, hyMasqUrl, masquePath,
    sockOn, realIpMode, sockMark, sockTfo, sockProxy, sockCong, sockTproxy, sockV6Only, tcpMasks, udpMasks,
    tlsSni, tlsCipher, tlsMinVer, tlsMaxVer, tlsUtls, tlsAlpn, tlsCurves, tlsRejectSni, tlsDisableRoot, tlsSessRes,
    tlsCerts, tlsMasterLog, echConfig, echKey, tlsPinned, tlsVerifyName,
    relShow, relXver, relUtls, relTarget, relSni, relMaxTime, relMinVer, relMaxVer, relShortIds, relSpiderX, relPub, relPriv, relMldsaSeed, relMldsaVerify,
    sniffOn, sniffDest, sniffMetaOnly, sniffRouteOnly, sniffIpsEx, sniffDomEx,
    shareStrategy, customShareAddr, subSort, excludeSub, disableXtlsFlow, totalFlowGb, trafficReset, duration, relAutoReplace,
  ]);

  const jsonPreview = useMemo(() => {
    if (advSec === 'settings') return JSON.stringify(builtInbound.settings, null, 2);
    if (advSec === 'stream') return JSON.stringify(builtInbound.streamSettings || {}, null, 2);
    if (advSec === 'sniffing') return JSON.stringify(builtInbound.sniffing || {}, null, 2);
    return JSON.stringify(builtInbound, null, 2);
  }, [builtInbound, advSec]);

  async function keygen(kind: 'reality' | 'wireguard' | 'sudoku_v1' | 'sudoku_v2') {
    try {
      const r = await fetch('/api/v1/cores/keygen', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': csrf },
        body: JSON.stringify({ kind }),
      });
      const d = await r.json();
      if (!r.ok) throw new Error(d?.error?.message || 'Keygen failed');
      return d;
    } catch (e: any) {
      onError(e.message);
      return null;
    }
  }

  async function handleSave() {
    try {
      let finalObj = builtInbound;
      if (manualJson && advSec === 'all') {
        finalObj = JSON.parse(manualJson);
      }
      const payload = {
        tag: remark.trim(),
        core,
        protocol,
        listen: (listen || '0.0.0.0').trim(),
        port: Number(port),
        enabled,
        settings_json: finalObj,
        raw_config: JSON.stringify(finalObj),
      };
      const url = isEdit ? `/api/v1/inbounds/${initial.id}` : '/api/v1/inbounds';
      const method = isEdit ? 'PUT' : 'POST';
      const r = await fetch(url, {
        method,
        headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': csrf },
        body: JSON.stringify(payload),
      });
      const d = await r.json();
      if (!r.ok) throw new Error(d?.error?.message || 'Failed to save inbound');
      onToast(fa ? (isEdit ? 'اینباند بروزرسانی شد' : 'اینباند ساخته شد') : (isEdit ? 'Inbound updated' : 'Inbound created'));
      onSaved();
      onClose();
    } catch (e: any) {
      onError(e.message);
    }
  }

  async function handleValidate() {
    try {
      const cfg = manualJson && advSec === 'all' ? JSON.parse(manualJson) : builtInbound;
      const r = await fetch('/api/v1/inbounds/validate', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': csrf },
        body: JSON.stringify({ core, config_json: cfg }),
      });
      const d = await r.json();
      if (!r.ok) throw new Error(d?.error?.message || 'Validation failed');
      onToast(fa ? 'پیکربندی معتبر است' : 'Configuration is valid');
    } catch (e: any) {
      onError(e.message);
    }
  }

  const toggleArr = (arr: string[], setArr: (v: string[]) => void, val: string) => {
    setArr(arr.includes(val) ? arr.filter((x) => x !== val) : [...arr, val]);
  };

  const tabLabels: Record<TabKey, string> = {
    basics: fa ? 'پایه' : 'Basics',
    protocol: fa ? 'پروتکل' : 'Protocol',
    stream: fa ? 'انتقال (Stream)' : 'Stream',
    security: fa ? 'امنیت' : 'Security',
    sniffing: fa ? 'تشخیص ترافیک' : 'Sniffing',
    advanced: fa ? 'پیشرفته (JSON)' : 'Advanced',
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-box wide" onClick={(e) => e.stopPropagation()}>
        <div className="sec-title">
          <h2 style={{ margin: 0, fontSize: 18 }}>
            {isEdit ? (fa ? `ویرایش اینباند: ${initial.tag}` : `Modify Inbound: ${initial.tag}`) : (fa ? 'افزودن اینباند جدید' : 'Add Inbound')}
          </h2>
          <button type="button" className="act" onClick={onClose}>✕</button>
        </div>

        <div className="tabs">
          {availTabs.map((k) => (
            <button key={k} type="button" className={`tab ${tab === k ? 'on' : ''}`} onClick={() => setTab(k)}>
              {tabLabels[k]}
            </button>
          ))}
        </div>

        {tab === 'basics' && (
          <div className="sub-box">
            {!isEdit && (
              <label className="sw">
                <span>{fa ? 'فعال (Enabled)' : 'Enabled'}</span>
                <input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} />
              </label>
            )}
            <div className="grid">
              <label>{fa ? 'نام / ریمارک (Remark)' : 'Remark'}
                <input value={remark} onChange={(e) => setRemark(e.target.value)} required />
              </label>
              <label>{fa ? 'پروتکل (Protocol)' : 'Protocol'}
                <select value={protocol} disabled={isEdit} onChange={(e) => {
                  const p = e.target.value as InboundProtocol;
                  setProtocol(p);
                  if (p === 'wireguard' || p === 'amneziawg') setCore('wireguard');
                  else if (core === 'wireguard') setCore('xray');
                }}>
                  {PROTOCOLS.map((p) => <option key={p} value={p}>{p}</option>)}
                </select>
              </label>
              <label>{fa ? 'هسته (Core)' : 'Core'}
                <select value={core} onChange={(e) => setCore(e.target.value)}>
                  <option value="xray">Xray</option>
                  <option value="wireguard">WireGuard</option>
                  <option value="sudoku_v1">Sudoku v1</option>
                  <option value="sudoku_v2">Sudoku v2</option>
                </select>
              </label>
              <label>{fa ? 'پورت (Port)' : 'Port'}
                <input type="number" value={port} onChange={(e) => setPort(Number(e.target.value))} required />
              </label>
              <label>{fa ? 'آدرس شنود (Address)' : 'Address'}
                <input value={listen} onChange={(e) => setListen(e.target.value)} placeholder={fa ? 'خالی = همه IPها' : 'Leave blank to listen on all IPs'} />
              </label>
              {protocol !== 'mtproto' && (
                <label>{fa ? 'استراتژی آدرس اشتراک' : 'Share address strategy'}
                  <select value={shareStrategy} onChange={(e) => setShareStrategy(e.target.value as any)}>
                    <option value="listen">{fa ? 'آدرس شنود اینباند' : 'Inbound listen'}</option>
                    <option value="custom">{fa ? 'سفارشی' : 'Custom'}</option>
                  </select>
                </label>
              )}
              {protocol !== 'mtproto' && shareStrategy === 'custom' && (
                <label>{fa ? 'آدرس اشتراک سفارشی' : 'Custom share address'}
                  <input value={customShareAddr} onChange={(e) => setCustomShareAddr(e.target.value)} placeholder="edge.example.com" />
                </label>
              )}
              <label>{fa ? 'ترتیب ساب (Sort order)' : 'Subscription sort order'}
                <input type="number" value={subSort} onChange={(e) => setSubSort(Number(e.target.value))} />
              </label>
              <label>{fa ? 'حجم کل (GB)' : 'Total Flow (GB)'}
                <input type="number" value={totalFlowGb} onChange={(e) => setTotalFlowGb(Number(e.target.value))} />
              </label>
              <label>{fa ? 'ریست ترافیک' : 'Traffic Reset'}
                <select value={trafficReset} onChange={(e) => setTrafficReset(e.target.value)}>
                  <option value="never">Never</option>
                  <option value="hourly">Hourly</option>
                  <option value="daily">Daily</option>
                  <option value="weekly">Weekly</option>
                  <option value="monthly">Monthly</option>
                </select>
              </label>
              <label>{fa ? 'مدت / تاریخ انقضا' : 'Duration / Expiry'}
                <input type="datetime-local" value={duration} onChange={(e) => setDuration(e.target.value)} />
              </label>
            </div>
            <label className="sw">
              <span>{fa ? 'حذف از لینک ساب (Exclude from subscriptions)' : 'Exclude from subscriptions'}</span>
              <input type="checkbox" checked={excludeSub} onChange={(e) => setExcludeSub(e.target.checked)} />
            </label>
            {protocol === 'vless' && (
              <label className="sw">
                <span>{fa ? 'غیرفعال‌سازی XTLS Flow' : 'Disable XTLS flow'}</span>
                <input type="checkbox" checked={disableXtlsFlow} onChange={(e) => setDisableXtlsFlow(e.target.checked)} />
              </label>
            )}
          </div>
        )}

        {tab === 'protocol' && (
          <div className="sub-box">
            {protocol === 'vless' && (
              <>
                <div className="grid">
                  <label>Decryption<input value={vlessDecryption} onChange={(e) => setVlessDecryption(e.target.value)} /></label>
                  <label>Encryption<input value={vlessEncryption} onChange={(e) => setVlessEncryption(e.target.value)} /></label>
                </div>
                <div className="inline-row">
                  <label>Generate keys
                    <select value={vlessKeyAlgo} onChange={(e) => setVlessKeyAlgo(e.target.value)}>
                      {['X25519 (native)', 'X25519 (xorpub)', 'X25519 (random)', 'ML-KEM-768 (native)', 'ML-KEM-768 (xorpub)', 'ML-KEM-768 (random)'].map((o) => <option key={o} value={o}>{o}</option>)}
                    </select>
                  </label>
                  <button type="button" onClick={async () => {
                    const k = await keygen('reality');
                    if (k) setVlessGenKey(`${k.public_key || k.public || ''} / ${k.private_key || k.private || ''}`);
                  }}>Generate</button>
                  <button type="button" onClick={() => setVlessGenKey('')}>Clear</button>
                </div>
                {vlessGenKey && <div className="mono alert-ok">Selected: {vlessGenKey}</div>}
                {security !== 'none' && (
                  <div className="sub-box">
                    <div className="sec-title">Vision testseed <small>(xtls-rprx-vision)</small></div>
                    <div className="grid">
                      {visionSeed.map((v, i) => (
                        <label key={i}>Testseed {i + 1}
                          <input type="number" value={v} onChange={(e) => {
                            const next: [number, number, number, number] = [...visionSeed] as any;
                            next[i] = Number(e.target.value);
                            setVisionSeed(next);
                          }} />
                        </label>
                      ))}
                    </div>
                  </div>
                )}
              </>
            )}

            {['vless', 'vmess', 'trojan'].includes(protocol) && (
              <div className="sub-box">
                <div className="sec-title">
                  <span>Fallbacks</span>
                  <div className="row">
                    <button type="button" onClick={() => setFallbacks([...fallbacks, { sni: 'any', alpn: 'any', path: '/', dest: 'auto', xver: 0 }])}>+ Add fallback</button>
                    <select style={{ minHeight: 36 }} onChange={(e) => {
                      if (!e.target.value) return;
                      setFallbacks([...fallbacks, { sni: 'any', alpn: 'any', path: '/', dest: e.target.value, xver: 0 }]);
                      e.target.value = '';
                    }}>
                      <option value="">Pick an inbound…</option>
                      {existingInbounds.map((ib) => <option key={ib.id} value={`${ib.listen}:${ib.port}`}>{ib.tag} ({ib.port})</option>)}
                    </select>
                  </div>
                </div>
                {fallbacks.map((fb, idx) => (
                  <div key={idx} className="inline-row">
                    <label>SNI<input value={fb.sni} onChange={(e) => { const n = [...fallbacks]; n[idx].sni = e.target.value; setFallbacks(n); }} /></label>
                    <label>ALPN<input value={fb.alpn} onChange={(e) => { const n = [...fallbacks]; n[idx].alpn = e.target.value; setFallbacks(n); }} /></label>
                    <label>Path<input value={fb.path} onChange={(e) => { const n = [...fallbacks]; n[idx].path = e.target.value; setFallbacks(n); }} /></label>
                    <label>Dest<input value={fb.dest} onChange={(e) => { const n = [...fallbacks]; n[idx].dest = e.target.value; setFallbacks(n); }} /></label>
                    <label>xver<input type="number" value={fb.xver} onChange={(e) => { const n = [...fallbacks]; n[idx].xver = Number(e.target.value); setFallbacks(n); }} /></label>
                    <button type="button" className="act del" onClick={() => setFallbacks(fallbacks.filter((_, i) => i !== idx))}>✕</button>
                  </div>
                ))}
              </div>
            )}

            {protocol === 'shadowsocks' && (
              <div className="grid">
                <label>Encryption method
                  <select value={ssMethod} onChange={(e) => setSsMethod(e.target.value)}>
                    {SS_METHODS.map((m) => <option key={m} value={m}>{m}</option>)}
                  </select>
                </label>
                <label>Password
                  <div className="inline-row">
                    <input value={ssPassword} onChange={(e) => setSsPassword(e.target.value)} />
                    <button type="button" onClick={() => setSsPassword(randB64(24))}>Regenerate</button>
                  </div>
                </label>
                <label>Network
                  <select value={ssNetwork} onChange={(e) => setSsNetwork(e.target.value)}>
                    <option value="tcp,udp">TCP, UDP</option>
                    <option value="tcp">TCP</option>
                    <option value="udp">UDP</option>
                  </select>
                </label>
                <label className="sw"><span>ivCheck</span><input type="checkbox" checked={ssIvCheck} onChange={(e) => setSsIvCheck(e.target.checked)} /></label>
              </div>
            )}

            {(protocol === 'wireguard' || protocol === 'amneziawg') && (
              <>
                <div className="grid">
                  <label>Secret Key
                    <div className="inline-row">
                      <input value={wgSecret} onChange={(e) => setWgSecret(e.target.value)} />
                      <button type="button" onClick={async () => {
                        const k = await keygen('wireguard');
                        if (k) { setWgSecret(k.private_key || k.private || ''); setWgPublic(k.public_key || k.public || ''); }
                      }}>Regenerate</button>
                    </div>
                  </label>
                  <label>Public Key<input value={wgPublic} disabled /></label>
                  <label>Subnet<input value={wgSubnet} onChange={(e) => setWgSubnet(e.target.value)} /></label>
                  <label>Subnet CIDR<input type="number" value={wgCidr} onChange={(e) => setWgCidr(Number(e.target.value))} /></label>
                  <label>MTU<input type="number" value={wgMtu} onChange={(e) => setWgMtu(Number(e.target.value))} /></label>
                  <label>DNS<input value={wgDns} onChange={(e) => setWgDns(e.target.value)} placeholder="1.1.1.1, 1.0.0.1" /></label>
                  {protocol === 'amneziawg' && <label>External Interface<input value={awgExtIf} onChange={(e) => setAwgExtIf(e.target.value)} placeholder="eth0" /></label>}
                </div>
                {protocol === 'wireguard' && (
                  <label className="sw"><span>No-kernel TUN</span><input type="checkbox" checked={wgNoKernel} onChange={(e) => setWgNoKernel(e.target.checked)} /></label>
                )}
                {protocol === 'amneziawg' && (
                  <>
                    <label className="sw"><span>Enable IPv6</span><input type="checkbox" checked={awgIpv6} onChange={(e) => setAwgIpv6(e.target.checked)} /></label>
                    {awgIpv6 && <label>IPv6 Subnet<input value={awgIpv6Sub} onChange={(e) => setAwgIpv6Sub(e.target.value)} /></label>}
                    <div className="sub-box">
                      <div className="sec-title">
                        <span>Obfuscation parameters</span>
                        <button type="button" onClick={() => setAwgObfs({
                          ...awgObfs, Jc: 4 + Math.floor(Math.random() * 6),
                          H1: Math.floor(Math.random() * 99999), H2: Math.floor(Math.random() * 99999),
                          H3: Math.floor(Math.random() * 99999), H4: Math.floor(Math.random() * 99999),
                        })}>Regenerate</button>
                      </div>
                      <div className="grid">
                        {['Jc', 'Jmin', 'Jmax', 'S1', 'S2', 'S3', 'S4', 'H1', 'H2', 'H3', 'H4', 'I1', 'I2', 'I3', 'I4', 'I5', 'HeaderProtectionKey', 'ContentPaddingAddition', 'RekeyAfterTime', 'RekeyTimeout', 'RejectAfterTime', 'KeepaliveTimeout', 'MaxHandshakeAttempts'].map((k) => (
                          <label key={k}>{k}<input value={awgObfs[k] ?? ''} onChange={(e) => setAwgObfs({ ...awgObfs, [k]: e.target.value })} /></label>
                        ))}
                      </div>
                      <label className="sw"><span>RandomTrailers</span><input type="checkbox" checked={Boolean(awgObfs.RandomTrailers)} onChange={(e) => setAwgObfs({ ...awgObfs, RandomTrailers: e.target.checked })} /></label>
                      <label className="sw"><span>DisableCookies</span><input type="checkbox" checked={Boolean(awgObfs.DisableCookies)} onChange={(e) => setAwgObfs({ ...awgObfs, DisableCookies: e.target.checked })} /></label>
                    </div>
                  </>
                )}
              </>
            )}

            {(protocol === 'http' || protocol === 'mixed') && (
              <>
                <div className="sec-title">
                  <span>Accounts</span>
                  <button type="button" onClick={() => setAccounts([...accounts, { user: '', pass: '' }])}>+ Add</button>
                </div>
                {accounts.map((a, i) => (
                  <div key={i} className="inline-row">
                    <label>Username<input value={a.user} onChange={(e) => { const n = [...accounts]; n[i].user = e.target.value; setAccounts(n); }} /></label>
                    <label>Password<input value={a.pass} onChange={(e) => { const n = [...accounts]; n[i].pass = e.target.value; setAccounts(n); }} /></label>
                    <button type="button" className="act del" onClick={() => setAccounts(accounts.filter((_, idx) => idx !== i))}>✕</button>
                  </div>
                ))}
                {protocol === 'http' && (
                  <label className="sw"><span>Allow transparent</span><input type="checkbox" checked={allowTransparent} onChange={(e) => setAllowTransparent(e.target.checked)} /></label>
                )}
                {protocol === 'mixed' && (
                  <div className="grid">
                    <label>Auth<select value={mixedAuth} onChange={(e) => setMixedAuth(e.target.value)}><option value="password">password</option><option value="noauth">noauth</option></select></label>
                    <label className="sw"><span>UDP</span><input type="checkbox" checked={mixedUdp} onChange={(e) => setMixedUdp(e.target.checked)} /></label>
                  </div>
                )}
              </>
            )}

            {protocol === 'tunnel' && (
              <>
                <div className="grid">
                  <label>Rewrite address<input value={tunAddr} onChange={(e) => setTunAddr(e.target.value)} /></label>
                  <label>Rewrite port<input type="number" value={tunPort} onChange={(e) => setTunPort(Number(e.target.value))} /></label>
                  <label>Allowed network
                    <select value={tunNet} onChange={(e) => setTunNet(e.target.value)}>
                      <option value="tcp,udp">TCP, UDP</option><option value="tcp">TCP</option><option value="udp">UDP</option>
                    </select>
                  </label>
                </div>
                <label className="sw"><span>Follow redirect</span><input type="checkbox" checked={tunFollow} onChange={(e) => setTunFollow(e.target.checked)} /></label>
                <div className="sec-title"><span>Port Mapping</span><button type="button" onClick={() => setPortMap([...portMap, { key: '', val: '' }])}>+ Add</button></div>
                {portMap.map((pm, i) => (
                  <div key={i} className="inline-row">
                    <input value={pm.key} placeholder="Source port" onChange={(e) => { const n = [...portMap]; n[i].key = e.target.value; setPortMap(n); }} />
                    <input value={pm.val} placeholder="Target addr:port" onChange={(e) => { const n = [...portMap]; n[i].val = e.target.value; setPortMap(n); }} />
                    <button type="button" className="act del" onClick={() => setPortMap(portMap.filter((_, idx) => idx !== i))}>✕</button>
                  </div>
                ))}
              </>
            )}

            {protocol === 'tun' && (
              <div className="grid">
                <label>Interface name<input value={tunIfName} onChange={(e) => setTunIfName(e.target.value)} /></label>
                <label>Adapter type<input value={tunAdapter} onChange={(e) => setTunAdapter(e.target.value)} placeholder="Wintun" /></label>
                <label>MTU<input type="number" value={tunMtu} onChange={(e) => setTunMtu(Number(e.target.value))} /></label>
                <label>User Level<input type="number" value={tunUserLevel} onChange={(e) => setTunUserLevel(Number(e.target.value))} /></label>
                <label>Auto outbounds interface<input value={tunAutoOut} onChange={(e) => setTunAutoOut(e.target.value)} /></label>
                <label>Block leaks (WFP)
                  <select value={tunBlockLeaks} onChange={(e) => setTunBlockLeaks(e.target.value)}>
                    {['all', 'allexceptlan', 'dns', 'windnsclient', 'misconfigtun', 'tcp', 'udp', 'icmp'].map((o) => <option key={o} value={o}>{o}</option>)}
                  </select>
                </label>
                <label className="sw"><span>System DNS to gateway</span><input type="checkbox" checked={tunSysDns} onChange={(e) => setTunSysDns(e.target.checked)} /></label>
              </div>
            )}

            {protocol === 'mtproto' && (
              <div className="grid">
                <label>FakeTLS domain (SNI)<input value={mtpSni} onChange={(e) => setMtpSni(e.target.value)} /></label>
                <label>Domain fronting IP<input value={mtpFrontIp} onChange={(e) => setMtpFrontIp(e.target.value)} placeholder="127.0.0.1" /></label>
                <label>Domain fronting port<input type="number" value={mtpFrontPort} onChange={(e) => setMtpFrontPort(Number(e.target.value))} /></label>
                <label>IP preference
                  <select value={mtpIpPref} onChange={(e) => setMtpIpPref(e.target.value)}>
                    {['prefer-ipv6', 'prefer-ipv4', 'only-ipv6', 'only-ipv4'].map((o) => <option key={o} value={o}>{o}</option>)}
                  </select>
                </label>
                <label>Max connections<input type="number" value={mtpMaxConn} onChange={(e) => setMtpMaxConn(Number(e.target.value))} /></label>
                <label>Max pending handshakes<input type="number" value={mtpMaxHand} onChange={(e) => setMtpMaxHand(Number(e.target.value))} /></label>
                <label>Public IPv4<input value={mtpPub4} onChange={(e) => setMtpPub4(e.target.value)} /></label>
                <label>Public IPv6<input value={mtpPub6} onChange={(e) => setMtpPub6(e.target.value)} /></label>
                <label className="sw"><span>Domain fronting PROXY</span><input type="checkbox" checked={mtpFrontProxy} onChange={(e) => setMtpFrontProxy(e.target.checked)} /></label>
                <label className="sw"><span>Accept PROXY protocol</span><input type="checkbox" checked={mtpAcceptProxy} onChange={(e) => setMtpAcceptProxy(e.target.checked)} /></label>
                <label className="sw"><span>Debug logging</span><input type="checkbox" checked={mtpDebug} onChange={(e) => setMtpDebug(e.target.checked)} /></label>
                <label className="sw"><span>Route through Xray</span><input type="checkbox" checked={mtpRouteXray} onChange={(e) => setMtpRouteXray(e.target.checked)} /></label>
              </div>
            )}

            {protocol === 'tuic' && (
              <div className="grid">
                <label>Public Key<input value={tuicPubKey} onChange={(e) => setTuicPubKey(e.target.value)} /></label>
                <label>Private Key<input value={tuicPrivKey} onChange={(e) => setTuicPrivKey(e.target.value)} /></label>
                <label>Congestion Control
                  <select value={tuicCong} onChange={(e) => setTuicCong(e.target.value)}>
                    <option value="bbr">BBR</option><option value="cubic">CUBIC</option><option value="new_reno">New Reno</option>
                  </select>
                </label>
                <label>SNI<input value={tuicSni} onChange={(e) => setTuicSni(e.target.value)} /></label>
                <label>UDP Relay Mode
                  <select value={tuicUdpMode} onChange={(e) => setTuicUdpMode(e.target.value)}>
                    <option value="native">Native (Recommended)</option><option value="quic">QUIC</option>
                  </select>
                </label>
                <label>ALPN
                  <div className="chips">
                    {['h3', 'spdy/3.1', 'h2'].map((a) => (
                      <button key={a} type="button" className={`chip ${tuicAlpn.includes(a) ? 'on' : ''}`} onClick={() => toggleArr(tuicAlpn, setTuicAlpn, a)}>{a}</button>
                    ))}
                  </div>
                </label>
                <label className="sw"><span>Zero-RTT Handshake</span><input type="checkbox" checked={tuicZeroRtt} onChange={(e) => setTuicZeroRtt(e.target.checked)} /></label>
                <label>Log Level<select value={tuicLog} onChange={(e) => setTuicLog(e.target.value)}>{['info', 'warn', 'error', 'debug'].map((l) => <option key={l} value={l}>{l}</option>)}</select></label>
                <label>Max Idle Time (s)<input type="number" value={tuicIdle} onChange={(e) => setTuicIdle(Number(e.target.value))} /></label>
                <label>Auth Timeout (s)<input type="number" value={tuicAuthTo} onChange={(e) => setTuicAuthTo(Number(e.target.value))} /></label>
                <label>Max UDP Packet Size<input type="number" value={tuicMaxPkt} onChange={(e) => setTuicMaxPkt(Number(e.target.value))} /></label>
              </div>
            )}

            {protocol === 'masque' && (
              <div className="grid">
                <label>Address pool<input value={masquePool} onChange={(e) => setMasquePool(e.target.value)} /></label>
                <label>MTU<input type="number" value={masqueMtu} onChange={(e) => setMasqueMtu(Number(e.target.value))} /></label>
              </div>
            )}

            {protocol === 'hysteria' && (
              <div className="sub-box">{fa ? 'تنظیمات پهنای باند، Masquerade و Salamander در تب Stream و TLS در تب Security قرار دارند.' : 'Hysteria2 masquerade, QUIC & Salamander masks are in Stream, and TLS is in Security.'}</div>
            )}
          </div>
        )}

        {tab === 'stream' && (
          <div className="sub-box">
            {['vless', 'vmess', 'trojan', 'shadowsocks'].includes(protocol) && (
              <>
                <label>Transmission
                  <select value={network} onChange={(e) => setNetwork(e.target.value as Transmission)}>
                    <option value="raw">RAW</option>
                    <option value="kcp">mKCP</option>
                    <option value="ws">WebSocket</option>
                    <option value="grpc">gRPC</option>
                    <option value="httpupgrade">HTTPUpgrade</option>
                    <option value="xhttp">XHTTP</option>
                    <option value="xdrive">XDRIVE</option>
                  </select>
                </label>

                {network === 'raw' && (
                  <div className="sub-box">
                    <label className="sw"><span>Proxy Protocol</span><input type="checkbox" checked={rawProxyProto} onChange={(e) => setRawProxyProto(e.target.checked)} /></label>
                    <label className="sw"><span>HTTP Obfuscation</span><input type="checkbox" checked={rawHttpObfs} onChange={(e) => setRawHttpObfs(e.target.checked)} /></label>
                    {rawHttpObfs && (
                      <div className="grid">
                        <label>Request Method<input value={rawReqMethod} onChange={(e) => setRawReqMethod(e.target.value)} /></label>
                        <label>Request Path<input value={rawReqPath} onChange={(e) => setRawReqPath(e.target.value)} /></label>
                        <label>Response Status<input value={rawRespStatus} onChange={(e) => setRawRespStatus(e.target.value)} /></label>
                      </div>
                    )}
                  </div>
                )}

                {network === 'kcp' && (
                  <div className="grid">
                    <label>MTU<input type="number" value={kcpMtu} onChange={(e) => setKcpMtu(Number(e.target.value))} /></label>
                    <label>TTI (ms)<input type="number" value={kcpTti} onChange={(e) => setKcpTti(Number(e.target.value))} /></label>
                    <label>Uplink (MB/s)<input type="number" value={kcpUp} onChange={(e) => setKcpUp(Number(e.target.value))} /></label>
                    <label>Downlink (MB/s)<input type="number" value={kcpDown} onChange={(e) => setKcpDown(Number(e.target.value))} /></label>
                    <label>CWND Multiplier<input type="number" value={kcpCwnd} onChange={(e) => setKcpCwnd(Number(e.target.value))} /></label>
                    <label>Max Sending Window<input type="number" value={kcpWin} onChange={(e) => setKcpWin(Number(e.target.value))} /></label>
                  </div>
                )}

                {(network === 'ws' || network === 'httpupgrade') && (
                  <div className="grid">
                    <label>Host<input value={wsHost} onChange={(e) => setWsHost(e.target.value)} /></label>
                    <label>Path<input value={wsPath} onChange={(e) => setWsPath(e.target.value)} /></label>
                    {network === 'ws' && <label>Heartbeat Period<input type="number" value={wsHb} onChange={(e) => setWsHb(Number(e.target.value))} /></label>}
                    <label className="sw"><span>Proxy Protocol</span><input type="checkbox" checked={wsProxy} onChange={(e) => setWsProxy(e.target.checked)} /></label>
                  </div>
                )}

                {network === 'grpc' && (
                  <div className="grid">
                    <label>Service Name<input value={grpcService} onChange={(e) => setGrpcService(e.target.value)} /></label>
                    <label>Authority<input value={grpcAuth} onChange={(e) => setGrpcAuth(e.target.value)} /></label>
                    <label className="sw"><span>Multi Mode</span><input type="checkbox" checked={grpcMulti} onChange={(e) => setGrpcMulti(e.target.checked)} /></label>
                  </div>
                )}

                {network === 'xhttp' && (
                  <div className="sub-box">
                    <div className="grid">
                      <label>Host<input value={xhttpHost} onChange={(e) => setXhttpHost(e.target.value)} /></label>
                      <label>Path<input value={xhttpPath} onChange={(e) => setXhttpPath(e.target.value)} /></label>
                      <label>Mode
                        <select value={xhttpMode} onChange={(e) => setXhttpMode(e.target.value)}>
                          {['auto', 'packet-up', 'stream-up', 'stream-one'].map((m) => <option key={m} value={m}>{m}</option>)}
                        </select>
                      </label>
                      <label>Max Upload Size (Byte)<input type="number" value={xhttpMaxUp} onChange={(e) => setXhttpMaxUp(Number(e.target.value))} /></label>
                      <label>Max Buffered Upload<input type="number" value={xhttpBufUp} onChange={(e) => setXhttpBufUp(Number(e.target.value))} /></label>
                      <label>Min upload interval (ms)<input type="number" value={xhttpMinInt} onChange={(e) => setXhttpMinInt(Number(e.target.value))} /></label>
                      <label>Padding Bytes<input value={xhttpPad} onChange={(e) => setXhttpPad(e.target.value)} /></label>
                      <label>Uplink HTTP Method
                        <select value={xhttpMethod} onChange={(e) => setXhttpMethod(e.target.value)}>
                          <option value="">Default (POST)</option>
                          {['POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS', 'GET', 'HEAD'].map((m) => <option key={m} value={m}>{m}</option>)}
                        </select>
                      </label>
                      <label>Session Placement
                        <select value={xhttpSessPlace} onChange={(e) => setXhttpSessPlace(e.target.value)}>
                          <option value="">Default (path)</option><option value="path">path</option><option value="header">header</option><option value="cookie">cookie</option><option value="query">query</option>
                        </select>
                      </label>
                      <label>Sequence Placement
                        <select value={xhttpSeqPlace} onChange={(e) => setXhttpSeqPlace(e.target.value)}>
                          <option value="">Default (path)</option><option value="path">path</option><option value="header">header</option><option value="cookie">cookie</option><option value="query">query</option>
                        </select>
                      </label>
                    </div>
                    <label className="sw"><span>Padding Obfs Mode</span><input type="checkbox" checked={xhttpPadObfs} onChange={(e) => setXhttpPadObfs(e.target.checked)} /></label>
                    <label className="sw"><span>No SSE Header</span><input type="checkbox" checked={xhttpNoSse} onChange={(e) => setXhttpNoSse(e.target.checked)} /></label>
                    <label className="sw"><span>No gRPC Header</span><input type="checkbox" checked={xhttpNoGrpc} onChange={(e) => setXhttpNoGrpc(e.target.checked)} /></label>
                    <label className="sw"><span>Use separate download</span><input type="checkbox" checked={xhttpSepDl} onChange={(e) => setXhttpSepDl(e.target.checked)} /></label>
                    {xhttpSepDl && (
                      <div className="grid">
                        <label>DL Address<input value={xhttpDlAddr} onChange={(e) => setXhttpDlAddr(e.target.value)} /></label>
                        <label>DL Port<input type="number" value={xhttpDlPort} onChange={(e) => setXhttpDlPort(Number(e.target.value))} /></label>
                        <label>DL Path<input value={xhttpDlPath} onChange={(e) => setXhttpDlPath(e.target.value)} /></label>
                        <label>DL Security<select value={xhttpDlSec} onChange={(e) => setXhttpDlSec(e.target.value as SecurityType)}><option value="none">none</option><option value="tls">tls</option><option value="reality">reality</option></select></label>
                        <label>DL SNI<input value={xhttpDlSni} onChange={(e) => setXhttpDlSni(e.target.value)} /></label>
                      </div>
                    )}
                    <label className="sw"><span>XMUX</span><input type="checkbox" checked={xhttpXmux} onChange={(e) => setXhttpXmux(e.target.checked)} /></label>
                    {xhttpXmux && (
                      <div className="grid">
                        <label>Max connections<input value={xmuxMaxConn} onChange={(e) => setXmuxMaxConn(e.target.value)} /></label>
                        <label>Max request times<input value={xmuxMaxReq} onChange={(e) => setXmuxMaxReq(e.target.value)} /></label>
                        <label>Max reusable secs<input value={xmuxMaxSecs} onChange={(e) => setXmuxMaxSecs(e.target.value)} /></label>
                      </div>
                    )}
                    <label className="sw"><span>QUIC Params</span><input type="checkbox" checked={quicOn} onChange={(e) => setQuicOn(e.target.checked)} /></label>
                    {quicOn && (
                      <div className="grid">
                        <label>Congestion<select value={quicCong} onChange={(e) => setQuicCong(e.target.value)}><option value="reno">Reno</option><option value="bbr">BBR</option><option value="brutal">Brutal</option><option value="force-brutal">Force Brutal</option></select></label>
                        <label>Max Idle Timeout (s)<input type="number" value={quicIdle} onChange={(e) => setQuicIdle(Number(e.target.value))} /></label>
                        <label>Keep Alive Period (s)<input type="number" value={quicKeep} onChange={(e) => setQuicKeep(Number(e.target.value))} /></label>
                      </div>
                    )}
                  </div>
                )}

                {network === 'xdrive' && (
                  <div className="grid">
                    <label>Storage service
                      <select value={xdriveSvc} onChange={(e) => setXdriveSvc(e.target.value)}>
                        <option value="gdrive">Google Drive</option><option value="local">Local folder</option><option value="s3">S3</option><option value="custom">Custom template</option>
                      </select>
                    </label>
                    <label>Remote folder<input value={xdriveFolder} onChange={(e) => setXdriveFolder(e.target.value)} /></label>
                    <label>Front address<input value={xdriveFrontAddr} onChange={(e) => setXdriveFrontAddr(e.target.value)} /></label>
                    <label>Front port<input type="number" value={xdriveFrontPort} onChange={(e) => setXdriveFrontPort(Number(e.target.value))} /></label>
                    <label>Segment size (bytes)<input type="number" value={xdriveSeg} onChange={(e) => setXdriveSeg(Number(e.target.value))} /></label>
                  </div>
                )}
              </>
            )}

            {protocol === 'hysteria' && (
              <div className="sub-box">
                <div className="grid">
                  <label>Version<input value="2" disabled /></label>
                  <label>UDP idle timeout (s)<input type="number" value={hyIdle} onChange={(e) => setHyIdle(Number(e.target.value))} /></label>
                </div>
                <label className="sw"><span>Masquerade</span><input type="checkbox" checked={hyMasq} onChange={(e) => setHyMasq(e.target.checked)} /></label>
                {hyMasq && (
                  <div className="grid">
                    <label>Type<select value={hyMasqType} onChange={(e) => setHyMasqType(e.target.value)}><option value="404">default (404 page)</option><option value="proxy">proxy</option><option value="file">file</option><option value="string">string</option></select></label>
                    <label>Target / Directory / Body<input value={hyMasqUrl} onChange={(e) => setHyMasqUrl(e.target.value)} /></label>
                  </div>
                )}
              </div>
            )}

            {protocol === 'masque' && (
              <label>Path<input value={masquePath} onChange={(e) => setMasquePath(e.target.value)} /></label>
            )}

            {/* Shared Sockopt */}
            <div className="sub-box">
              <label className="sw"><span>Sockopt</span><input type="checkbox" checked={sockOn} onChange={(e) => setSockOn(e.target.checked)} /></label>
              {sockOn && (
                <>
                  <div className="chips">
                    {(['off', 'cf', 'proxy'] as const).map((m) => (
                      <button key={m} type="button" className={`chip ${realIpMode === m ? 'on' : ''}`} onClick={() => setRealIpMode(m)}>
                        {m === 'off' ? 'Off / direct' : m === 'cf' ? 'Cloudflare CDN' : 'L4 relay / PROXY'}
                      </button>
                    ))}
                  </div>
                  <div className="grid">
                    <label>Route Mark<input type="number" value={sockMark} onChange={(e) => setSockMark(Number(e.target.value))} /></label>
                    <label>TCP Congestion<select value={sockCong} onChange={(e) => setSockCong(e.target.value)}><option value="bbr">bbr</option><option value="cubic">cubic</option><option value="reno">reno</option></select></label>
                    <label>TProxy<select value={sockTproxy} onChange={(e) => setSockTproxy(e.target.value)}><option value="off">Off</option><option value="redirect">Redirect</option><option value="tproxy">TProxy</option></select></label>
                    <label className="sw"><span>Proxy Protocol</span><input type="checkbox" checked={sockProxy} onChange={(e) => setSockProxy(e.target.checked)} /></label>
                    <label className="sw"><span>TCP Fast Open</span><input type="checkbox" checked={sockTfo} onChange={(e) => setSockTfo(e.target.checked)} /></label>
                    <label className="sw"><span>V6 Only</span><input type="checkbox" checked={sockV6Only} onChange={(e) => setSockV6Only(e.target.checked)} /></label>
                  </div>
                </>
              )}
            </div>

            {/* TCP / UDP Masks */}
            <div className="sub-box">
              <div className="sec-title">
                <span>{network === 'kcp' || protocol === 'wireguard' || protocol === 'hysteria' ? 'UDP Masks' : 'TCP Masks'}</span>
                <button type="button" onClick={() => {
                  if (network === 'kcp' || protocol === 'wireguard' || protocol === 'hysteria') {
                    setUdpMasks([...udpMasks, { type: protocol === 'hysteria' ? 'salamander' : 'mkcp-original', password: randHex(8) }]);
                  } else {
                    setTcpMasks([...tcpMasks, { type: 'fragment', packets: '1-3', length: '100-200', interval: '10-20' }]);
                  }
                }}>+ Add Mask</button>
              </div>
              {tcpMasks.map((m, i) => (
                <div key={i} className="inline-row">
                  <label>Type
                    <select value={m.type} onChange={(e) => { const n = [...tcpMasks]; n[i].type = e.target.value; setTcpMasks(n); }}>
                      <option value="fragment">Fragment</option><option value="header-custom">Header Custom</option><option value="sudoku">Sudoku</option><option value="xmc">XMC (Minecraft)</option><option value="filter">Filter (source IPs)</option>
                    </select>
                  </label>
                  <label>Packets<input value={m.packets || ''} onChange={(e) => { const n = [...tcpMasks]; n[i].packets = e.target.value; setTcpMasks(n); }} /></label>
                  <label>Lengths<input value={m.length || ''} onChange={(e) => { const n = [...tcpMasks]; n[i].length = e.target.value; setTcpMasks(n); }} /></label>
                  <button type="button" className="act del" onClick={() => setTcpMasks(tcpMasks.filter((_, idx) => idx !== i))}>✕</button>
                </div>
              ))}
              {udpMasks.map((m, i) => (
                <div key={i} className="inline-row">
                  <label>Type
                    <select value={m.type} onChange={(e) => { const n = [...udpMasks]; n[i].type = e.target.value; setUdpMasks(n); }}>
                      <option value="salamander">Salamander (Hysteria2)</option><option value="mkcp-original">mKCP Legacy</option><option value="xdns">xDNS</option><option value="xicmp">xICMP</option><option value="realm">Realm</option><option value="noise">Noise</option><option value="sudoku">Sudoku</option><option value="filter">Filter</option>
                    </select>
                  </label>
                  <label>Value / Password<input value={m.password || ''} onChange={(e) => { const n = [...udpMasks]; n[i].password = e.target.value; setUdpMasks(n); }} /></label>
                  <button type="button" className="act del" onClick={() => setUdpMasks(udpMasks.filter((_, idx) => idx !== i))}>✕</button>
                </div>
              ))}
            </div>
          </div>
        )}

        {tab === 'security' && (
          <div className="sub-box">
            <div className="chips">
              {(['none', 'tls', 'reality'] as SecurityType[]).filter((s) => !(protocol === 'hysteria' || protocol === 'masque') || s === 'tls').map((s) => (
                <button key={s} type="button" className={`chip ${security === s ? 'on' : ''}`} onClick={() => setSecurity(s)}>
                  {s.toUpperCase()}
                </button>
              ))}
            </div>

            {security === 'tls' && (
              <div className="sub-box">
                <div className="grid">
                  <label>SNI<input value={tlsSni} onChange={(e) => setTlsSni(e.target.value)} /></label>
                  <label>Cipher Suites
                    <select value={tlsCipher} onChange={(e) => setTlsCipher(e.target.value)}>
                      {CIPHERS.map((c) => <option key={c} value={c}>{c}</option>)}
                    </select>
                  </label>
                  <label>Min Version<select value={tlsMinVer} onChange={(e) => setTlsMinVer(e.target.value)}>{['1.0', '1.1', '1.2', '1.3'].map((v) => <option key={v} value={v}>{v}</option>)}</select></label>
                  <label>Max Version<select value={tlsMaxVer} onChange={(e) => setTlsMaxVer(e.target.value)}>{['1.0', '1.1', '1.2', '1.3'].map((v) => <option key={v} value={v}>{v}</option>)}</select></label>
                  <label>uTLS<select value={tlsUtls} onChange={(e) => setTlsUtls(e.target.value)}>{UTLS_LIST.map((u) => <option key={u} value={u}>{u}</option>)}</select></label>
                  <label>Master Key Log<input value={tlsMasterLog} onChange={(e) => setTlsMasterLog(e.target.value)} /></label>
                  <label>Pinned Peer Cert SHA-256<input value={tlsPinned} onChange={(e) => setTlsPinned(e.target.value)} /></label>
                  <label>Verify Peer Cert By Name<input value={tlsVerifyName} onChange={(e) => setTlsVerifyName(e.target.value)} /></label>
                </div>
                <div className="row">
                  <small>ALPN:</small>
                  {['h3', 'h2', 'http/1.1'].map((a) => (
                    <button key={a} type="button" className={`chip ${tlsAlpn.includes(a) ? 'on' : ''}`} onClick={() => toggleArr(tlsAlpn, setTlsAlpn, a)}>{a}</button>
                  ))}
                </div>
                <div className="row">
                  <small>Curve Preferences:</small>
                  {['X25519MLKEM768', 'X25519', 'P-256', 'P-384', 'P-521'].map((c) => (
                    <button key={c} type="button" className={`chip ${tlsCurves.includes(c) ? 'on' : ''}`} onClick={() => toggleArr(tlsCurves, setTlsCurves, c)}>{c}</button>
                  ))}
                </div>
                <label className="sw"><span>Reject Unknown SNI</span><input type="checkbox" checked={tlsRejectSni} onChange={(e) => setTlsRejectSni(e.target.checked)} /></label>
                <label className="sw"><span>Disable System Root</span><input type="checkbox" checked={tlsDisableRoot} onChange={(e) => setTlsDisableRoot(e.target.checked)} /></label>
                <label className="sw"><span>Session Resumption</span><input type="checkbox" checked={tlsSessRes} onChange={(e) => setTlsSessRes(e.target.checked)} /></label>

                <div className="sec-title">
                  <span>Digital Certificate</span>
                  <button type="button" onClick={() => setTlsCerts([...tlsCerts, { certificateFile: '', keyFile: '', ocspStapling: 0, oneTimeLoading: false, usage: 'encipherment' }])}>+ Add</button>
                </div>
                {tlsCerts.map((c, i) => (
                  <div key={i} className="inline-row">
                    <label>Public Key Path<input value={c.certificateFile || ''} onChange={(e) => { const n = [...tlsCerts]; n[i].certificateFile = e.target.value; setTlsCerts(n); }} /></label>
                    <label>Private Key Path<input value={c.keyFile || ''} onChange={(e) => { const n = [...tlsCerts]; n[i].keyFile = e.target.value; setTlsCerts(n); }} /></label>
                    <label>Usage<select value={c.usage || 'encipherment'} onChange={(e) => { const n = [...tlsCerts]; n[i].usage = e.target.value; setTlsCerts(n); }}><option value="encipherment">encipherment</option><option value="verify">verify</option><option value="issue">issue</option></select></label>
                    <button type="button" className="act del" onClick={() => setTlsCerts(tlsCerts.filter((_, idx) => idx !== i))}>✕</button>
                  </div>
                ))}

                <div className="inline-row">
                  <label>ECH Preset
                    <select value={echPreset} onChange={(e) => setEchPreset(e.target.value)}>
                      {ECH_PRESETS.map((p) => <option key={p} value={p}>{p}</option>)}
                    </select>
                  </label>
                  <button type="button" onClick={() => setEchConfig(echPreset)}>Apply ECH</button>
                </div>
                <div className="grid">
                  <label>ECH config list<input value={echConfig} onChange={(e) => setEchConfig(e.target.value)} /></label>
                  <label>ECH key<input value={echKey} onChange={(e) => setEchKey(e.target.value)} /></label>
                </div>
              </div>
            )}

            {security === 'reality' && (
              <div className="sub-box">
                <div className="grid">
                  <label className="sw"><span>Show</span><input type="checkbox" checked={relShow} onChange={(e) => setRelShow(e.target.checked)} /></label>
                  <label>Xver<input type="number" value={relXver} onChange={(e) => setRelXver(Number(e.target.value))} /></label>
                  <label>uTLS<select value={relUtls} onChange={(e) => setRelUtls(e.target.value)}>{UTLS_LIST.filter((u) => u !== 'none').map((u) => <option key={u} value={u}>{u}</option>)}</select></label>
                  <label>Target<input value={relTarget} onChange={(e) => setRelTarget(e.target.value)} placeholder="example.com:443" /></label>
                  <label>SNI (comma separated)<input value={relSni} onChange={(e) => setRelSni(e.target.value)} /></label>
                  <label>Max Time Diff (ms)<input type="number" value={relMaxTime} onChange={(e) => setRelMaxTime(Number(e.target.value))} /></label>
                  <label>Min Client Ver<input value={relMinVer} onChange={(e) => setRelMinVer(e.target.value)} /></label>
                  <label>Max Client Ver<input value={relMaxVer} onChange={(e) => setRelMaxVer(e.target.value)} /></label>
                  <label>Short IDs
                    <div className="inline-row">
                      <input value={relShortIds} onChange={(e) => setRelShortIds(e.target.value)} />
                      <button type="button" onClick={() => setRelShortIds(randHex(4))}>Regenerate</button>
                    </div>
                  </label>
                  <label>SpiderX
                    <div className="inline-row">
                      <input value={relSpiderX} onChange={(e) => setRelSpiderX(e.target.value)} />
                      <button type="button" onClick={() => setRelSpiderX(`/${randHex(4)}`)}>Regenerate</button>
                    </div>
                  </label>
                  <label>Public Key<input value={relPub} onChange={(e) => setRelPub(e.target.value)} /></label>
                  <label>Private Key<input value={relPriv} onChange={(e) => setRelPriv(e.target.value)} /></label>
                  <label>mldsa65 Seed<input value={relMldsaSeed} onChange={(e) => setRelMldsaSeed(e.target.value)} /></label>
                  <label>mldsa65 Verify<input value={relMldsaVerify} onChange={(e) => setRelMldsaVerify(e.target.value)} /></label>
                </div>
                <div className="row">
                  <button type="button" className="pri" onClick={async () => {
                    const k = await keygen('reality');
                    if (k) { setRelPub(k.public_key || k.public || ''); setRelPriv(k.private_key || k.private || ''); }
                  }}>Get New Cert</button>
                  <button type="button" onClick={() => { setRelPub(''); setRelPriv(''); }}>Clear</button>
                  <label className="sw" style={{ marginInlineStart: 'auto' }}>
                    <span>Keep REALITY working (Auto replace)</span>
                    <input type="checkbox" checked={relAutoReplace} onChange={(e) => setRelAutoReplace(e.target.checked)} />
                  </label>
                </div>
              </div>
            )}
          </div>
        )}

        {tab === 'sniffing' && (
          <div className="sub-box">
            <label className="sw"><span>Enabled</span><input type="checkbox" checked={sniffOn} onChange={(e) => setSniffOn(e.target.checked)} /></label>
            {sniffOn && (
              <>
                <div className="row">
                  <small>Destination override:</small>
                  {['http', 'tls', 'quic', 'fakedns'].map((d) => (
                    <button key={d} type="button" className={`chip ${sniffDest.includes(d) ? 'on' : ''}`} onClick={() => toggleArr(sniffDest, setSniffDest, d)}>{d.toUpperCase()}</button>
                  ))}
                </div>
                <label className="sw"><span>Metadata only</span><input type="checkbox" checked={sniffMetaOnly} onChange={(e) => setSniffMetaOnly(e.target.checked)} /></label>
                <label className="sw"><span>Route only</span><input type="checkbox" checked={sniffRouteOnly} onChange={(e) => setSniffRouteOnly(e.target.checked)} /></label>
                <div className="grid">
                  <label>IPs excluded<input value={sniffIpsEx} onChange={(e) => setSniffIpsEx(e.target.value)} placeholder="IP/CIDR/geoip:*/ext:*" /></label>
                  <label>Domains excluded<input value={sniffDomEx} onChange={(e) => setSniffDomEx(e.target.value)} placeholder="domain:*/ext:*" /></label>
                </div>
              </>
            )}
          </div>
        )}

        {tab === 'advanced' && (
          <div className="sub-box">
            <div className="chips">
              {(['all', 'settings', 'stream', 'sniffing'] as const).map((s) => (
                <button key={s} type="button" className={`chip ${advSec === s ? 'on' : ''}`} onClick={() => { setAdvSec(s); setManualJson(null); }}>
                  {s.toUpperCase()}
                </button>
              ))}
            </div>
            <textarea
              value={manualJson ?? jsonPreview}
              onChange={(e) => { if (advSec === 'all') setManualJson(e.target.value); }}
              readOnly={advSec !== 'all'}
              spellCheck={false}
            />
          </div>
        )}

        <div className="row" style={{ justifyContent: 'flex-end', marginTop: 8 }}>
          <button type="button" onClick={handleValidate}>{fa ? 'تست اعتبارسنجی' : 'Validate'}</button>
          <button type="button" onClick={onClose}>{fa ? 'بستن' : 'Close'}</button>
          <button type="button" className="pri" onClick={handleSave}>
            {isEdit ? (fa ? 'ذخیره تغییرات' : 'Save Changes') : (fa ? 'ساخت اینباند' : 'Create')}
          </button>
        </div>
      </div>
    </div>
  );
}
