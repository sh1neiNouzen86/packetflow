package dev.packetflow.feed.vpn

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class TunnelConfigTest {
    @Test fun defaultsValidate() {
        assertEquals(1500, TunnelConfig.DEFAULT.validate().mtu)
        assertEquals(32767, TunnelConfig.MAX_PACKET_SIZE)
    }

    @Test fun rejectsSmallMtu() {
        try {
            TunnelConfig.DEFAULT.copy(mtu = 100).validate()
            fail("expected IllegalArgumentException")
        } catch (e: IllegalArgumentException) {
            assertTrue(e.message!!.contains("mtu"))
        }
    }

    @Test fun rejectsBadIpv4() {
        try {
            TunnelConfig.DEFAULT.copy(ipv4Address = "999.1.1.1").validate()
            fail("expected IllegalArgumentException")
        } catch (e: IllegalArgumentException) {
            assertTrue(e.message!!.contains("999.1.1.1"))
        }
    }

    @Test fun rejectsBadRoutePrefix() {
        try {
            TunnelConfig.DEFAULT.copy(ipv4Routes = listOf("10.0.0.0/33")).validate()
            fail("expected IllegalArgumentException")
        } catch (e: IllegalArgumentException) {
            assertTrue(e.message!!.contains("33"))
        }
    }

    @Test fun ipv6DefaultsParse() {
        val cfg = TunnelConfig.DEFAULT.validate()
        assertTrue(cfg.ipv6InetAddress().hostAddress.contains(":"))
        assertEquals(1, cfg.parsedIpv6Routes().size)
        assertEquals(2, cfg.dnsInetAddresses().size)
    }
}

class VpnCountersTest {
    @Test fun countsAndResets() {
        val counters = VpnCounters()
        counters.incRead(100)
        counters.incWritten(50)
        counters.incUnsupported()
        counters.incCaptureDropped()
        val snapshot = counters.snapshot()
        assertEquals(1, snapshot.packetsRead)
        assertEquals(100, snapshot.readBytes)
        assertEquals(50, snapshot.writtenBytes)
        assertEquals(1, snapshot.unsupportedPackets)
        assertEquals(1, snapshot.captureDropped)
        counters.reset()
        assertEquals(0, counters.snapshot().packetsRead)
    }

    @Test fun missingEngineIsUnsupported() {
        val result = MissingEngine.handlePacket(byteArrayOf(1, 2, 3)) {}
        assertTrue(result is EngineResult.Unsupported)
    }
}
