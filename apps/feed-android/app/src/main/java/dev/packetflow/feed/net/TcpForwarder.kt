package dev.packetflow.feed.net

import dev.packetflow.feed.vpn.EngineResult
import dev.packetflow.feed.vpn.PacketEngine
import dev.packetflow.feed.vpn.ProtectedSockets
import java.net.InetSocketAddress
import java.net.Socket
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.ThreadFactory
import java.util.concurrent.ThreadLocalRandom
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

fun interface TcpSocketFactory {
    fun create(): Socket
}

object DefaultTcpSocketFactory : TcpSocketFactory {
    override fun create(): Socket = Socket()
}

/**
 * Bounded userspace TCP forwarder: a [PacketEngine] that maps TUN TCP
 * packets to protected outbound [Socket]s and rebuilds real return IP packets.
 *
 * Minimally correct, not turnkey TCP: SYN handshake with seq/ack validation,
 * in-order data only (out-of-order is dropped with a duplicate ACK, prompting
 * retransmission; no reordering buffer), FIN/RST teardown, bounded flows,
 * bounded read chunks (1400 bytes), idle expiry. No ICMP or DNS reply is
 * ever fabricated: non-TCP, fragmented, malformed and extension-header packets
 * return [EngineResult.Unsupported]. No reassembly, no congestion control,
 * no window scaling / SACK / options parsing (options are ignored, SYN-ACK
 * carries no options). Connect runs on a bounded connect executor, never on
 * the pump thread: SYN admits a CONNECTING flow and returns at once, SYN-ACK
 * is emitted only after connect succeeds, SYN retransmits while CONNECTING
 * are dropped silently. Outbound data is queued to a bounded per-flow queue
 * (offer only, never blocking) and written by a per-flow writer thread in
 * order; a full queue drops the segment, counts queueDropped, and re-ACKs
 * the old clientNext so the client retransmits. The ACK for queued data is
 * therefore an admission ACK, not a delivery ACK: a later write failure
 * counts writeFailed and RSTs the flow, and queued data can be lost.
 * Return data is emitted from a per-flow reader thread through the
 * pump-supplied emit, backed by the pump bounded queue.
 */
