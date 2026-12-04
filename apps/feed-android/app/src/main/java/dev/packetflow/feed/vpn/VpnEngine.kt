package dev.packetflow.feed.vpn

import java.net.DatagramSocket
import java.net.Socket

/** Disposition of one tunnel packet handed to a forwarding engine. */
sealed interface EngineResult {
    object Forwarded : EngineResult
    data class Unsupported(val reason: String) : EngineResult
    data class Failed(val reason: String) : EngineResult
}

/**
 * Non-blocking capture admission. Called with a copy of the raw packet
 * BEFORE any parsing. Return false when the recorder is full or stopped;
 * the pump counts that as captureDropped and forwards anyway.
 */
fun interface PacketRecorder {
    fun record(packet: ByteArray): Boolean
}

/**
 * Forwarding engine (owned by tcp/udp/codec agents, adapted to this
 * interface). [handlePacket] may call [emit] synchronously or later from
 * another thread when a return packet arrives; emit must be thread-safe
 * (the pump backs it with a bounded queue). Returning
 * [EngineResult.Unsupported] preserves the packet for capture but reports
 * it honestly instead of faking a reply. Never fabricate ICMP here.
 */
interface PacketEngine {
    fun handlePacket(packet: ByteArray, emit: (ByteArray) -> Unit): EngineResult
    fun close()
}

/** Fail-closed engine used when no engine was registered. */
object MissingEngine : PacketEngine {
    override fun handlePacket(packet: ByteArray, emit: (ByteArray) -> Unit): EngineResult =
        EngineResult.Unsupported("engine-missing")

    override fun close() {}
}

/** Protects outbound sockets from being routed back into the tunnel. */
interface OutboundProtector {
    fun protect(socket: Socket): Boolean
    fun protect(socket: DatagramSocket): Boolean
    fun protect(fd: Int): Boolean
}

/** Registry the Activity/UI fills before starting the service. The service
 * refuses to establish a tunnel when no engine is registered. */
object PacketFlowEngineRegistry {
    @Volatile var engine: PacketEngine? = null
    @Volatile var recorder: PacketRecorder? = null

    fun clear() {
        engine = null
        recorder = null
    }
}

enum class VpnState {
    STOPPED,
    STARTING,
    RUNNING,
    STOPPING,
    REVOKED,
    FAILED,
}
