package dev.packetflow.feed.ui

import dev.packetflow.feed.vpn.VpnCounters
import dev.packetflow.feed.vpn.VpnState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class FeedStatusTest {
    private val gated = FeedStatusInput(
        versionName = "0.1.0-dev",
        versionCode = 1,
        debuggable = true,
        androidRelease = "16",
        apiLevel = 36,
        primaryAbi = "arm64-v8a",
        manufacturer = "Google",
        model = "Cuttlefish arm64 phone",
        vpnServiceDeclared = false,
        vpnConsentGranted = false,
        tunnelState = VpnState.STOPPED,
        lastSession = null,
        lastFailure = null,
    )

    @Test
    fun gatedBuildReportsNoServiceAndNoSession() {
        val rows = FeedStatus.captureRows(gated).toMap()
        assertEquals("not declared (gated)", rows["vpn service"])
        assertEquals("not granted", rows["vpn consent"])
        assertEquals("stopped", rows["tunnel"])
        assertEquals("none in this process", rows["last session"])
        assertEquals("none", rows["last failure"])
    }

    @Test
    fun sessionCountersAreReportedOnlyFromSnapshot() {
        val snapshot = VpnCounters().apply {
            incRead(100)
            incRead(60)
            incWritten(40)
            incCaptureDropped()
        }.snapshot()
        assertEquals(
            "read 2 pkts, wrote 1 pkts, capture dropped 1",
            FeedStatus.describeSession(snapshot),
        )
    }

    @Test
    fun deviceAndBuildRowsUseObservedValues() {
        assertEquals("16 (API 36)", FeedStatus.deviceRows(gated).toMap()["android"])
        assertEquals("debug", FeedStatus.buildRows(gated).toMap()["variant"])
        assertEquals("0.1.0-dev (1)", FeedStatus.buildRows(gated).toMap()["version"])
    }

    @Test
    fun formatAlignsKeys() {
        val text = FeedStatus.format(listOf("a" to "1", "long key" to "2"))
        assertEquals("a         1\nlong key  2", text)
        assertTrue(FeedStatus.format(emptyList()).isEmpty())
    }
}
