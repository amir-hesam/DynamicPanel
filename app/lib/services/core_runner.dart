import 'dart:io';
import 'package:flutter/services.dart';

/// APP-04: Runs xray-core (for Xray & WireGuard) and mihomo (for Sudoku v1 & v2)
/// as TWO SEPARATE OS PROCESSES alongside tun2socks to prevent gomobile conflicts.
class CoreRunner {
  static const MethodChannel _androidChannel = MethodChannel('com.dynamicpanel.app/vpn');

  Process? _xrayProc;
  Process? _mihomoProc;
  Process? _tunProc;

  Future<void> start({
    required String coreType, // 'xray' | 'wireguard' | 'sudoku_v1' | 'sudoku_v2'
    required String configPath,
    required bool killSwitch,
    required String dnsServer,
    List<String> perAppPackages = const [],
  }) async {
    await stop();
    if (Platform.isAndroid) {
      await _androidChannel.invokeMethod('startVpn', {
        'coreType': coreType,
        'configPath': configPath,
        'killSwitch': killSwitch,
        'dnsServer': dnsServer,
        'perAppPackages': perAppPackages,
      });
      return;
    }

    if (Platform.isWindows || Platform.isLinux) {
      final binDir = File(Platform.resolvedExecutable).parent.path;
      final sep = Platform.isWindows ? '\\' : '/';
      final ext = Platform.isWindows ? '.exe' : '';
      if (coreType == 'sudoku_v1' || coreType == 'sudoku_v2') {
        _mihomoProc = await Process.start('$binDir${sep}mihomo$ext', ['-f', configPath]);
      } else {
        _xrayProc = await Process.start('$binDir${sep}xray$ext', ['run', '-c', configPath]);
      }
      _tunProc = await Process.start('$binDir${sep}tun2socks$ext', [
        '-device', 'tun://dp0',
        '-proxy', 'socks5://127.0.0.1:10808',
      ]);
    }
  }

  Future<void> stop() async {
    if (Platform.isAndroid) {
      try {
        await _androidChannel.invokeMethod('stopVpn');
      } catch (_) {}
      return;
    }
    _tunProc?.kill();
    _xrayProc?.kill();
    _mihomoProc?.kill();
    _tunProc = null;
    _xrayProc = null;
    _mihomoProc = null;
  }
}
