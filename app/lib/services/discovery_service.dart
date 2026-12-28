import 'dart:io';
import 'package:crypto/crypto.dart';

/// APP-02 & APP-08: Server discovery (default domains + signed fallback list)
/// and strict SHA-256 certificate fingerprint pinning for self-signed servers.
class DiscoveryService {
  static const List<String> defaultDomains = [
    'https://panel.dynamicpanel.example:8443',
  ];

  /// Creates an HttpClient that verifies standard CA certs OR pins an explicit
  /// self-signed SHA-256 DER certificate fingerprint (APP-08).
  /// Never disables TLS verification globally.
  static HttpClient createPinnedHttpClient(String? expectedSha256Hex) {
    final client = HttpClient();
    if (expectedSha256Hex != null && expectedSha256Hex.isNotEmpty) {
      final expected = expectedSha256Hex.toLowerCase().trim();
      client.badCertificateCallback = (X509Certificate cert, String host, int port) {
        final actual = sha256.convert(cert.der).toString().toLowerCase();
        return actual == expected;
      };
    }
    return client;
  }

  static Future<String?> discoverActiveEndpoint({
    List<String> candidates = defaultDomains,
    String? pinnedFingerprint,
  }) async {
    final client = createPinnedHttpClient(pinnedFingerprint);
    try {
      for (final base in candidates) {
        try {
          final uri = Uri.parse('$base/api/v1/health');
          final req = await client.getUrl(uri).timeout(const Duration(seconds: 4));
          final resp = await req.close().timeout(const Duration(seconds: 4));
          if (resp.statusCode == 200) {
            return base;
          }
        } catch (_) {}
      }
    } finally {
      client.close();
    }
    return null;
  }
}
