package dev.packetflow.feed.net

import java.net.InetAddress

sealed class TransportProtocol {
    object Tcp : TransportProtocol()
    object Udp : TransportProtocol()
    object Icmp : TransportProtocol()
    object Icmpv6 : TransportProtocol()
    data class Other(val number: Int) : TransportProtocol()
    companion object {
        fun fromNumber(n: Int): TransportProtocol = when (n) {
            6 -> Tcp
            17 -> Udp
            1 -> Icmp
            58 -> Icmpv6
            else -> Other(n)
        }
    }
    fun number(): Int = when (this) {
        is Tcp -> 6
        is Udp -> 17
        is Icmp -> 1
        is Icmpv6 -> 58
        is Other -> number
    }
}

sealed class ParseError {
    object Empty : ParseError()
    data class Truncated(val expected: Int, val actual: Int) : ParseError()
    data class InvalidVersion(val version: Int) : ParseError()
    data class InvalidHeaderLength(val length: Int) : ParseError()
    data class InvalidLength(val length: Int) : ParseError()
    data class TooManyExtensionHeaders(val max: Int) : ParseError()
    data class MalformedExtensionHeader(val header: Int) : ParseError()
}

class PacketParseException(val error: ParseError) : IllegalArgumentException(error.toString())

data class PacketSummary(
    val ipVersion: Int,
    val source: InetAddress,
    val destination: InetAddress,
    val protocol: TransportProtocol,
    val sourcePort: Int?,
    val destinationPort: Int?,
    val fragmented: Boolean,
)

class IpPacket(
    val raw: ByteArray,
    val summary: PacketSummary,
    val ipHeaderLength: Int,
    val transportOffset: Int,
    val transportHeaderLength: Int,
    val payloadOffset: Int,
    val payload: ByteArray,
    val tcpSequence: Long?,
    val tcpAcknowledgment: Long?,
    val tcpFlags: Int?,
    val tcpWindow: Int?,
    val fragmentOffset: Int,
    val moreFragments: Boolean,
    val ipv6ExtensionCount: Int,
) {
    val ipVersion: Int get() = summary.ipVersion
    val source: InetAddress get() = summary.source
    val destination: InetAddress get() = summary.destination
    val protocol: TransportProtocol get() = summary.protocol
    val sourcePort: Int? get() = summary.sourcePort
    val destinationPort: Int? get() = summary.destinationPort
    val fragmented: Boolean get() = summary.fragmented
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is IpPacket) return false
        return raw.contentEquals(other.raw) && summary == other.summary && ipHeaderLength == other.ipHeaderLength && transportOffset == other.transportOffset && transportHeaderLength == other.transportHeaderLength && payloadOffset == other.payloadOffset && payload.contentEquals(other.payload) && tcpSequence == other.tcpSequence && tcpAcknowledgment == other.tcpAcknowledgment && tcpFlags == other.tcpFlags && tcpWindow == other.tcpWindow && fragmentOffset == other.fragmentOffset && moreFragments == other.moreFragments && ipv6ExtensionCount == other.ipv6ExtensionCount
    }
    override fun hashCode(): Int {
        var result = raw.contentHashCode()
        result = 31 * result + summary.hashCode()
        result = 31 * result + ipHeaderLength
        result = 31 * result + transportOffset
        result = 31 * result + transportHeaderLength
        result = 31 * result + payloadOffset
        result = 31 * result + payload.contentHashCode()
        result = 31 * result + (tcpSequence?.hashCode() ?: 0)
        result = 31 * result + (tcpAcknowledgment?.hashCode() ?: 0)
        result = 31 * result + (tcpFlags ?: 0)
        result = 31 * result + (tcpWindow ?: 0)
        result = 31 * result + fragmentOffset
        result = 31 * result + moreFragments.hashCode()
        result = 31 * result + ipv6ExtensionCount
        return result
    }
}
