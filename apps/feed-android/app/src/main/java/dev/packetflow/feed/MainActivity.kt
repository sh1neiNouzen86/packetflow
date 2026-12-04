package dev.packetflow.feed

import android.app.Activity
import android.content.ComponentName
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.View
import android.view.WindowInsets
import android.widget.Button
import android.widget.TextView
import dev.packetflow.feed.ui.FeedStatus
import dev.packetflow.feed.ui.FeedStatusInput
import dev.packetflow.feed.vpn.PacketFlowVpnService
import dev.packetflow.feed.vpn.VpnConsent

/**
 * Minimal Feed shell. It renders observed build, device and VPN-gate state and
 * never starts the VPN service: that service is not declared in this build.
 * State is re-read in onResume so returning to the app always shows current values.
 */
class MainActivity : Activity() {
    private lateinit var buildRows: TextView
    private lateinit var deviceRows: TextView
    private lateinit var captureRows: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        val root = findViewById<View>(R.id.root)
        root.setOnApplyWindowInsetsListener { view, insets ->
            val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            WindowInsets.CONSUMED
        }

        buildRows = findViewById(R.id.build_rows)
        deviceRows = findViewById(R.id.device_rows)
        captureRows = findViewById(R.id.capture_rows)
        findViewById<Button>(R.id.refresh).setOnClickListener { render() }

        val marker = getString(R.string.dev_marker)
        val banner = findViewById<TextView>(R.id.dev_banner)
        if (isDebuggable() && marker.isNotEmpty()) {
            banner.text = marker
            banner.visibility = View.VISIBLE
        }
        Log.i(TAG, "onCreate marker='$marker'")
    }

    override fun onResume() {
        super.onResume()
        render()
    }

    private fun render() {
        val input = observe()
        buildRows.text = FeedStatus.format(FeedStatus.buildRows(input))
        deviceRows.text = FeedStatus.format(FeedStatus.deviceRows(input))
        captureRows.text = FeedStatus.format(FeedStatus.captureRows(input))
        Log.i(TAG, "rendered api=${input.apiLevel} abi=${input.primaryAbi} vpnDeclared=${input.vpnServiceDeclared} tunnel=${input.tunnelState}")
    }

    private fun observe(): FeedStatusInput {
        val pkg = ownPackageInfo()
        return FeedStatusInput(
            versionName = pkg.versionName ?: "unknown",
            versionCode = pkg.longVersionCode,
            debuggable = isDebuggable(),
            androidRelease = Build.VERSION.RELEASE,
            apiLevel = Build.VERSION.SDK_INT,
            primaryAbi = Build.SUPPORTED_ABIS.firstOrNull() ?: "unknown",
            manufacturer = Build.MANUFACTURER,
            model = Build.MODEL,
            vpnServiceDeclared = isVpnServiceDeclared(),
            vpnConsentGranted = VpnConsent.isGranted(this),
            tunnelState = PacketFlowVpnService.lastState,
            lastSession = PacketFlowVpnService.lastCounters,
            lastFailure = PacketFlowVpnService.lastFailure,
        )
    }

    private fun isDebuggable(): Boolean =
        (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0

    @Suppress("DEPRECATION") // int-flag overloads are the only ones below API 33
    private fun ownPackageInfo(): PackageInfo =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            packageManager.getPackageInfo(packageName, PackageManager.PackageInfoFlags.of(0))
        } else {
            packageManager.getPackageInfo(packageName, 0)
        }

    @Suppress("DEPRECATION") // int-flag overloads are the only ones below API 33
    private fun isVpnServiceDeclared(): Boolean {
        val component = ComponentName(this, PacketFlowVpnService::class.java)
        return try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                packageManager.getServiceInfo(component, PackageManager.ComponentInfoFlags.of(0))
            } else {
                packageManager.getServiceInfo(component, 0)
            }
            true
        } catch (_: PackageManager.NameNotFoundException) {
            false
        }
    }

    private companion object {
        const val TAG = "PacketFlowFeed"
    }
}
