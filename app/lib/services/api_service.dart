import 'dart:convert';
import 'dart:io';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'discovery_service.dart';

/// APP-01, APP-07, APP-09: Client authentication, encrypted config storage
/// (Android Keystore / Windows DPAPI), and reseller branding sync.
class ApiService {
  static const _storage = FlutterSecureStorage();
  static const _configsKey = 'dp_encrypted_configs';
  static const _tokenKey = 'dp_app_token';

  Future<Map<String, dynamic>> login({
    required String baseUrl,
    required String username,
    required String password,
    required String deviceId,
    String? pinnedFingerprint,
  }) async {
    final client = DiscoveryService.createPinnedHttpClient(pinnedFingerprint);
    try {
      final req = await client.postUrl(Uri.parse('$baseUrl/api/v1/app/login'));
      req.headers.contentType = ContentType.json;
      req.write(jsonEncode({
        'username': username,
        'password': password,
        'device_id': deviceId,
        'device_name': Platform.localHostname,
        'platform': Platform.operatingSystem,
      }));
      final resp = await req.close();
      final body = await utf8.decoder.bind(resp).join();
      final data = jsonDecode(body) as Map<String, dynamic>;
      if (resp.statusCode != 200) {
        throw Exception(data['error']?['message'] ?? 'Login failed');
      }
      await _storage.write(key: _tokenKey, value: data['app_token'] as String);
      await _storage.write(key: _configsKey, value: jsonEncode(data['configs']));
      return data;
    } finally {
      client.close();
    }
  }

  Future<List<dynamic>> loadCachedConfigs() async {
    final raw = await _storage.read(key: _configsKey);
    if (raw == null) return [];
    return jsonDecode(raw) as List<dynamic>;
  }

  Future<int> measureLatencyMs(String host, int port) async {
    final sw = Stopwatch()..start();
    try {
      final sock = await Socket.connect(host, port, timeout: const Duration(seconds: 3));
      sock.destroy();
      sw.stop();
      return sw.elapsedMilliseconds;
    } catch (_) {
      return -1;
    }
  }
}
