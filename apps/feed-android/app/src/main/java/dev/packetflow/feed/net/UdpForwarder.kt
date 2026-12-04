package dev.packetflow.feed.net

import dev.packetflow.feed.vpn.EngineResult
import dev.packetflow.feed.vpn.PacketEngine
import dev.packetflow.feed.vpn.ProtectedSockets
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetSocketAddress
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

/** Creates outbound datagram sockets. The forwarder protects every socket it creates before connect/send. */
fun interface UdpSocketFactory {
    fun create(): DatagramSocket
}

object DefaultUdpSocketFactory : UdpSocketFactory {
    override fun create(): DatagramSocket = DatagramSocket()
}

/**
 * Bounded UDP flow mapper: a [PacketEngine] that forwards UDP payloads from TUN packets
 * through protected outbound [DatagramSocket]s and rebuilds real return IP packets.
 *
 * Bounds: at most [maxFlows] concurrent flows (default 256), packets larger than
 * [maxPacketSize] (MTU 1500) are rejected, flows idle longer than [flowTimeoutMillis]
 * are expired and their sockets closed. The return path calls the pump-supplied emit,
 * which is non-blocking and backed by the pump bounded queue (256 entries), so this
 * class owns no unbounded queue. No ICMP or DNS reply is ever fabricated: non-UDP,
 * fragmented, malformed and extension-header packets return [EngineResult.Unsupported].
 *
 * Codec note: parsing, flow keys and return-packet construction use the codec
 * ([PacketCodec.parse], [FlowKey.from], [PacketCodec.buildUdpResponse]).
 */
