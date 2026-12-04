package dev.packetflow.feed.net

import java.net.InetAddress

data class FlowKey(
    val source: InetAddress,
    val destination: InetAddress,
    val sourcePort: Int,
    val destinationPort: Int,
    val protocol: TransportProtocol,
) {
    companion object {
        fun from(packet: IpPacket): FlowKey? {
            val sourcePort = packet.sourcePort ?: return null
            val destinationPort = packet.destinationPort ?: return null
            return FlowKey(packet.source, packet.destination, sourcePort, destinationPort, packet.protocol)
        }
    }

    fun reverse(): FlowKey = FlowKey(destination, source, destinationPort, sourcePort, protocol)

    val isTcp: Boolean get() = protocol == TransportProtocol.Tcp
    val isUdp: Boolean get() = protocol == TransportProtocol.Udp
}
