package dev.packetflow.feed.net

import java.net.Inet4Address
import java.net.Inet6Address
import java.net.InetAddress

object PacketCodec {
    const val MAX_PACKET_SIZE = 32767
    const val MAX_IPV6_EXTENSION_HEADERS = 8
    const val IPV4_MIN_HEADER_LENGTH = 20
    const val IPV6_HEADER_LENGTH = 40
    const val TCP_MIN_HEADER_LENGTH = 20
    const val UDP_HEADER_LENGTH = 8
    const val TCP_FLAG_FIN = 1
    const val TCP_FLAG_SYN = 2
    const val TCP_FLAG_RST = 4
    const val TCP_FLAG_PSH = 8
    const val TCP_FLAG_ACK = 16
    const val TCP_FLAG_URG = 32

    fun parse(raw: ByteArray): IpPacket {
        if (raw.isEmpty()) throw PacketParseException(ParseError.Empty)
        if (raw.size > MAX_PACKET_SIZE) throw PacketParseException(ParseError.InvalidLength(raw.size))
        val version = (raw[0].toInt() ushr 4) and 15
        return when (version) {
            4 -> parseIpv4(raw)
            6 -> parseIpv6(raw)
            else -> throw PacketParseException(ParseError.InvalidVersion(version))
        }
    }

    fun tryParse(raw: ByteArray): IpPacket? {
        return try {
            parse(raw)
        } catch (e: PacketParseException) {
            null
        }
    }

    fun buildTcpPacket(source: InetAddress, destination: InetAddress, sourcePort: Int, destinationPort: Int, sequence: Long, acknowledgment: Long, flags: Int, window: Int, payload: ByteArray = byteArrayOf()): ByteArray {
        require(sourcePort in 0..65535)
        require(destinationPort in 0..65535)
        require(window in 0..65535)
        val tcp = ByteArray(TCP_MIN_HEADER_LENGTH + payload.size)
        putU16(tcp, 0, sourcePort)
        putU16(tcp, 2, destinationPort)
        putU32(tcp, 4, sequence)
        putU32(tcp, 8, acknowledgment)
        putU16(tcp, 12, (5 shl 12) or (flags and 511))
        putU16(tcp, 14, window)
        payload.copyInto(tcp, TCP_MIN_HEADER_LENGTH)
        putU16(tcp, 16, transportChecksum(source, destination, 6, tcp))
        return wrapIp(source, destination, 6, tcp)
    }

    fun buildUdpPacket(source: InetAddress, destination: InetAddress, sourcePort: Int, destinationPort: Int, payload: ByteArray = byteArrayOf()): ByteArray {
        require(sourcePort in 0..65535)
        require(destinationPort in 0..65535)
        val udp = ByteArray(UDP_HEADER_LENGTH + payload.size)
        putU16(udp, 0, sourcePort)
        putU16(udp, 2, destinationPort)
        putU16(udp, 4, udp.size)
        payload.copyInto(udp, UDP_HEADER_LENGTH)
        var checksum = transportChecksum(source, destination, 17, udp)
        if (checksum == 0) checksum = 65535
        putU16(udp, 6, checksum)
        return wrapIp(source, destination, 17, udp)
    }

    fun buildTcpResponse(request: IpPacket, sequence: Long, acknowledgment: Long, flags: Int, window: Int, payload: ByteArray = byteArrayOf()): ByteArray {
        require(request.protocol == TransportProtocol.Tcp)
        val sourcePort = request.destinationPort ?: throw IllegalArgumentException()
        val destinationPort = request.sourcePort ?: throw IllegalArgumentException()
        return buildTcpPacket(request.destination, request.source, sourcePort, destinationPort, sequence, acknowledgment, flags, window, payload)
    }

    fun buildUdpResponse(request: IpPacket, payload: ByteArray = byteArrayOf()): ByteArray {
        require(request.protocol == TransportProtocol.Udp)
        val sourcePort = request.destinationPort ?: throw IllegalArgumentException()
        val destinationPort = request.sourcePort ?: throw IllegalArgumentException()
        return buildUdpPacket(request.destination, request.source, sourcePort, destinationPort, payload)
    }

