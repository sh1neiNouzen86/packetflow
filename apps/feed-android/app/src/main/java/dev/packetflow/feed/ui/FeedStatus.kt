package dev.packetflow.feed.ui

import dev.packetflow.feed.vpn.VpnCounters
import dev.packetflow.feed.vpn.VpnState

/**
 * Values observed from the platform at render time. Every field is read from
 * PackageManager, android.os.Build or the VPN glue's own state; nothing here is
 * synthesized, and no capture counter is shown unless a tunnel actually ran.
 */
data class FeedStatusInput(
    val versionName: String,
    val versionCode: Long,
    val debuggable: Boolean,
    val androidRelease: String,
    val apiLevel: Int,
    val primaryAbi: String,
    val manufacturer: String,
    val model: String,
    val vpnServiceDeclared: Boolean,
    val vpnConsentGranted: Boolean,
    val tunnelState: VpnState,
    val lastSession: VpnCounters.Snapshot?,
    val lastFailure: String?,
)

/** Pure formatting of [FeedStatusInput] into labelled rows, kept free of Android types for JVM tests. */
object FeedStatus {
    fun buildRows(input: FeedStatusInput): List<Pair<String, String>> = listOf(
        "version" to "${input.versionName} (${input.versionCode})",
        "variant" to if (input.debuggable) "debug" else "release",
    )

    fun deviceRows(input: FeedStatusInput): List<Pair<String, String>> = listOf(
        "android" to "${input.androidRelease} (API ${input.apiLevel})",
        "abi" to input.primaryAbi,
        "model" to "${input.manufacturer} ${input.model}".trim(),
    )

    fun captureRows(input: FeedStatusInput): List<Pair<String, String>> = listOf(
        "vpn service" to if (input.vpnServiceDeclared) "declared" else "not declared (gated)",
        "vpn consent" to if (input.vpnConsentGranted) "granted" else "not granted",
        "tunnel" to input.tunnelState.name.lowercase(),
        "last session" to describeSession(input.lastSession),
        "last failure" to (input.lastFailure ?: "none"),
    )

    fun describeSession(snapshot: VpnCounters.Snapshot?): String {
        if (snapshot == null) return "none in this process"
        return "read ${snapshot.packetsRead} pkts, wrote ${snapshot.packetsWritten} pkts, " +
            "capture dropped ${snapshot.captureDropped}"
    }

    fun format(rows: List<Pair<String, String>>): String {
        val width = rows.maxOfOrNull { it.first.length } ?: 0
        return rows.joinToString("\n") { (key, value) -> key.padEnd(width) + "  " + value }
    }
}
