package dev.packetflow.feed.vpn

import java.net.DatagramSocket
import java.net.Socket

/**
 * Shared outbound-socket protection for the TCP/UDP forwarders.
 *
 * The service installs its [OutboundProtector] here when the tunnel
 * starts and clears it on teardown. Forwarders must call [protect] on
 * every outbound socket BEFORE connect/send, or they will route back
 * into the tunnel and loop.
 *
 * [protect] returns false when no tunnel is active (then a direct
 * connection is safe) and also when VpnService.protect() itself fails.
 * Callers must distinguish the two with [isTunnelActive]: if the tunnel
 * is active and protect() returns false, do NOT connect that socket.
 */
object ProtectedSockets {
    @Volatile var protector: OutboundProtector? = null

    fun isTunnelActive(): Boolean = protector != null

    fun protect(socket: Socket): Boolean = protector?.protect(socket) ?: false

    fun protect(socket: DatagramSocket): Boolean = protector?.protect(socket) ?: false

    fun protect(fd: Int): Boolean = protector?.protect(fd) ?: false

    fun clear() {
        protector = null
    }
}