    fun internetChecksum(data: ByteArray, offset: Int, length: Int): Int {
        return foldChecksum(sumWords(data, offset, length))
    }

    fun transportChecksum(source: InetAddress, destination: InetAddress, protocolNumber: Int, transport: ByteArray): Int {
        val pseudo: ByteArray
        if (source is Inet4Address && destination is Inet4Address) {
            pseudo = ByteArray(12)
            source.address.copyInto(pseudo, 0)
            destination.address.copyInto(pseudo, 4)
            pseudo[9] = protocolNumber.toByte()
            putU16(pseudo, 10, transport.size)
        } else if (source is Inet6Address && destination is Inet6Address) {
            pseudo = ByteArray(40)
            source.address.copyInto(pseudo, 0)
            destination.address.copyInto(pseudo, 16)
            putU32(pseudo, 32, transport.size.toLong())
            pseudo[39] = protocolNumber.toByte()
        } else {
            throw IllegalArgumentException()
        }
        return foldChecksum(sumWords(pseudo, 0, pseudo.size) + sumWords(transport, 0, transport.size))
    }

    private fun wrapIp(source: InetAddress, destination: InetAddress, protocolNumber: Int, transport: ByteArray): ByteArray {
        if (source is Inet4Address && destination is Inet4Address) {
            val packet = ByteArray(IPV4_MIN_HEADER_LENGTH + transport.size)
            packet[0] = 0x45.toByte()
            putU16(packet, 2, packet.size)
            packet[8] = 64.toByte()
            packet[9] = protocolNumber.toByte()
            source.address.copyInto(packet, 12)
            destination.address.copyInto(packet, 16)
            transport.copyInto(packet, IPV4_MIN_HEADER_LENGTH)
            putU16(packet, 10, internetChecksum(packet, 0, IPV4_MIN_HEADER_LENGTH))
            return packet
        }
        if (source is Inet6Address && destination is Inet6Address) {
            val packet = ByteArray(IPV6_HEADER_LENGTH + transport.size)
            packet[0] = 0x60.toByte()
            putU16(packet, 4, transport.size)
            packet[6] = protocolNumber.toByte()
            packet[7] = 64.toByte()
            source.address.copyInto(packet, 8)
            destination.address.copyInto(packet, 24)
            transport.copyInto(packet, IPV6_HEADER_LENGTH)
            return packet
        }
        throw IllegalArgumentException()
    }

    private fun parseIpv4(raw: ByteArray): IpPacket {
        if (raw.size < IPV4_MIN_HEADER_LENGTH) throw PacketParseException(ParseError.Truncated(IPV4_MIN_HEADER_LENGTH, raw.size))
        val ihl = raw[0].toInt() and 15
        if (ihl < 5) throw PacketParseException(ParseError.InvalidHeaderLength(ihl))
        val headerLength = ihl * 4
        if (raw.size < headerLength) throw PacketParseException(ParseError.Truncated(headerLength, raw.size))
        val totalLength = u16(raw, 2)
        if (totalLength < headerLength) throw PacketParseException(ParseError.InvalidLength(totalLength))
        if (raw.size < totalLength) throw PacketParseException(ParseError.Truncated(totalLength, raw.size))
        val bytes = raw.copyOf(totalLength)
        val protocolNumber = bytes[9].toInt() and 255
        val source = InetAddress.getByAddress(bytes.copyOfRange(12, 16))
        val destination = InetAddress.getByAddress(bytes.copyOfRange(16, 20))
        val flagsFragment = u16(bytes, 6)
        val fragmentOffset = (flagsFragment and 8191) * 8
        val moreFragments = (flagsFragment and 8192) != 0
        val fragmented = moreFragments || fragmentOffset != 0
        if (fragmentOffset != 0) {
            val summary = PacketSummary(4, source, destination, TransportProtocol.fromNumber(protocolNumber), null, null, true)
            return IpPacket(bytes, summary, headerLength, headerLength, 0, headerLength, bytes.copyOfRange(headerLength, bytes.size), null, null, null, null, fragmentOffset, moreFragments, 0)
        }
        val t = parseTransport(bytes, headerLength, protocolNumber)
        val summary = PacketSummary(4, source, destination, TransportProtocol.fromNumber(protocolNumber), t.sourcePort, t.destinationPort, fragmented)
        return IpPacket(bytes, summary, headerLength, headerLength, t.headerLength, t.payloadOffset, t.payload, t.tcpSequence, t.tcpAcknowledgment, t.tcpFlags, t.tcpWindow, fragmentOffset, moreFragments, 0)
    }

