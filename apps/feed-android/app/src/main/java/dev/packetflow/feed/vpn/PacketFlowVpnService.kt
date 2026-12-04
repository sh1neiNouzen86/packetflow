package dev.packetflow.feed.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.os.ParcelFileDescriptor
import java.io.FileInputStream
import java.io.FileOutputStream
import java.net.DatagramSocket
import java.net.Socket

/**
 * Android VpnService lifecycle / platform glue. Owns only the tunnel:
 * consent is checked (not obtained) here, the foreground notification
 * and stop action, tunnel config, the bounded pump, protect() and
 * teardown/revocation.
 *
 * Fail-closed: no tunnel is established without a registered
 * [PacketEngine] and without granted consent. A second VPN app revoking
 * us, or the user stopping via the notification, tears the tunnel down
 * and closes the engine; a restart needs a fresh registered engine.
 * No Host connection is required.
 *
 * Manifest (build agent owns it) must declare this service with
 * BIND_VPN_SERVICE and the android.net.VpnService intent filter.
 */
class PacketFlowVpnService : VpnService() {
    companion object {
        const val ACTION_START = "dev.packetflow.feed.vpn.START"
        const val ACTION_STOP = "dev.packetflow.feed.vpn.STOP"
        const val NOTIFICATION_ID = 1
        const val CHANNEL_ID = "packetflow_vpn"

        @Volatile var lastState: VpnState = VpnState.STOPPED
        @Volatile var lastCounters: VpnCounters.Snapshot? = null
        @Volatile var lastFailure: String? = null
        @Volatile var appliedConfig: TunnelConfig? = null
    }

    private val counters = VpnCounters()
    private val lock = Any()

    @Volatile private var state: VpnState = VpnState.STOPPED
    private var tunnel: ParcelFileDescriptor? = null
    private var pump: BoundedPacketPump? = null
    @Volatile private var config: TunnelConfig = TunnelConfig.DEFAULT

    fun currentState(): VpnState = state
    fun currentCounters(): VpnCounters.Snapshot = counters.snapshot()