class TcpForwarder(
    private val socketFactory: TcpSocketFactory = DefaultTcpSocketFactory,
    private val protector: (Socket) -> Boolean = { !ProtectedSockets.isTunnelActive() || ProtectedSockets.protect(it) },
    private val maxFlows: Int = 64,
    private val flowTimeoutMillis: Long = 60_000L,
    private val maxPacketSize: Int = 1500,
    private val connectTimeoutMillis: Int = 5_000,
    private val connectThreads: Int = 4,
    private val maxPendingConnects: Int = 32,
    private val outboundQueueCapacity: Int = 32,
    private val clock: () -> Long = System::currentTimeMillis,
    private val isn: () -> Long = { ThreadLocalRandom.current().nextLong() and 0xFFFFFFFFL },
) : PacketEngine {
    companion object {
        const val WINDOW = 32768
        const val READ_CHUNK = 1400
    }

    data class Snapshot(
        val admitted: Long,
        val rejected: Long,
        val unsupported: Long,
        val forwarded: Long,
        val returned: Long,
        val expired: Long,
        val protectFailed: Long,
        val connectFailed: Long,
        val rstSent: Long,
        val invalidSeq: Long,
        val invalidAck: Long,
        val duplicate: Long,
        val queueDropped: Long,
        val writeFailed: Long,
        val pendingConnects: Long,
    )

    private enum class State { CONNECTING, SYN_ACK_SENT, ESTABLISHED, CLOSE_WAIT, FIN_SENT, CLOSED }

    private sealed interface Outbound {
        class Data(val bytes: ByteArray) : Outbound
        object Fin : Outbound
    }

    private class Flow(
        val key: FlowKey,
        val socket: Socket,
        @Volatile var emit: (ByteArray) -> Unit,
        @Volatile var lastUsedMillis: Long,
        @Volatile var state: State,
        @Volatile var clientNext: Long,
        @Volatile var ourNext: Long,
        @Volatile var ourIsn: Long,
        @Volatile var lastOutbound: IpPacket?,
        @Volatile var finSent: Boolean,
        val outbound: ArrayBlockingQueue<Outbound>,
        @Volatile var writerThread: Thread? = null,
        @Volatile var finPending: Boolean = false,
    )

    private val admitted = AtomicLong(0)
    private val rejected = AtomicLong(0)
    private val unsupported = AtomicLong(0)
    private val forwarded = AtomicLong(0)
    private val returned = AtomicLong(0)
    private val expired = AtomicLong(0)
    private val protectFailed = AtomicLong(0)
    private val connectFailed = AtomicLong(0)
    private val rstSent = AtomicLong(0)
    private val invalidSeq = AtomicLong(0)
    private val invalidAck = AtomicLong(0)
    private val duplicate = AtomicLong(0)
    private val queueDropped = AtomicLong(0)
    private val writeFailed = AtomicLong(0)
    private val connectPending = AtomicLong(0)
    private val connectExecutor = ThreadPoolExecutor(2, connectThreads.coerceAtLeast(2), 60L, TimeUnit.SECONDS, ArrayBlockingQueue<Runnable>(maxPendingConnects), ThreadFactory { r -> Thread(r, "packetflow-tcp-connect").apply { isDaemon = true } })
    private val closed = AtomicBoolean(false)
    private val flows = ConcurrentHashMap<FlowKey, Flow>()
    private val reaper: Thread

    init {
        require(maxFlows > 0) { "maxFlows must be positive" }
        require(flowTimeoutMillis > 0) { "flowTimeoutMillis must be positive" }
        require(maxPacketSize >= 576) { "maxPacketSize must be at least 576" }
        require(connectTimeoutMillis > 0) { "connectTimeoutMillis must be positive" }
        val interval = maxOf(50L, flowTimeoutMillis / 2)
        reaper = Thread({
            while (!closed.get()) {
                try { Thread.sleep(interval) } catch (e: InterruptedException) { break }
                try { expireIdleFlows() } catch (e: Exception) { }
            }
        }, "packetflow-tcp-reaper").apply { isDaemon = true; start() }
    }

    fun snapshot(): Snapshot = Snapshot(admitted.get(), rejected.get(), unsupported.get(), forwarded.get(), returned.get(), expired.get(), protectFailed.get(), connectFailed.get(), rstSent.get(), invalidSeq.get(), invalidAck.get(), duplicate.get(), queueDropped.get(), writeFailed.get(), connectPending.get())
    fun flowCount(): Int = flows.size
    fun isClosed(): Boolean = closed.get()

    override fun handlePacket(packet: ByteArray, emit: (ByteArray) -> Unit): EngineResult {
        if (closed.get()) { rejected.incrementAndGet(); return EngineResult.Failed("forwarder-closed") }
        if (packet.size > maxPacketSize) { rejected.incrementAndGet(); return EngineResult.Failed("packet-too-large") }
        val parsed = try { PacketCodec.parse(packet) } catch (e: PacketParseException) { unsupported.incrementAndGet(); return EngineResult.Unsupported(e.error.toString()) }
        return forward(parsed, emit)
    }

    fun handlePacket(packet: IpPacket, emit: (ByteArray) -> Unit): EngineResult {
        if (closed.get()) { rejected.incrementAndGet(); return EngineResult.Failed("forwarder-closed") }
        if (packet.raw.size > maxPacketSize) { rejected.incrementAndGet(); return EngineResult.Failed("packet-too-large") }
        return forward(packet, emit)
    }

    private fun seqDelta(a: Long, b: Long): Long {
        val d = (a - b) and 0xFFFFFFFFL
        return if (d > 0x7FFFFFFFL) d - 0x100000000L else d
    }

    private fun seqAdd(seq: Long, n: Long): Long = (seq + n) and 0xFFFFFFFFL

    private fun forward(packet: IpPacket, emit: (ByteArray) -> Unit): EngineResult {
        if (packet.protocol !is TransportProtocol.Tcp) { unsupported.incrementAndGet(); return EngineResult.Unsupported("non-tcp-protocol") }
        if (packet.fragmented) { unsupported.incrementAndGet(); return EngineResult.Unsupported("fragmented") }
        if (packet.ipv6ExtensionCount > 0) { unsupported.incrementAndGet(); return EngineResult.Unsupported("ipv6-extension-headers") }
        val key = FlowKey.from(packet)
        if (key == null) { unsupported.incrementAndGet(); return EngineResult.Unsupported("missing-tcp-ports") }
        val seq = packet.tcpSequence
        if (seq == null) { unsupported.incrementAndGet(); return EngineResult.Unsupported("missing-tcp-seq") }
        val flags = packet.tcpFlags
        if (flags == null) { unsupported.incrementAndGet(); return EngineResult.Unsupported("missing-tcp-flags") }
        val now = clock()
        val existing = flows[key]
        if (existing == null) {
            if ((flags and PacketCodec.TCP_FLAG_RST) != 0) return EngineResult.Forwarded
            if ((flags and PacketCodec.TCP_FLAG_SYN) != 0 && (flags and PacketCodec.TCP_FLAG_ACK) == 0) return createFlow(key, packet, emit, now)
            emitRst(packet, emit, seq, flags)
            return EngineResult.Forwarded
        }
        return synchronized(existing) { handleFlow(existing, packet, emit, now) }
    }

    private fun handleFlow(flow: Flow, packet: IpPacket, emit: (ByteArray) -> Unit, now: Long): EngineResult {
        flow.lastUsedMillis = now
        flow.emit = emit
        flow.lastOutbound = packet
        val flags = packet.tcpFlags ?: return EngineResult.Unsupported("missing-tcp-flags")
        val seq = packet.tcpSequence ?: return EngineResult.Unsupported("missing-tcp-seq")
        val ack = packet.tcpAcknowledgment ?: 0L
        if ((flags and PacketCodec.TCP_FLAG_RST) != 0) { removeFlow(flow); return EngineResult.Forwarded }
        when (flow.state) {
            State.CONNECTING -> return EngineResult.Forwarded
            State.SYN_ACK_SENT -> {
                if ((flags and PacketCodec.TCP_FLAG_SYN) != 0 && seqDelta(seq, seqAdd(flow.clientNext, -1)) == 0L) { emitResponse(flow, flow.ourIsn, flow.clientNext, PacketCodec.TCP_FLAG_SYN or PacketCodec.TCP_FLAG_ACK, byteArrayOf()); return EngineResult.Forwarded }
                if ((flags and PacketCodec.TCP_FLAG_ACK) != 0 && seqDelta(seq, flow.clientNext) == 0L && seqDelta(ack, seqAdd(flow.ourIsn, 1)) == 0L) {
                    flow.state = State.ESTABLISHED
                    startReader(flow)
                    startWriter(flow)
                    if (packet.payload.isNotEmpty() || (flags and PacketCodec.TCP_FLAG_FIN) != 0) return handleData(flow, packet, seq, ack, flags)
                    return EngineResult.Forwarded
                }
                invalidAck.incrementAndGet(); emitRst(flow, packet); removeFlow(flow); return EngineResult.Failed("invalid-handshake-ack")
            }
            State.ESTABLISHED, State.CLOSE_WAIT -> return handleData(flow, packet, seq, ack, flags)
            State.FIN_SENT -> {
                if ((flags and PacketCodec.TCP_FLAG_ACK) != 0 && seqDelta(ack, flow.ourNext) == 0L) removeFlow(flow)
                return EngineResult.Forwarded
            }
            State.CLOSED -> return EngineResult.Failed("flow-closed")
        }
    }

    private fun handleData(flow: Flow, packet: IpPacket, seq: Long, ack: Long, flags: Int): EngineResult {
        if ((flags and PacketCodec.TCP_FLAG_ACK) != 0) {
            if (seqDelta(ack, seqAdd(flow.ourIsn, 1)) < 0 || seqDelta(ack, flow.ourNext) > 0) { invalidAck.incrementAndGet(); emitRst(flow, packet); removeFlow(flow); return EngineResult.Failed("invalid-ack") }
        }
        val payload = packet.payload
        val hasFin = (flags and PacketCodec.TCP_FLAG_FIN) != 0
        if (payload.isEmpty() && !hasFin) return EngineResult.Forwarded
        val delta = seqDelta(seq, flow.clientNext)
        if (delta < 0) { duplicate.incrementAndGet(); emitResponse(flow, flow.ourNext, flow.clientNext, PacketCodec.TCP_FLAG_ACK, byteArrayOf()); return EngineResult.Forwarded }
        if (delta > 0) { invalidSeq.incrementAndGet(); emitResponse(flow, flow.ourNext, flow.clientNext, PacketCodec.TCP_FLAG_ACK, byteArrayOf()); return EngineResult.Forwarded }
        if (payload.isNotEmpty()) {
            if (!flow.outbound.offer(Outbound.Data(payload.copyOf()))) { queueDropped.incrementAndGet(); emitResponse(flow, flow.ourNext, flow.clientNext, PacketCodec.TCP_FLAG_ACK, byteArrayOf()); return EngineResult.Forwarded }
            flow.clientNext = seqAdd(flow.clientNext, payload.size.toLong())
            forwarded.incrementAndGet()
        }
        if (hasFin) {
            flow.clientNext = seqAdd(flow.clientNext, 1)
            flow.state = State.CLOSE_WAIT
            if (!flow.outbound.offer(Outbound.Fin)) flow.finPending = true
        }
        emitResponse(flow, flow.ourNext, flow.clientNext, PacketCodec.TCP_FLAG_ACK, byteArrayOf())
        return EngineResult.Forwarded
    }

    private fun emitResponse(flow: Flow, seq: Long, ack: Long, flags: Int, payload: ByteArray) {
        val request = flow.lastOutbound ?: return
        try { flow.emit(PacketCodec.buildTcpResponse(request, seq, ack, flags, WINDOW, payload)); returned.incrementAndGet() } catch (e: Exception) { rejected.incrementAndGet() }
    }

    private fun emitRst(packet: IpPacket, emit: (ByteArray) -> Unit, seq: Long, flags: Int) {
        val ackVal = packet.tcpAcknowledgment ?: 0L
        val rstSeq: Long
        val rstAck: Long
        val rstFlags: Int
        if ((flags and PacketCodec.TCP_FLAG_ACK) != 0) { rstSeq = ackVal; rstAck = 0L; rstFlags = PacketCodec.TCP_FLAG_RST } else { rstSeq = 0L; var extra = packet.payload.size.toLong(); if ((flags and PacketCodec.TCP_FLAG_SYN) != 0) extra += 1; if ((flags and PacketCodec.TCP_FLAG_FIN) != 0) extra += 1; rstAck = seqAdd(seq, extra); rstFlags = PacketCodec.TCP_FLAG_RST or PacketCodec.TCP_FLAG_ACK }
        try { emit(PacketCodec.buildTcpResponse(packet, rstSeq, rstAck, rstFlags, WINDOW, byteArrayOf())); rstSent.incrementAndGet() } catch (e: Exception) { rejected.incrementAndGet() }
    }

    private fun emitRst(flow: Flow, packet: IpPacket) { emitRst(packet, flow.emit, packet.tcpSequence ?: 0L, packet.tcpFlags ?: 0) }

    private fun createFlow(key: FlowKey, packet: IpPacket, emit: (ByteArray) -> Unit, now: Long): EngineResult {
        if (flows.size >= maxFlows) { rejected.incrementAndGet(); return EngineResult.Failed("flow-table-full") }
        if (connectPending.get() >= maxPendingConnects) { rejected.incrementAndGet(); return EngineResult.Failed("connect-queue-full") }
        val seq = packet.tcpSequence ?: return EngineResult.Unsupported("missing-tcp-seq")
        val socket = try { socketFactory.create() } catch (e: Exception) { rejected.incrementAndGet(); return EngineResult.Failed("socket-create-failed") }
        if (!protector(socket)) { protectFailed.incrementAndGet(); closeQuietly(socket); emitRst(packet, emit, seq, packet.tcpFlags ?: 0); return EngineResult.Failed("protect-failed") }
        val isnVal = isn() and 0xFFFFFFFFL
        val flow = Flow(key, socket, emit, now, State.CONNECTING, seqAdd(seq, 1), seqAdd(isnVal, 1), isnVal, packet, false, ArrayBlockingQueue(outboundQueueCapacity))
        val raced = flows.putIfAbsent(key, flow)
        if (raced != null) { closeQuietly(socket); return synchronized(raced) { handleFlow(raced, packet, emit, now) } }
        admitted.incrementAndGet()
        connectPending.incrementAndGet()
        try { connectExecutor.execute { doConnect(flow, key, packet, seq) } } catch (e: RejectedExecutionException) { flows.remove(key, flow); connectPending.decrementAndGet(); rejected.incrementAndGet(); closeQuietly(socket); emitRst(packet, emit, seq, packet.tcpFlags ?: 0); return EngineResult.Failed("connect-queue-full") }
        return EngineResult.Forwarded
    }

    private fun doConnect(flow: Flow, key: FlowKey, packet: IpPacket, seq: Long) {
        try { flow.socket.connect(InetSocketAddress(key.destination, key.destinationPort), connectTimeoutMillis); flow.socket.tcpNoDelay = true } catch (e: Exception) { connectFailed.incrementAndGet(); removeFlow(flow); emitRst(packet, flow.emit, seq, packet.tcpFlags ?: 0); return }
        synchronized(flow) {
            if (flow.state != State.CONNECTING || closed.get()) { closeQuietly(flow.socket); return }
            connectPending.decrementAndGet()
            flow.state = State.SYN_ACK_SENT
            emitResponse(flow, flow.ourIsn, flow.clientNext, PacketCodec.TCP_FLAG_SYN or PacketCodec.TCP_FLAG_ACK, byteArrayOf())
        }
    }

    override fun close() {
        if (!closed.compareAndSet(false, true)) return
        reaper.interrupt()
        connectExecutor.shutdownNow()
        flows.values.forEach { removeFlow(it) }
        flows.clear()
    }

    private fun startReader(flow: Flow) {
        Thread({ readLoop(flow) }, "packetflow-tcp-rx").apply { isDaemon = true; start() }
    }

    private fun startWriter(flow: Flow) {
        synchronized(flow) {
            if (flow.writerThread != null) return
            flow.writerThread = Thread({ writeLoop(flow) }, "packetflow-tcp-tx").apply { isDaemon = true; start() }
        }
    }

    private fun writeLoop(flow: Flow) {
        val output = try { flow.socket.getOutputStream() } catch (e: Exception) { return }
        while (!closed.get() && !flow.socket.isClosed && flow.state != State.CLOSED) {
            val item = try { flow.outbound.poll(50, TimeUnit.MILLISECONDS) } catch (e: InterruptedException) { break }
            if (item == null) {
                if (flow.finPending) { try { flow.socket.shutdownOutput() } catch (e: Exception) { }; flow.finPending = false; break }
                continue
            }
            when (item) {
                is Outbound.Data -> {
                    try { output.write(item.bytes); output.flush() } catch (e: Exception) { writeFailed.incrementAndGet(); val req = flow.lastOutbound; if (req != null) emitRst(flow, req); removeFlow(flow); return }
                }
                Outbound.Fin -> { try { flow.socket.shutdownOutput() } catch (e: Exception) { }; break }
            }
        }
    }

    private fun readLoop(flow: Flow) {
        val buffer = ByteArray(READ_CHUNK)
        val input = try { flow.socket.getInputStream() } catch (e: Exception) { return }
        while (!closed.get() && !flow.socket.isClosed) {
            val n = try { input.read(buffer) } catch (e: Exception) { break }
            if (n < 0) break
            if (n == 0) continue
            val payload = buffer.copyOf(n)
            synchronized(flow) {
                if (flow.state == State.CLOSED) return
                val request = flow.lastOutbound
                if (request != null) {
                    try { flow.emit(PacketCodec.buildTcpResponse(request, flow.ourNext, flow.clientNext, PacketCodec.TCP_FLAG_PSH or PacketCodec.TCP_FLAG_ACK, WINDOW, payload)); returned.incrementAndGet() } catch (e: Exception) { rejected.incrementAndGet() }
                    flow.ourNext = seqAdd(flow.ourNext, n.toLong())
                    flow.lastUsedMillis = clock()
                }
            }
        }
        synchronized(flow) {
            if (flow.state == State.CLOSED || flow.finSent) return
            flow.finSent = true
            flow.state = State.FIN_SENT
            val request = flow.lastOutbound
            if (request != null) {
                try { flow.emit(PacketCodec.buildTcpResponse(request, flow.ourNext, flow.clientNext, PacketCodec.TCP_FLAG_FIN or PacketCodec.TCP_FLAG_ACK, WINDOW, byteArrayOf())); returned.incrementAndGet() } catch (e: Exception) { rejected.incrementAndGet() }
                flow.ourNext = seqAdd(flow.ourNext, 1)
            }
        }
    }

    private fun removeFlow(flow: Flow) {
        flows.remove(flow.key, flow)
        synchronized(flow) {
            if (flow.state == State.CONNECTING) connectPending.decrementAndGet()
            flow.state = State.CLOSED
            flow.writerThread?.interrupt()
        }
        closeQuietly(flow.socket)
    }

    private fun expireIdleFlows() {
        val now = clock()
        for (entry in flows.entries) {
            if (now - entry.value.lastUsedMillis > flowTimeoutMillis) {
                if (flows.remove(entry.key, entry.value)) {
                    synchronized(entry.value) { if (entry.value.state == State.CONNECTING) connectPending.decrementAndGet(); entry.value.state = State.CLOSED; entry.value.writerThread?.interrupt() }
                    closeQuietly(entry.value.socket)
                    expired.incrementAndGet()
                }
            }
        }
    }

    private fun closeQuietly(socket: Socket) {
        try { socket.close() } catch (e: Exception) { }
    }
}