    private fun parseIpv6(raw: ByteArray): IpPacket {
        if (raw.size < IPV6_HEADER_LENGTH) throw PacketParseException(ParseError.Truncated(IPV6_HEADER_LENGTH, raw.size))
        val payloadLength = u16(raw, 4)
        if (payloadLength == 0) throw PacketParseException(ParseError.InvalidLength(0))
        val totalLength = IPV6_HEADER_LENGTH + payloadLength
        if (raw.size < totalLength) throw PacketParseException(ParseError.Truncated(totalLength, raw.size))
        val bytes = raw.copyOf(totalLength)
        var nextHeader = bytes[6].toInt() and 255
        val source = InetAddress.getByAddress(bytes.copyOfRange(8, 24))
        val destination = InetAddress.getByAddress(bytes.copyOfRange(24, 40))
        var offset = IPV6_HEADER_LENGTH
        var extensionCount = 0
        var fragmentOffset = 0
        var moreFragments = false
        while (nextHeader == 0 || nextHeader == 43 || nextHeader == 60 || nextHeader == 44 || nextHeader == 51 || nextHeader == 135) {
            if (extensionCount >= MAX_IPV6_EXTENSION_HEADERS) throw PacketParseException(ParseError.TooManyExtensionHeaders(MAX_IPV6_EXTENSION_HEADERS))
            if (nextHeader == 44) {
                if (bytes.size - offset < 8) throw PacketParseException(ParseError.Truncated(offset + 8, bytes.size))
                val frag = u16(bytes, offset + 2)
                fragmentOffset = (frag ushr 3) * 8
                moreFragments = (frag and 1) != 0
                nextHeader = bytes[offset].toInt() and 255
                offset += 8
                extensionCount++
                continue
            }
            if (nextHeader == 51) {
                if (bytes.size - offset < 8) throw PacketParseException(ParseError.Truncated(offset + 8, bytes.size))
                val headerLength = ((bytes[offset + 1].toInt() and 255) + 2) * 4
                if (bytes.size - offset < headerLength) throw PacketParseException(ParseError.Truncated(offset + headerLength, bytes.size))
                nextHeader = bytes[offset].toInt() and 255
                offset += headerLength
                extensionCount++
                continue
            }
            if (bytes.size - offset < 8) throw PacketParseException(ParseError.Truncated(offset + 8, bytes.size))
            val headerLength = ((bytes[offset + 1].toInt() and 255) + 1) * 8
            if (bytes.size - offset < headerLength) throw PacketParseException(ParseError.Truncated(offset + headerLength, bytes.size))
            nextHeader = bytes[offset].toInt() and 255
            offset += headerLength
            extensionCount++
        }
        if (nextHeader == 50) {
            val summary = PacketSummary(6, source, destination, TransportProtocol.fromNumber(50), null, null, false)
            return IpPacket(bytes, summary, IPV6_HEADER_LENGTH, offset, 0, offset, bytes.copyOfRange(offset, bytes.size), null, null, null, null, 0, false, extensionCount)
        }
        val fragmented = moreFragments || fragmentOffset != 0
        if (fragmentOffset != 0) {
            val summary = PacketSummary(6, source, destination, TransportProtocol.fromNumber(nextHeader), null, null, true)
            return IpPacket(bytes, summary, IPV6_HEADER_LENGTH, offset, 0, offset, bytes.copyOfRange(offset, bytes.size), null, null, null, null, fragmentOffset, moreFragments, extensionCount)
        }
        val t = parseTransport(bytes, offset, nextHeader)
        val summary = PacketSummary(6, source, destination, TransportProtocol.fromNumber(nextHeader), t.sourcePort, t.destinationPort, fragmented)
        return IpPacket(bytes, summary, IPV6_HEADER_LENGTH, offset, t.headerLength, t.payloadOffset, t.payload, t.tcpSequence, t.tcpAcknowledgment, t.tcpFlags, t.tcpWindow, fragmentOffset, moreFragments, extensionCount)
    }

