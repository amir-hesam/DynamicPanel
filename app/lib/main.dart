import 'package:flutter/material.dart';
import 'services/api_service.dart';
import 'services/core_runner.dart';

void main() {
  runApp(const DynamicPanelApp());
}

class DynamicPanelApp extends StatefulWidget {
  const DynamicPanelApp({super.key});

  @override
  State<DynamicPanelApp> createState() => _DynamicPanelAppState();
}

class _DynamicPanelAppState extends State<DynamicPanelApp> {
  bool _isPersian = true;
  bool _connected = false;
  bool _killSwitch = false;
  bool _directLocal = true;
  String _dns = '1.1.1.1';
  String _brandName = 'DynamicPanel';
  Color _primary = const Color(0xFF2563EB);
  Color _accent = const Color(0xFF1E293B);
  String? _logoUrl;
  String? _announcement;
  String? _supportUrl;

  final _api = ApiService();
  final _runner = CoreRunner();
  final _userCtrl = TextEditingController();
  final _passCtrl = TextEditingController();
  final _urlCtrl = TextEditingController(text: 'https://127.0.0.1:8443');

  Map<String, dynamic>? _session;
  List<dynamic> _configs = [];
  int _selectedIdx = 0;
  final Map<int, int> _latencies = {};
  String? _error;

  Color _parseHexColor(String? hex, Color fallback) {
    if (hex == null || hex.isEmpty) return fallback;
    final clean = hex.replaceFirst('#', '').trim();
    if (clean.length == 6) {
      final val = int.tryParse('FF$clean', radix: 16);
      if (val != null) return Color(val);
    }
    return fallback;
  }

  Future<void> _login() async {
    setState(() => _error = null);
    try {
      final res = await _api.login(
        baseUrl: _urlCtrl.text.trim(),
        username: _userCtrl.text.trim(),
        password: _passCtrl.text,
        deviceId: 'dp-device-1',
      );
      setState(() {
        _session = res['client'] as Map<String, dynamic>?;
        _configs = (res['configs'] as List<dynamic>?) ?? [];
        final branding = res['branding'] as Map<String, dynamic>?;
        if (branding != null) {
          final name = branding['brand_name'] as String? ?? '';
          if (name.isNotEmpty) _brandName = name;
          _primary = _parseHexColor(branding['primary_color'] as String?, _primary);
          _accent = _parseHexColor(branding['accent_color'] as String?, _accent);
          final logo = branding['logo_url'] as String? ?? '';
          _logoUrl = logo.isNotEmpty ? logo : null;
          final ann = branding['announcement'] as String? ?? '';
          _announcement = ann.isNotEmpty ? ann : null;
          final sup = branding['support_url'] as String? ?? '';
          _supportUrl = sup.isNotEmpty ? sup : null;
        }
      });
    } catch (e) {
      setState(() => _error = e.toString());
    }
  }

  Future<void> _pingAll() async {
    for (var i = 0; i < _configs.length; i++) {
      final c = _configs[i] as Map<String, dynamic>;
      final ms = await _api.measureLatencyMs(c['server'] as String, c['port'] as int);
      if (mounted) {
        setState(() => _latencies[i] = ms);
      }
    }
    // Auto-select fastest reachable server
    var bestIdx = _selectedIdx;
    var bestMs = 999999;
    _latencies.forEach((idx, ms) {
      if (ms > 0 && ms < bestMs) {
        bestMs = ms;
        bestIdx = idx;
      }
    });
    if (mounted) setState(() => _selectedIdx = bestIdx);
  }