    fun protector(): OutboundProtector = object : OutboundProtector {
        override fun protect(socket: Socket): Boolean =
            this@PacketFlowVpnService.protect(socket)

        override fun protect(socket: DatagramSocket): Boolean =
            this@PacketFlowVpnService.protect(socket)

        override fun protect(fd: Int): Boolean =
            this@PacketFlowVpnService.protect(fd)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopTunnel("user-stop")
            return Service.START_NOT_STICKY
        }
        startTunnel()
        return Service.START_NOT_STICKY
    }

    override fun onRevoke() {
        stopTunnel("revoked")
        super.onRevoke()
    }

    override fun onDestroy() {
        stopTunnel("destroyed")
        super.onDestroy()
    }

    private fun setState(next: VpnState) {
        state = next
        lastState = next
    }

    private fun startTunnel() {
        synchronized(lock) {
            if (state == VpnState.RUNNING || state == VpnState.STARTING) return
            setState(VpnState.STARTING)
            lastFailure = null
            val engine = PacketFlowEngineRegistry.engine
            if (engine == null) {
                counters.incEngineMissingStart()
                lastFailure = "engine-missing: no PacketEngine registered"
                setState(VpnState.FAILED)
                stopSelf()
                return
            }
            if (VpnService.prepare(this) != null) {
                lastFailure = "consent-not-granted: VpnService.prepare returned an intent"
                setState(VpnState.FAILED)
                stopSelf()
                return
            }
            val cfg = try {
                config.validate()
            } catch (e: IllegalArgumentException) {
                lastFailure = "invalid-config: " + e.message
                setState(VpnState.FAILED)
                stopSelf()
                return
            }
            try {
                startForeground(NOTIFICATION_ID, buildNotification())
            } catch (e: Exception) {
                lastFailure = "foreground-failed: " + e.message
                setState(VpnState.FAILED)
                stopSelf()
                return
            }
            val builder = VpnService.Builder()
            builder.setSession(cfg.sessionName)
            builder.setMtu(cfg.mtu)
            builder.setBlocking(true)
            try { builder.addAddress(cfg.ipv4InetAddress(), cfg.ipv4PrefixLength) } catch (e: Exception) {
                lastFailure = "ipv4-address-failed: " + e.message
                setState(VpnState.FAILED)
                stopForeground(true)
                stopSelf()
                return
            }
            var ipv6Applied = false
            try {
                builder.addAddress(cfg.ipv6InetAddress(), cfg.ipv6PrefixLength)
                ipv6Applied = true
            } catch (e: Exception) {
                lastFailure = "ipv6-address-not-applied: " + e.message
            }
            cfg.parsedIpv4Routes().forEach { route ->
                try { builder.addRoute(route.first, route.second) } catch (e: Exception) { /* keep tunnel */ }
            }
            if (ipv6Applied) {
                cfg.parsedIpv6Routes().forEach { route ->
                    try { builder.addRoute(route.first, route.second) } catch (e: Exception) { /* keep tunnel */ }
                }
            }
            cfg.dnsInetAddresses().forEach { dns ->
                try { builder.addDnsServer(dns) } catch (e: Exception) { /* keep tunnel */ }
            }
            val pfd = try {
                builder.establish()
            } catch (e: Exception) {
                lastFailure = "establish-failed: " + e.message
                setState(VpnState.FAILED)
                stopForeground(true)
                stopSelf()
                return
            }
            if (pfd == null) {
                lastFailure = "establish-returned-null: app not prepared or revoked"
                setState(VpnState.FAILED)
                stopForeground(true)
                stopSelf()
                return
            }
            tunnel = pfd
            appliedConfig = if (ipv6Applied) cfg else cfg.copy(ipv6Routes = emptyList())
            val input = FileInputStream(pfd.fileDescriptor)
            val output = FileOutputStream(pfd.fileDescriptor)
            ProtectedSockets.protector = protector()
            val pumpInstance = BoundedPacketPump(
                input, output, engine, PacketFlowEngineRegistry.recorder, counters,
            )
            pump = pumpInstance
            pumpInstance.start()
            setState(VpnState.RUNNING)
        }
    }

    private fun stopTunnel(reason: String) {
        val engineToClose: PacketEngine?
        synchronized(lock) {
            if (state == VpnState.STOPPED) return
            setState(VpnState.STOPPING)
            engineToClose = PacketFlowEngineRegistry.engine
            try { pump?.stop() } catch (e: Exception) { /* teardown must not throw */ }
            pump = null
            try { tunnel?.close() } catch (e: Exception) { /* teardown must not throw */ }
            tunnel = null
            lastCounters = counters.snapshot()
            try { stopForeground(true) } catch (e: Exception) { /* teardown must not throw */ }
            try { engineToClose?.close() } catch (e: Exception) { /* teardown must not throw */ }
            PacketFlowEngineRegistry.clear()
            ProtectedSockets.clear()
            setState(if (reason == "revoked") VpnState.REVOKED else VpnState.STOPPED)
            appliedConfig = null
        }
        stopSelf()
    }

    private fun buildNotification(): Notification {
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (manager.getNotificationChannel(CHANNEL_ID) == null) {
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL_ID, "PacketFlow VPN", NotificationManager.IMPORTANCE_LOW),
            )
        }
        val stopIntent = Intent(this, PacketFlowVpnService::class.java).setAction(ACTION_STOP)
        val stopPending = PendingIntent.getService(
            this, 0, stopIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return Notification.Builder(this, CHANNEL_ID)
            .setContentTitle("PacketFlow VPN running")
            .setContentText("Capturing and forwarding traffic locally")
            .setSmallIcon(android.R.drawable.ic_dialog_info)
            .addAction(android.R.drawable.ic_menu_close_clear_cancel, "Stop", stopPending)
            .setOngoing(true)
            .build()
    }
}