    private class TransportData(val headerLength: Int, val payloadOffset: Int, val payload: ByteArray, val sourcePort: Int?, val destinationPort: Int?, val tcpSequence: Long?, val tcpAcknowledgment: Long?, val tcpFlags: Int?, val tcpWindow: Int?)

    private fun parseTransport(bytes: ByteArray, offset: Int, protocolNumber: Int): TransportData {
        val protocol = TransportProtocol.fromNumber(protocolNumber)
        if (protocol == TransportProtocol.Tcp) {
            if (bytes.size - offset < TCP_MIN_HEADER_LENGTH) throw PacketParseException(ParseError.Truncated(offset + TCP_MIN_HEADER_LENGTH, bytes.size))
            val dataOffset = (bytes[offset + 12].toInt() ushr 4) and 15
            if (dataOffset < 5) throw PacketParseException(ParseError.InvalidHeaderLength(dataOffset))
            val headerLength = dataOffset * 4
            if (bytes.size - offset < headerLength) throw PacketParseException(ParseError.Truncated(offset + headerLength, bytes.size))
            val flags = ((bytes[offset + 12].toInt() and 1) shl 8) or (bytes[offset + 13].toInt() and 255)
            return TransportData(headerLength, offset + headerLength, bytes.copyOfRange(offset + headerLength, bytes.size), u16(bytes, offset), u16(bytes, offset + 2), u32(bytes, offset + 4), u32(bytes, offset + 8), flags, u16(bytes, offset + 14))
        }
        if (protocol == TransportProtocol.Udp) {
            if (bytes.size - offset < UDP_HEADER_LENGTH) throw PacketParseException(ParseError.Truncated(offset + UDP_HEADER_LENGTH, bytes.size))
            val length = u16(bytes, offset + 4)
            if (length < UDP_HEADER_LENGTH) throw PacketParseException(ParseError.InvalidLength(length))
            if (offset + length > bytes.size) throw PacketParseException(ParseError.Truncated(offset + length, bytes.size))
            return TransportData(UDP_HEADER_LENGTH, offset + UDP_HEADER_LENGTH, bytes.copyOfRange(offset + UDP_HEADER_LENGTH, offset + length), u16(bytes, offset), u16(bytes, offset + 2), null, null, null, null)
        }
        return TransportData(0, offset, bytes.copyOfRange(offset, bytes.size), null, null, null, null, null, null)
    }

    private fun u16(data: ByteArray, offset: Int): Int {
        return ((data[offset].toInt() and 255) shl 8) or (data[offset + 1].toInt() and 255)
    }

    private fun u32(data: ByteArray, offset: Int): Long {
        return (u16(data, offset).toLong() shl 16) or u16(data, offset + 2).toLong()
    }

    private fun putU16(data: ByteArray, offset: Int, value: Int) {
        data[offset] = ((value ushr 8) and 255).toByte()
        data[offset + 1] = (value and 255).toByte()
    }

    private fun putU32(data: ByteArray, offset: Int, value: Long) {
        putU16(data, offset, ((value ushr 16) and 65535L).toInt())
        putU16(data, offset + 2, (value and 65535L).toInt())
    }

    private fun sumWords(data: ByteArray, offset: Int, length: Int): Long {
        var sum = 0L
        var i = offset
        val end = offset + length
        while (i + 1 < end) {
            sum += u16(data, i).toLong()
            i += 2
        }
        if (i < end) {
            sum += ((data[i].toInt() and 255) shl 8).toLong()
        }
        return sum
    }

    private fun foldChecksum(sum: Long): Int {
        var s = sum
        while ((s ushr 16) != 0L) {
            s = (s and 65535L) + (s ushr 16)
        }
        return (s.inv() and 65535L).toInt()
    }
}
