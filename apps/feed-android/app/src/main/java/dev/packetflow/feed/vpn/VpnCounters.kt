package dev.packetflow.feed.vpn

import java.util.concurrent.atomic.AtomicLong

/** Thread-safe counters for the VPN tunnel. Never fabricate values: every
 * counter is only incremented by the code path it names. */
class VpnCounters {
    data class Snapshot(
        val packetsRead: Long,
        val packetsWritten: Long,
        val readBytes: Long,
        val writtenBytes: Long,
        val droppedQueueFull: Long,
        val captureDropped: Long,
        val unsupportedPackets: Long,
        val forwardingErrors: Long,
        val engineMissingStarts: Long,
    )

    private val packetsRead = AtomicLong(0)
    private val packetsWritten = AtomicLong(0)
    private val readBytes = AtomicLong(0)
    private val writtenBytes = AtomicLong(0)
    private val droppedQueueFull = AtomicLong(0)
    private val captureDropped = AtomicLong(0)
    private val unsupportedPackets = AtomicLong(0)
    private val forwardingErrors = AtomicLong(0)
    private val engineMissingStarts = AtomicLong(0)

    fun incRead(bytes: Long) {
        packetsRead.incrementAndGet()
        readBytes.addAndGet(bytes)
    }

    fun incWritten(bytes: Long) {
        packetsWritten.incrementAndGet()
        writtenBytes.addAndGet(bytes)
    }

    fun incDroppedQueueFull() = droppedQueueFull.incrementAndGet()
    fun incCaptureDropped() = captureDropped.incrementAndGet()
    fun incUnsupported() = unsupportedPackets.incrementAndGet()
    fun incForwardingError() = forwardingErrors.incrementAndGet()
    fun incEngineMissingStart() = engineMissingStarts.incrementAndGet()

    fun snapshot(): Snapshot = Snapshot(
        packetsRead = packetsRead.get(),
        packetsWritten = packetsWritten.get(),
        readBytes = readBytes.get(),
        writtenBytes = writtenBytes.get(),
        droppedQueueFull = droppedQueueFull.get(),
        captureDropped = captureDropped.get(),
        unsupportedPackets = unsupportedPackets.get(),
        forwardingErrors = forwardingErrors.get(),
        engineMissingStarts = engineMissingStarts.get(),
    )

    fun reset() {
        packetsRead.set(0)
        packetsWritten.set(0)
        readBytes.set(0)
        writtenBytes.set(0)
        droppedQueueFull.set(0)
        captureDropped.set(0)
        unsupportedPackets.set(0)
        forwardingErrors.set(0)
        engineMissingStarts.set(0)
    }
}
