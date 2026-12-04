package dev.packetflow.feed.vpn

import java.io.InputStream
import java.io.OutputStream
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Bounded off-UI packet pump between a TUN interface and a [PacketEngine].
 *
 * Read loop: raw bytes are copied to the recorder BEFORE any parsing, then
 * handed to the engine. A full capture recorder or a full outbound queue
 * never blocks forwarding: both drop with a counter increment.
 *
 * Teardown: [stop] closes the input first (unblocks a blocking TUN read),
 * interrupts both threads and joins them with a timeout. Closing the
 * ParcelFileDescriptor behind the streams is what unblocks the read on a
 * real device; the pump also closes the streams it was given.
 */
class BoundedPacketPump(
    private val input: InputStream,
    private val output: OutputStream,
    private val engine: PacketEngine,
    private val recorder: PacketRecorder?,
    private val counters: VpnCounters,
    private val queueCapacity: Int = TunnelConfig.DEFAULT_QUEUE_CAPACITY,
    private val maxPacketSize: Int = TunnelConfig.MAX_PACKET_SIZE,
) {
    private val running = AtomicBoolean(false)
    private val outbound = ArrayBlockingQueue<ByteArray>(queueCapacity)
    private var readThread: Thread? = null
    private var writeThread: Thread? = null

    fun start() {
        if (!running.compareAndSet(false, true)) return
        readThread = Thread({ readLoop() }, "packetflow-pump-read").apply {
            isDaemon = true
            start()
        }
        writeThread = Thread({ writeLoop() }, "packetflow-pump-write").apply {
            isDaemon = true
            start()
        }
    }

    fun isRunning(): Boolean = running.get()

    fun stop() {
        if (!running.compareAndSet(true, false)) return
        readThread?.interrupt()
        writeThread?.interrupt()
        try { input.close() } catch (e: Exception) { /* already closed */ }
        try { output.close() } catch (e: Exception) { /* already closed */ }
        joinQuietly(readThread)
        joinQuietly(writeThread)
        outbound.clear()
    }

    private fun joinQuietly(thread: Thread?) {
        if (thread == null || thread == Thread.currentThread()) return
        try { thread.join(1000) } catch (e: InterruptedException) { Thread.currentThread().interrupt() }
    }

    private fun readLoop() {
        val buffer = ByteArray(maxPacketSize)
        while (running.get()) {
            val packet: ByteArray
            try {
                val n = input.read(buffer)
                if (n == -1) break
                if (n == 0) continue
                packet = buffer.copyOfRange(0, n)
            } catch (e: Exception) {
                if (running.get()) counters.incForwardingError()
                break
            }
            counters.incRead(packet.size.toLong())
            val rec = recorder
            if (rec != null) {
                try {
                    if (!rec.record(packet.copyOf())) counters.incCaptureDropped()
                } catch (e: Exception) {
                    counters.incCaptureDropped()
                }
            }
            try {
                when (val result = engine.handlePacket(packet) { response ->
                    if (response.isNotEmpty() && !outbound.offer(response)) {
                        counters.incDroppedQueueFull()
                    }
                }) {
                    is EngineResult.Unsupported -> counters.incUnsupported()
                    is EngineResult.Failed -> counters.incForwardingError()
                    EngineResult.Forwarded -> { /* counted on write */ }
                }
            } catch (e: Exception) {
                counters.incForwardingError()
            }
        }
        running.set(false)
    }

    private fun writeLoop() {
        while (running.get() || outbound.isNotEmpty()) {
            val packet: ByteArray
            try {
                packet = outbound.poll(100, TimeUnit.MILLISECONDS) ?: continue
                output.write(packet)
                output.flush()
            } catch (e: InterruptedException) {
                break
            } catch (e: Exception) {
                if (running.get()) counters.incForwardingError()
                break
            }
            counters.incWritten(packet.size.toLong())
        }
        running.set(false)
    }
}