  Future<void> _toggleConnect() async {
    if (_connected) {
      await _runner.stop();
      setState(() => _connected = false);
      return;
    }
    if (_configs.isEmpty) return;
    final selected = _configs[_selectedIdx] as Map<String, dynamic>;
    await _runner.start(
      coreType: selected['core'] as String,
      configPath: 'active_core.json',
      killSwitch: _killSwitch,
      dnsServer: _dns,
    );
    setState(() => _connected = true);
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: _brandName,
      theme: ThemeData.dark().copyWith(
        colorScheme: ColorScheme.dark(primary: _primary, secondary: _accent),
        appBarTheme: AppBarTheme(backgroundColor: _accent),
      ),
      home: Directionality(
        textDirection: _isPersian ? TextDirection.rtl : TextDirection.ltr,
        child: Scaffold(
          appBar: AppBar(
            title: Text(_brandName),
            actions: [
              TextButton(
                onPressed: () => setState(() => _isPersian = !_isPersian),
                child: Text(_isPersian ? 'EN' : 'فا'),
              ),
            ],
          ),
          body: Padding(
            padding: const EdgeInsets.all(16),
            child: _session == null ? _buildLogin() : _buildHome(),
          ),
        ),
      ),
    );
  }

  Widget _buildLogin() {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (_error != null)
          Text(_error!, style: const TextStyle(color: Colors.redAccent)),
        TextField(
          controller: _urlCtrl,
          decoration: InputDecoration(
            labelText: _isPersian ? 'آدرس پنل (اختیاری)' : 'Server URL (optional)',
          ),
        ),
        TextField(
          controller: _userCtrl,
          decoration: InputDecoration(
            labelText: _isPersian ? 'نام کاربری' : 'Username',
          ),
        ),
        TextField(
          controller: _passCtrl,
          obscureText: true,
          decoration: InputDecoration(
            labelText: _isPersian ? 'رمز عبور' : 'Password',
          ),
        ),
        const SizedBox(height: 16),
        ElevatedButton(
          onPressed: _login,
          child: Text(_isPersian ? 'ورود' : 'Sign In'),
        ),
      ],
    );
  }

  Widget _buildHome() {
    final used = (_session?['used_bytes'] as int? ?? 0) / (1024 * 1024 * 1024);
    final quota = (_session?['quota_bytes'] as int? ?? 0) / (1024 * 1024 * 1024);
    return ListView(
      children: [
        if (_announcement != null)
          Card(
            color: _accent,
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Text(_announcement!),
            ),
          ),
        Card(
          child: ListTile(
            leading: _logoUrl != null
                ? Image.network(_logoUrl!, width: 36, height: 36, errorBuilder: (_, __, ___) => const Icon(Icons.shield))
                : const Icon(Icons.shield),
            title: Text(_session?['username'] as String? ?? ''),
            subtitle: Text(
              _isPersian
                  ? 'مصرف: ${used.toStringAsFixed(2)} / ${quota.toStringAsFixed(2)} GB'
                  : 'Usage: ${used.toStringAsFixed(2)} / ${quota.toStringAsFixed(2)} GB',
            ),
            trailing: ElevatedButton(
              onPressed: _toggleConnect,
              child: Text(_connected
                  ? (_isPersian ? 'قطع' : 'Disconnect')
                  : (_isPersian ? 'اتصال' : 'Connect')),
            ),
          ),
        ),
        if (_supportUrl != null)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: Text(
              _isPersian ? 'پشتیبانی: $_supportUrl' : 'Support: $_supportUrl',
              style: const TextStyle(fontSize: 12, color: Colors.white70),
            ),
          ),
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            Text(_isPersian ? 'سرورها (تست تأخیر)' : 'Servers (Latency)'),
            TextButton(
              onPressed: _pingAll,
              child: Text(_isPersian ? 'تست پینگ' : 'Ping'),
            ),
          ],
        ),
        ...List.generate(_configs.length, (i) {
          final c = _configs[i] as Map<String, dynamic>;
          final ms = _latencies[i];
          return RadioListTile<int>(
            value: i,
            groupValue: _selectedIdx,
            onChanged: (v) => setState(() => _selectedIdx = v ?? 0),
            title: Text('${c['tag']} (${c['core']})'),
            subtitle: Text(ms == null ? '' : (ms < 0 ? 'timeout' : '${ms}ms')),
          );
        }),
        SwitchListTile(
          value: _killSwitch,
          onChanged: (v) => setState(() => _killSwitch = v),
          title: const Text('Kill Switch'),
        ),
        SwitchListTile(
          value: _directLocal,
          onChanged: (v) => setState(() => _directLocal = v),
          title: Text(_isPersian ? 'عبور مستقیم سایت‌های داخلی' : 'Direct Local Sites'),
        ),
        ListTile(
          title: const Text('DNS'),
          subtitle: Text(_dns),
          onTap: () => setState(() => _dns = _dns == '1.1.1.1' ? '8.8.8.8' : '1.1.1.1'),
        ),
      ],
    );
  }
}