class UdpForwarder(
    private val socketFactory: UdpSocketFactory = DefaultUdpSocketFactory,
    private val protector: (DatagramSocket) -> Boolean = { !ProtectedSockets.isTunnelActive() || ProtectedSockets.protect(it) },
    private val maxFlows: Int = 256,
    private val flowTimeoutMillis: Long = 60_000L,
    private val maxPacketSize: Int = 1500,
    private val clock: () -> Long = System::currentTimeMillis,
) : PacketEngine {
    data class Snapshot(
        val admitted: Long,
        val rejected: Long,
        val unsupported: Long,
        val forwarded: Long,
        val returned: Long,
        val expired: Long,
        val protectFailed: Long,
        val sourceMismatch: Long,
    )

    private class Flow(
        val key: FlowKey,
        val socket: DatagramSocket,
        @Volatile var lastUsedMillis: Long,
        @Volatile var lastOutbound: IpPacket?,
        @Volatile var emit: (ByteArray) -> Unit,
    )

    private val admitted = AtomicLong(0)
    private val rejected = AtomicLong(0)
    private val unsupported = AtomicLong(0)
    private val forwarded = AtomicLong(0)
    private val returned = AtomicLong(0)
    private val expired = AtomicLong(0)
    private val protectFailed = AtomicLong(0)
    private val sourceMismatch = AtomicLong(0)
    private val closed = AtomicBoolean(false)
    private val flows = ConcurrentHashMap<FlowKey, Flow>()
    private val reaper: Thread

    init {
        require(maxFlows > 0) { "maxFlows must be positive" }
        require(flowTimeoutMillis > 0) { "flowTimeoutMillis must be positive" }
        require(maxPacketSize >= 576) { "maxPacketSize must be at least 576" }
        val interval = maxOf(50L, flowTimeoutMillis / 2)
        reaper = Thread({
            while (!closed.get()) {
                try { Thread.sleep(interval) } catch (e: InterruptedException) { break }
                expireIdleFlows()
            }
        }, "packetflow-udp-reaper").apply { isDaemon = true; start() }
    }

    fun snapshot(): Snapshot = Snapshot(
        admitted = admitted.get(),
        rejected = rejected.get(),
        unsupported = unsupported.get(),
        forwarded = forwarded.get(),
        returned = returned.get(),
        expired = expired.get(),
        protectFailed = protectFailed.get(),
        sourceMismatch = sourceMismatch.get(),
    )

    fun flowCount(): Int = flows.size
    fun isClosed(): Boolean = closed.get()

    override fun handlePacket(packet: ByteArray, emit: (ByteArray) -> Unit): EngineResult {
        if (closed.get()) { rejected.incrementAndGet(); return EngineResult.Failed("forwarder-closed") }
        if (packet.size > maxPacketSize) { rejected.incrementAndGet(); return EngineResult.Failed("packet-too-large") }
        val parsed = try {
            PacketCodec.parse(packet)
        } catch (e: PacketParseException) {
            unsupported.incrementAndGet()
            return EngineResult.Unsupported(e.error.toString())
        }
        return forward(parsed, emit)
    }

    fun handlePacket(packet: IpPacket, emit: (ByteArray) -> Unit): EngineResult {
        if (closed.get()) { rejected.incrementAndGet(); return EngineResult.Failed("forwarder-closed") }
        if (packet.raw.size > maxPacketSize) { rejected.incrementAndGet(); return EngineResult.Failed("packet-too-large") }
        return forward(packet, emit)
    }

    private fun forward(packet: IpPacket, emit: (ByteArray) -> Unit): EngineResult {
        if (packet.protocol !is TransportProtocol.Udp) {
            unsupported.incrementAndGet()
            return EngineResult.Unsupported("non-udp-protocol")
        }
        if (packet.fragmented) {
            unsupported.incrementAndGet()
            return EngineResult.Unsupported("fragmented")
        }
        if (packet.ipv6ExtensionCount > 0) {
            unsupported.incrementAndGet()
            return EngineResult.Unsupported("ipv6-extension-headers")
        }
        val key = FlowKey.from(packet)
        if (key == null) {
            unsupported.incrementAndGet()
            return EngineResult.Unsupported("missing-udp-ports")
        }
        val now = clock()
        var flow = flows[key]
        if (flow == null) {
            if (flows.size >= maxFlows) { rejected.incrementAndGet(); return EngineResult.Failed("flow-table-full") }
            val created = createFlow(key, now, emit) ?: return EngineResult.Failed("flow-create-failed")
            val raced = flows.putIfAbsent(key, created)
            flow = raced ?: created
            if (raced != null) { closeQuietly(created.socket) } else { admitted.incrementAndGet() }
        }
        flow.lastUsedMillis = now
        flow.lastOutbound = packet
        flow.emit = emit
        return try {
            flow.socket.send(DatagramPacket(packet.payload, packet.payload.size))
            forwarded.incrementAndGet()
            EngineResult.Forwarded
        } catch (e: Exception) {
            rejected.incrementAndGet()
            EngineResult.Failed("send-failed")
        }
    }

    override fun close() {
        if (!closed.compareAndSet(false, true)) return
        reaper.interrupt()
        flows.values.forEach { closeQuietly(it.socket) }
        flows.clear()
    }

    private fun createFlow(key: FlowKey, now: Long, emit: (ByteArray) -> Unit): Flow? {
        val socket = try {
            socketFactory.create()
        } catch (e: Exception) {
            rejected.incrementAndGet()
            return null
        }
        if (!protector(socket)) {
            protectFailed.incrementAndGet()
            closeQuietly(socket)
            return null
        }
        try {
            socket.connect(InetSocketAddress(key.destination, key.destinationPort))
        } catch (e: Exception) {
            rejected.incrementAndGet()
            closeQuietly(socket)
            return null
        }
        val flow = Flow(key, socket, now, null, emit)
        Thread({ receiveLoop(flow) }, "packetflow-udp-rx").apply { isDaemon = true; start() }
        return flow
    }

    private fun receiveLoop(flow: Flow) {
        val buffer = ByteArray(maxPacketSize)
        while (!closed.get() && !flow.socket.isClosed) {
            val datagram = DatagramPacket(buffer, buffer.size)
            try {
                flow.socket.receive(datagram)
            } catch (e: Exception) {
                break
            }
            if (datagram.address != flow.key.destination || datagram.port != flow.key.destinationPort) {
                sourceMismatch.incrementAndGet()
                continue
            }
            val request = flow.lastOutbound ?: continue
            val payload = datagram.data.copyOfRange(0, datagram.length)
            flow.lastUsedMillis = clock()
            try {
                flow.emit(PacketCodec.buildUdpResponse(request, payload))
                returned.incrementAndGet()
            } catch (e: Exception) {
                rejected.incrementAndGet()
            }
        }
    }

    private fun expireIdleFlows() {
        val now = clock()
        val iterator = flows.entries.iterator()
        while (iterator.hasNext()) {
            val entry = iterator.next()
            if (now - entry.value.lastUsedMillis > flowTimeoutMillis) {
                iterator.remove()
                closeQuietly(entry.value.socket)
                expired.incrementAndGet()
            }
        }
    }

    private fun closeQuietly(socket: DatagramSocket) {
        try {
            socket.close()
        } catch (e: Exception) {
        }
    }
}
