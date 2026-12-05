package dev.packetflow.feed

import android.app.Activity
import android.content.ComponentName
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.widget.Button
import android.widget.TextView
import dev.packetflow.feed.ui.FeedStatus
import dev.packetflow.feed.ui.FeedStatusInput
import dev.packetflow.feed.vpn.PacketFlowVpnService
import dev.packetflow.feed.vpn.VpnConsent
import dev.packetflow.feed.vpn.VpnState

/**
 * Minimal DEBUG Feed shell. It renders observed build, device and VPN-gate state
 * and offers Start/Stop for the VPN service (debug only, release remains gated).
 * Start re-checks consent on every tap and only starts the service on RESULT_OK.
 * State is re-read in onResume so returning to the app always shows current values.
 */
class MainActivity : Activity() {
    private lateinit var buildRows: TextView
    private lateinit var deviceRows: TextView
    private lateinit var captureRows: TextView
    private lateinit var startButton: Button
    private lateinit var stopButton: Button
    private lateinit var actionNote: TextView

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
        val refreshButton = findViewById<Button>(R.id.refresh)
        refreshButton.setOnClickListener { render() }
        // Buttons are created here, not in XML: the layout is not ui-owned.
        val parent = refreshButton.parent as ViewGroup
        startButton = Button(this).apply {
            text = "Start capture (debug)"
            setOnClickListener { requestStart() }
        }
        stopButton = Button(this).apply {
            text = "Stop capture"
            setOnClickListener { requestStop() }
        }
        actionNote = TextView(this).apply { text = "idle" }
        parent.addView(startButton)
        parent.addView(stopButton)
        parent.addView(actionNote)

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

    @Suppress("DEPRECATION") // startActivityForResult is the API available on plain Activity
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != VpnConsent.REQUEST_CODE) return
        if (resultCode == RESULT_OK) {
            actionNote.text = "consent granted; start requested"
            startVpnService(PacketFlowVpnService.ACTION_START)
        } else {
            actionNote.text = "consent not granted; not started"
            render()
        }
    }

    private fun render() {
        val input = observe()
        buildRows.text = FeedStatus.format(FeedStatus.buildRows(input))
        deviceRows.text = FeedStatus.format(FeedStatus.deviceRows(input))
        captureRows.text = FeedStatus.format(FeedStatus.captureRows(input))
        startButton.isEnabled = input.vpnServiceDeclared &&
            (input.tunnelState == VpnState.STOPPED || input.tunnelState == VpnState.FAILED || input.tunnelState == VpnState.REVOKED)
        stopButton.isEnabled = input.vpnServiceDeclared &&
            (input.tunnelState == VpnState.RUNNING || input.tunnelState == VpnState.STARTING)
        Log.i(TAG, "rendered api=${input.apiLevel} abi=${input.primaryAbi} vpnDeclared=${input.vpnServiceDeclared} tunnel=${input.tunnelState}")
    }

    @Suppress("DEPRECATION") // startActivityForResult is the API available on plain Activity
    private fun requestStart() {
        if (!isVpnServiceDeclared()) {
            actionNote.text = "vpn service not declared; start blocked (gated)"
            render()
            return
        }
        val consentIntent = VpnConsent.prepareIntent(this)
        if (consentIntent == null) {
            actionNote.text = "start requested"
            startVpnService(PacketFlowVpnService.ACTION_START)
        } else {
            actionNote.text = "waiting for vpn consent"
            startActivityForResult(consentIntent, VpnConsent.REQUEST_CODE)
        }
    }

    private fun requestStop() {
        if (!isVpnServiceDeclared()) {
            actionNote.text = "vpn service not declared; stop blocked (gated)"
            render()
            return
        }
        actionNote.text = "stop requested"
        startVpnService(PacketFlowVpnService.ACTION_STOP)
    }

    private fun startVpnService(action: String) {
        val intent = Intent(this, PacketFlowVpnService::class.java).setAction(action)
        startService(intent)
        // Service start/stop is async; re-read state so FAILED / lastFailure shows.
        startButton.postDelayed({ render() }, 500)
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
