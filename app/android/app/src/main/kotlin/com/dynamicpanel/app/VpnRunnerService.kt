package com.dynamicpanel.app

import android.content.Intent
import android.net.VpnService
import android.os.ParcelFileDescriptor
import java.io.File

/**
 * APP-04: Runs xray-core and mihomo as TWO SEPARATE native child processes
 * (libxray.so / libmihomo.so) alongside tun2socks to prevent gomobile conflicts
 * inside the same Android process.
 */
class VpnRunnerService : VpnService() {
    private var tunFd: ParcelFileDescriptor? = null
    private var coreProcess: Process? = null
    private var tunProcess: Process? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val coreType = intent?.getStringExtra("coreType") ?: "xray"
        val configPath = intent?.getStringExtra("configPath") ?: ""
        val dnsServer = intent?.getStringExtra("dnsServer") ?: "1.1.1.1"
        val killSwitch = intent?.getBooleanExtra("killSwitch", false) ?: false
        val perAppPackages = intent?.getStringArrayListExtra("perAppPackages") ?: arrayListOf()

        val builder = Builder()
            .setSession("DynamicPanel")
            .addAddress("172.19.0.1", 30)
            .addRoute("0.0.0.0", 0)
            .addDnsServer(dnsServer)
            .setBlocking(false)

        if (!killSwitch) {
            builder.addDisallowedApplication(packageName)
        }
        for (pkg in perAppPackages) {
            try {
                builder.addAllowedApplication(pkg)
            } catch (_: Exception) {}
        }

        tunFd = builder.establish()
        val nativeDir = applicationInfo.nativeLibraryDir
        val binName = if (coreType == "sudoku_v1" || coreType == "sudoku_v2") "libmihomo.so" else "libxray.so"
        val binFile = File(nativeDir, binName)
        if (binFile.exists()) {
            val args = if (binName == "libmihomo.so") listOf(binFile.absolutePath, "-f", configPath)
                       else listOf(binFile.absolutePath, "run", "-c", configPath)
            coreProcess = ProcessBuilder(args).redirectErrorStream(true).start()
        }

        val tun2socks = File(nativeDir, "libtun2socks.so")
        val fd = tunFd?.fd ?: -1
        if (tun2socks.exists() && fd >= 0) {
            tunProcess = ProcessBuilder(
                tun2socks.absolutePath,
                "--netif-ipaddr", "172.19.0.2",
                "--netif-netmask", "255.255.255.252",
                "--socks-server-addr", "127.0.0.1:10808",
                "--tunfd", fd.toString()
            ).redirectErrorStream(true).start()
        }

        return START_STICKY
    }

    override fun onDestroy() {
        tunProcess?.destroy()
        coreProcess?.destroy()
        tunFd?.close()
        super.onDestroy()
    }
}
