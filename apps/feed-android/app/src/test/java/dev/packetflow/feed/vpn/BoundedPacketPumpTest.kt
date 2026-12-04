package dev.packetflow.feed.vpn

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class BoundedPacketPumpTest {
    private fun echoEngine(): PacketEngine = object : PacketEngine {
        override fun handlePacket(packet: ByteArray, emit: (ByteArray) -> Unit): EngineResult {
            emit(packet.copyOf())
            return EngineResult.Forwarded
        }

        override fun close() {}
    }

    private fun waitForOutput(output: ByteArrayOutputStream, timeoutMs: Long = 5000) {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (output.size() == 0 && System.currentTimeMillis() < deadline) {
            Thread.sleep(50)
        }
    }

    @Test fun echoRoundTripAndRecorderSeesRawPacket() {
        val seen = mutableListOf<ByteArray>()
        val recorder = PacketRecorder { packet -> seen.add(packet.copyOf()); true }
        val counters = VpnCounters()
        val inputPacket = byteArrayOf(0x45, 0, 0, 20, 1, 2, 3, 4)
        val output = ByteArrayOutputStream()
        val pump = BoundedPacketPump(
            ByteArrayInputStream(inputPacket), output, echoEngine(), recorder, counters,
        )
        pump.start()
        waitForOutput(output)
        pump.stop()
        assertArrayEquals(inputPacket, output.toByteArray())
        assertEquals(1, seen.size)
        assertArrayEquals(inputPacket, seen[0])
        assertEquals(1, counters.snapshot().packetsRead)
        assertEquals(1, counters.snapshot().packetsWritten)
    }

    @Test fun recorderDropDoesNotBlockForwarding() {
        val recorder = PacketRecorder { false }
        val counters = VpnCounters()
        val inputPacket = byteArrayOf(0x45, 0, 0, 20)
        val output = ByteArrayOutputStream()
        val pump = BoundedPacketPump(
            ByteArrayInputStream(inputPacket), output, echoEngine(), recorder, counters,
        )
        pump.start()
        waitForOutput(output)
        pump.stop()
        assertArrayEquals(inputPacket, output.toByteArray())
        assertEquals(1, counters.snapshot().captureDropped)
    }

    @Test fun unsupportedCountedAndNoOutput() {
        val counters = VpnCounters()
        val output = ByteArrayOutputStream()
        val pump = BoundedPacketPump(
            ByteArrayInputStream(byteArrayOf(0x45, 0, 0, 20)), output,
            MissingEngine, null, counters,
        )
        pump.start()
        Thread.sleep(500)
        pump.stop()
        assertEquals(1, counters.snapshot().unsupportedPackets)
        assertEquals(0, output.size())
    }

    @Test fun stopIsIdempotent() {
        val pump = BoundedPacketPump(
            ByteArrayInputStream(ByteArray(0)), ByteArrayOutputStream(),
            echoEngine(), null, VpnCounters(),
        )
        pump.start()
        pump.stop()
        pump.stop()
        assertFalse(pump.isRunning())
    }
}
