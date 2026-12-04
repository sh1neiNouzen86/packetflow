package dev.packetflow.feed.net

import java.net.InetAddress
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class PacketCodecTest {
    private fun addr(vararg bytes: Int): InetAddress {
        return InetAddress.getByAddress(bytes.map { it.toByte() }.toByteArray())
    }
    private fun putU16(data: ByteArray, offset: Int, value: Int) {
        data[offset] = ((value ushr 8) and 255).toByte()
        data[offset + 1] = (value and 255).toByte()
    }
    private fun putU32(data: ByteArray, offset: Int, value: Long) {
        putU16(data, offset, ((value ushr 16) and 65535L).toInt())
        putU16(data, offset + 2, (value and 65535L).toInt())
    }
    private fun tcpSegment(sourcePort: Int, destinationPort: Int, sequence: Long, acknowledgment: Long, flags: Int, window: Int, payload: ByteArray): ByteArray {
        val tcp = ByteArray(20 + payload.size)
        putU16(tcp, 0, sourcePort)
        putU16(tcp, 2, destinationPort)
        putU32(tcp, 4, sequence)
        putU32(tcp, 8, acknowledgment)
        putU16(tcp, 12, (5 shl 12) or (flags and 511))
        putU16(tcp, 14, window)
        payload.copyInto(tcp, 20)
        return tcp
    }
    private fun udpDatagram(sourcePort: Int, destinationPort: Int, payload: ByteArray): ByteArray {
        val udp = ByteArray(8 + payload.size)
        putU16(udp, 0, sourcePort)
        putU16(udp, 2, destinationPort)
        putU16(udp, 4, udp.size)
        payload.copyInto(udp, 8)
        return udp
    }
    private fun ipv4Packet(protocol: Int, source: InetAddress, destination: InetAddress, transport: ByteArray, flagsFragment: Int): ByteArray {
        val packet = ByteArray(20 + transport.size)
        packet[0] = 0x45.toByte()
        putU16(packet, 2, packet.size)
        putU16(packet, 6, flagsFragment)
        packet[8] = 64.toByte()
        packet[9] = protocol.toByte()
        source.address.copyInto(packet, 12)
        destination.address.copyInto(packet, 16)
        transport.copyInto(packet, 20)
        return packet
    }
    private fun ipv6Packet(nextHeader: Int, source: InetAddress, destination: InetAddress, payload: ByteArray): ByteArray {
        val packet = ByteArray(40 + payload.size)
        packet[0] = 0x60.toByte()
        putU16(packet, 4, payload.size)
        packet[6] = nextHeader.toByte()
        packet[7] = 64.toByte()
        source.address.copyInto(packet, 8)
        destination.address.copyInto(packet, 24)
        payload.copyInto(packet, 40)
        return packet
    }
    private fun sumWords(data: ByteArray, offset: Int, length: Int): Long {
        var sum = 0L
        var i = offset
        val end = offset + length
        while (i + 1 < end) {
            sum += (((data[i].toInt() and 255) shl 8) or (data[i + 1].toInt() and 255)).toLong()
            i += 2
        }
        if (i < end) {
            sum += ((data[i].toInt() and 255) shl 8).toLong()
        }
        return sum
    }
    private fun fold(sum: Long): Int {
        var s = sum
        while ((s ushr 16) != 0L) {
            s = (s and 65535L) + (s ushr 16)
        }
        return (s.inv() and 65535L).toInt()
    }
    private fun manualTransportChecksum(source: InetAddress, destination: InetAddress, protocol: Int, transport: ByteArray): Int {
        val pseudo: ByteArray
        if (source.address.size == 4) {
            pseudo = ByteArray(12)
            source.address.copyInto(pseudo, 0)
            destination.address.copyInto(pseudo, 4)
            pseudo[9] = protocol.toByte()
            putU16(pseudo, 10, transport.size)
        } else {
            pseudo = ByteArray(40)
            source.address.copyInto(pseudo, 0)
            destination.address.copyInto(pseudo, 16)
            putU32(pseudo, 32, transport.size.toLong())
            pseudo[39] = protocol.toByte()
        }
        return fold(sumWords(pseudo, 0, pseudo.size) + sumWords(transport, 0, transport.size))
    }
    private fun assertParseError(raw: ByteArray, expected: ParseError) {
        try {
            PacketCodec.parse(raw)
            fail()
        } catch (e: PacketParseException) {
            assertEquals(expected, e.error)
        }
    }
    private fun assertChecksumFieldMatchesManual(source: InetAddress, destination: InetAddress, protocol: Int, transport: ByteArray, checksumOffset: Int) {
        val stored = ((transport[checksumOffset].toInt() and 255) shl 8) or (transport[checksumOffset + 1].toInt() and 255)
        val zeroed = transport.copyOf()
        zeroed[checksumOffset] = 0
        zeroed[checksumOffset + 1] = 0
        assertTrue(manualTransportChecksum(source, destination, protocol, zeroed) == stored)
    }
    @Test fun parseIpv4Tcp() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        val payload = byteArrayOf(104, 101, 108, 108, 111)
        val raw = ipv4Packet(6, src, dst, tcpSegment(12345, 80, 1000L, 2000L, 18, 64240, payload), 0)
        val packet = PacketCodec.parse(raw)
        assertEquals(4, packet.ipVersion)
        assertEquals(src, packet.source)
        assertEquals(dst, packet.destination)
        assertTrue(packet.protocol == TransportProtocol.Tcp)
        assertTrue(packet.sourcePort == 12345)
        assertTrue(packet.destinationPort == 80)
        assertTrue(packet.tcpSequence == 1000L)
        assertTrue(packet.tcpAcknowledgment == 2000L)
        assertTrue(packet.tcpFlags == 18)
        assertTrue(packet.tcpWindow == 64240)
        assertTrue(packet.payload.contentEquals(payload))
        assertEquals(20, packet.ipHeaderLength)
        assertEquals(20, packet.transportOffset)
        assertEquals(20, packet.transportHeaderLength)
        assertEquals(40, packet.payloadOffset)
        assertFalse(packet.fragmented)
        assertEquals(0, packet.fragmentOffset)
        assertFalse(packet.moreFragments)
        assertEquals(0, packet.ipv6ExtensionCount)
    }
    @Test fun parseIpv4Udp() {
        val src = addr(10, 0, 0, 3)
        val dst = addr(8, 8, 4, 4)
        val payload = byteArrayOf(1, 2, 3, 4)
        val raw = ipv4Packet(17, src, dst, udpDatagram(53, 5353, payload), 0)
        val packet = PacketCodec.parse(raw)
        assertEquals(4, packet.ipVersion)
        assertTrue(packet.protocol == TransportProtocol.Udp)
        assertTrue(packet.sourcePort == 53)
        assertTrue(packet.destinationPort == 5353)
        assertNull(packet.tcpSequence)
        assertTrue(packet.payload.contentEquals(payload))
        assertEquals(8, packet.transportHeaderLength)
        assertEquals(28, packet.payloadOffset)
        assertFalse(packet.fragmented)
    }
    @Test fun parseIpv4IcmpPreserved() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        val transport = byteArrayOf(8, 0, 0, 0, 1, 2, 3, 4)
        val packet = PacketCodec.parse(ipv4Packet(1, src, dst, transport, 0))
        assertTrue(packet.protocol == TransportProtocol.Icmp)
        assertNull(packet.sourcePort)
        assertNull(packet.destinationPort)
        assertTrue(packet.payload.contentEquals(transport))
        assertFalse(packet.fragmented)
    }
    @Test fun parseIpv4UnknownProtocolPreserved() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        val transport = byteArrayOf(9, 9, 9, 9)
        val packet = PacketCodec.parse(ipv4Packet(99, src, dst, transport, 0))
        assertTrue(packet.protocol == TransportProtocol.Other(99))
        assertNull(packet.sourcePort)
        assertTrue(packet.payload.contentEquals(transport))
    }
    @Test fun parseIpv4FirstFragmentKeepsPorts() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        val payload = byteArrayOf(104, 101, 108, 108, 111)
        val raw = ipv4Packet(6, src, dst, tcpSegment(12345, 80, 1000L, 2000L, 18, 64240, payload), 8192)
        val packet = PacketCodec.parse(raw)
        assertTrue(packet.fragmented)
        assertTrue(packet.moreFragments)
        assertEquals(0, packet.fragmentOffset)
        assertTrue(packet.sourcePort == 12345)
        assertTrue(packet.destinationPort == 80)
    }
    @Test fun parseIpv4NonFirstFragmentHasNoPorts() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        val transport = byteArrayOf(1, 2, 3, 4, 5, 6, 7, 8)
        val packet = PacketCodec.parse(ipv4Packet(6, src, dst, transport, 1))
        assertTrue(packet.fragmented)
        assertFalse(packet.moreFragments)
        assertEquals(8, packet.fragmentOffset)
        assertNull(packet.sourcePort)
        assertNull(packet.destinationPort)
        assertTrue(packet.payload.contentEquals(transport))
    }
    @Test fun parseIpv4Malformed() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        assertParseError(byteArrayOf(), ParseError.Empty)
        assertParseError(byteArrayOf(0x45.toByte()), ParseError.Truncated(20, 1))
        val badVersion = ByteArray(20)
        badVersion[0] = 0x50.toByte()
        assertParseError(badVersion, ParseError.InvalidVersion(5))
        val badIhl = ByteArray(20)
        badIhl[0] = 0x44.toByte()
        assertParseError(badIhl, ParseError.InvalidHeaderLength(4))
        val shortTotal = ByteArray(20)
        shortTotal[0] = 0x45.toByte()
        putU16(shortTotal, 2, 10)
        assertParseError(shortTotal, ParseError.InvalidLength(10))
        val longTotal = ByteArray(20)
        longTotal[0] = 0x45.toByte()
        putU16(longTotal, 2, 100)
        assertParseError(longTotal, ParseError.Truncated(100, 20))
        val badDataOffset = ByteArray(20)
        putU16(badDataOffset, 12, 4 shl 12)
        assertParseError(ipv4Packet(6, src, dst, badDataOffset, 0), ParseError.InvalidHeaderLength(4))
        val shortUdp = ByteArray(8)
        putU16(shortUdp, 4, 4)
        assertParseError(ipv4Packet(17, src, dst, shortUdp, 0), ParseError.InvalidLength(4))
        val longUdp = ByteArray(8)
        putU16(longUdp, 4, 100)
        assertParseError(ipv4Packet(17, src, dst, longUdp, 0), ParseError.Truncated(120, 28))
        val oversize = ByteArray(32768)
        oversize[0] = 0x45.toByte()
        assertParseError(oversize, ParseError.InvalidLength(32768))
        assertNull(PacketCodec.tryParse(byteArrayOf()))
        assertNotNull(PacketCodec.tryParse(ipv4Packet(6, src, dst, tcpSegment(12345, 80, 1L, 2L, 2, 1024, byteArrayOf()), 0)))
    }
    @Test fun parseIpv6Tcp() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        val payload = byteArrayOf(7, 7, 7)
        val raw = ipv6Packet(6, src, dst, tcpSegment(443, 8443, 5000L, 6000L, 2, 32768, payload))
        val packet = PacketCodec.parse(raw)
        assertEquals(6, packet.ipVersion)
        assertEquals(src, packet.source)
        assertEquals(dst, packet.destination)
        assertTrue(packet.protocol == TransportProtocol.Tcp)
        assertTrue(packet.sourcePort == 443)
        assertTrue(packet.destinationPort == 8443)
        assertTrue(packet.tcpSequence == 5000L)
        assertTrue(packet.tcpAcknowledgment == 6000L)
        assertTrue(packet.tcpFlags == 2)
        assertTrue(packet.tcpWindow == 32768)
        assertTrue(packet.payload.contentEquals(payload))
        assertEquals(40, packet.ipHeaderLength)
        assertEquals(40, packet.transportOffset)
        assertEquals(20, packet.transportHeaderLength)
        assertEquals(60, packet.payloadOffset)
        assertEquals(0, packet.ipv6ExtensionCount)
        assertFalse(packet.fragmented)
    }
    @Test fun parseIpv6Udp() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        val payload = byteArrayOf(1, 2, 3, 4)
        val packet = PacketCodec.parse(ipv6Packet(17, src, dst, udpDatagram(1234, 53, payload)))
        assertTrue(packet.protocol == TransportProtocol.Udp)
        assertTrue(packet.sourcePort == 1234)
        assertTrue(packet.destinationPort == 53)
        assertTrue(packet.payload.contentEquals(payload))
        assertEquals(48, packet.payloadOffset)
    }
    @Test fun parseIpv6Icmpv6Preserved() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        val transport = byteArrayOf(-128, 0, 0, 0, 1, 2, 3, 4)
        val packet = PacketCodec.parse(ipv6Packet(58, src, dst, transport))
        assertTrue(packet.protocol == TransportProtocol.Icmpv6)
        assertNull(packet.sourcePort)
        assertTrue(packet.payload.contentEquals(transport))
    }
    @Test fun parseIpv6HopByHopExtension() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        val payload = byteArrayOf(104, 101, 108, 108, 111)
        val ext = ByteArray(8)
        ext[0] = 6.toByte()
        val raw = ipv6Packet(0, src, dst, ext + tcpSegment(12345, 80, 1000L, 2000L, 18, 64240, payload))
        val packet = PacketCodec.parse(raw)
        assertEquals(1, packet.ipv6ExtensionCount)
        assertEquals(48, packet.transportOffset)
        assertEquals(68, packet.payloadOffset)
        assertTrue(packet.sourcePort == 12345)
        assertTrue(packet.destinationPort == 80)
        assertTrue(packet.payload.contentEquals(payload))
    }
    @Test fun parseIpv6ExtensionChain() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        val ext1 = ByteArray(8)
        ext1[0] = 60.toByte()
        val ext2 = ByteArray(8)
        ext2[0] = 6.toByte()
        val payload = byteArrayOf(1, 2, 3)
        val raw = ipv6Packet(43, src, dst, ext1 + ext2 + tcpSegment(12345, 80, 1L, 2L, 2, 1024, payload))
        val packet = PacketCodec.parse(raw)
        assertEquals(2, packet.ipv6ExtensionCount)
        assertEquals(56, packet.transportOffset)
        assertTrue(packet.sourcePort == 12345)
    }
    @Test fun parseIpv6FragmentFirstKeepsPorts() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        val frag = ByteArray(8)
        frag[0] = 6.toByte()
        putU16(frag, 2, 1)
        val payload = byteArrayOf(104, 101, 108, 108, 111)
        val raw = ipv6Packet(44, src, dst, frag + tcpSegment(12345, 80, 1000L, 2000L, 18, 64240, payload))
        val packet = PacketCodec.parse(raw)
        assertEquals(1, packet.ipv6ExtensionCount)
        assertTrue(packet.fragmented)
        assertTrue(packet.moreFragments)
        assertEquals(0, packet.fragmentOffset)
        assertTrue(packet.sourcePort == 12345)
        assertTrue(packet.destinationPort == 80)
    }
    @Test fun parseIpv6FragmentNonFirstHasNoPorts() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        val frag = ByteArray(8)
        frag[0] = 6.toByte()
        putU16(frag, 2, 8)
        val transport = byteArrayOf(1, 2, 3, 4, 5, 6, 7, 8)
        val packet = PacketCodec.parse(ipv6Packet(44, src, dst, frag + transport))
        assertTrue(packet.fragmented)
        assertFalse(packet.moreFragments)
        assertEquals(8, packet.fragmentOffset)
        assertNull(packet.sourcePort)
        assertTrue(packet.payload.contentEquals(transport))
    }
    @Test fun parseIpv6EspPreserved() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        val transport = byteArrayOf(1, 2, 3, 4, 5, 6, 7, 8)
        val packet = PacketCodec.parse(ipv6Packet(50, src, dst, transport))
        assertTrue(packet.protocol == TransportProtocol.Other(50))
        assertNull(packet.sourcePort)
        assertEquals(40, packet.transportOffset)
        assertEquals(0, packet.transportHeaderLength)
        assertEquals(40, packet.payloadOffset)
        assertTrue(packet.payload.contentEquals(transport))
    }
    @Test fun parseIpv6Malformed() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        assertParseError(byteArrayOf(), ParseError.Empty)
        val truncated = ByteArray(10)
        truncated[0] = 0x60.toByte()
        assertParseError(truncated, ParseError.Truncated(40, 10))
        assertParseError(ipv6Packet(6, src, dst, byteArrayOf()), ParseError.InvalidLength(0))
        val longPayload = ByteArray(40)
        longPayload[0] = 0x60.toByte()
        putU16(longPayload, 4, 100)
        assertParseError(longPayload, ParseError.Truncated(140, 40))
        var many = ByteArray(0)
        for (i in 0 until 9) {
            val h = ByteArray(8)
            h[0] = (if (i == 8) 6 else 0).toByte()
            many = many + h
        }
        many = many + tcpSegment(12345, 80, 1L, 2L, 2, 1024, byteArrayOf())
        assertParseError(ipv6Packet(0, src, dst, many), ParseError.TooManyExtensionHeaders(8))
        assertParseError(ipv6Packet(0, src, dst, byteArrayOf(6, 0, 0, 0)), ParseError.Truncated(48, 44))
        assertNull(PacketCodec.tryParse(byteArrayOf()))
    }
    @Test fun buildIpv4TcpRoundTrip() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        val payload = byteArrayOf(104, 101, 108, 108, 111)
        val raw = PacketCodec.buildTcpPacket(src, dst, 12345, 80, 1000L, 2000L, 18, 64240, payload)
        assertTrue(raw[0] == 0x45.toByte())
        assertTrue(raw[8] == 64.toByte())
        assertTrue(raw[9] == 6.toByte())
        assertTrue((((raw[2].toInt() and 255) shl 8) or (raw[3].toInt() and 255)) == raw.size)
        assertTrue(PacketCodec.internetChecksum(raw, 0, 20) == 0)
        val transport = raw.copyOfRange(20, raw.size)
        assertTrue(PacketCodec.transportChecksum(src, dst, 6, transport) == 0)
        assertChecksumFieldMatchesManual(src, dst, 6, transport, 16)
        val packet = PacketCodec.parse(raw)
        assertTrue(packet.protocol == TransportProtocol.Tcp)
        assertTrue(packet.sourcePort == 12345)
        assertTrue(packet.destinationPort == 80)
        assertTrue(packet.tcpSequence == 1000L)
        assertTrue(packet.tcpAcknowledgment == 2000L)
        assertTrue(packet.tcpFlags == 18)
        assertTrue(packet.payload.contentEquals(payload))
    }
    @Test fun buildIpv4UdpRoundTrip() {
        val src = addr(10, 0, 0, 3)
        val dst = addr(8, 8, 4, 4)
        val payload = byteArrayOf(1, 2, 3, 4)
        val raw = PacketCodec.buildUdpPacket(src, dst, 53, 5353, payload)
        assertTrue(raw[0] == 0x45.toByte())
        assertTrue(raw[9] == 17.toByte())
        assertTrue(PacketCodec.internetChecksum(raw, 0, 20) == 0)
        val transport = raw.copyOfRange(20, raw.size)
        val stored = ((transport[6].toInt() and 255) shl 8) or (transport[7].toInt() and 255)
        assertTrue(stored != 0)
        assertTrue(PacketCodec.transportChecksum(src, dst, 17, transport) == 0)
        assertChecksumFieldMatchesManual(src, dst, 17, transport, 6)
        val packet = PacketCodec.parse(raw)
        assertTrue(packet.protocol == TransportProtocol.Udp)
        assertTrue(packet.sourcePort == 53)
        assertTrue(packet.destinationPort == 5353)
        assertTrue(packet.payload.contentEquals(payload))
    }
    @Test fun buildIpv6TcpRoundTrip() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        val payload = byteArrayOf(104, 101, 108, 108, 111)
        val raw = PacketCodec.buildTcpPacket(src, dst, 443, 8443, 5000L, 6000L, 2, 32768, payload)
        assertTrue(raw[0] == 0x60.toByte())
        assertTrue(raw[6] == 6.toByte())
        assertTrue(raw[7] == 64.toByte())
        assertTrue((((raw[4].toInt() and 255) shl 8) or (raw[5].toInt() and 255)) == raw.size - 40)
        val transport = raw.copyOfRange(40, raw.size)
        assertTrue(PacketCodec.transportChecksum(src, dst, 6, transport) == 0)
        assertChecksumFieldMatchesManual(src, dst, 6, transport, 16)
        val packet = PacketCodec.parse(raw)
        assertTrue(packet.protocol == TransportProtocol.Tcp)
        assertTrue(packet.sourcePort == 443)
        assertTrue(packet.destinationPort == 8443)
        assertTrue(packet.tcpSequence == 5000L)
        assertTrue(packet.payload.contentEquals(payload))
    }
    @Test fun buildIpv6UdpRoundTrip() {
        val src = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        val payload = byteArrayOf(1, 2, 3, 4)
        val raw = PacketCodec.buildUdpPacket(src, dst, 1234, 53, payload)
        assertTrue(raw[0] == 0x60.toByte())
        assertTrue(raw[6] == 17.toByte())
        val transport = raw.copyOfRange(40, raw.size)
        val stored = ((transport[6].toInt() and 255) shl 8) or (transport[7].toInt() and 255)
        assertTrue(stored != 0)
        assertTrue(PacketCodec.transportChecksum(src, dst, 17, transport) == 0)
        assertChecksumFieldMatchesManual(src, dst, 17, transport, 6)
        val packet = PacketCodec.parse(raw)
        assertTrue(packet.protocol == TransportProtocol.Udp)
        assertTrue(packet.sourcePort == 1234)
        assertTrue(packet.destinationPort == 53)
        assertTrue(packet.payload.contentEquals(payload))
    }
    @Test fun buildTcpResponseSwapsEndpoints() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        val payload = byteArrayOf(104, 101, 108, 108, 111)
        val request = PacketCodec.parse(ipv4Packet(6, src, dst, tcpSegment(12345, 80, 1000L, 2000L, 18, 64240, payload), 0))
        val response = PacketCodec.buildTcpResponse(request, 5000L, 1001L, 18, 32768, payload)
        val packet = PacketCodec.parse(response)
        assertEquals(dst, packet.source)
        assertEquals(src, packet.destination)
        assertTrue(packet.sourcePort == 80)
        assertTrue(packet.destinationPort == 12345)
        assertTrue(packet.tcpSequence == 5000L)
        assertTrue(packet.tcpAcknowledgment == 1001L)
        assertTrue(packet.tcpFlags == 18)
        assertTrue(packet.tcpWindow == 32768)
        assertTrue(packet.payload.contentEquals(payload))
    }
    @Test fun buildUdpResponseSwapsEndpoints() {
        val src = addr(10, 0, 0, 3)
        val dst = addr(8, 8, 4, 4)
        val payload = byteArrayOf(1, 2, 3, 4)
        val request = PacketCodec.parse(ipv4Packet(17, src, dst, udpDatagram(53, 5353, payload), 0))
        val response = PacketCodec.buildUdpResponse(request, payload)
        val packet = PacketCodec.parse(response)
        assertEquals(dst, packet.source)
        assertEquals(src, packet.destination)
        assertTrue(packet.sourcePort == 5353)
        assertTrue(packet.destinationPort == 53)
        assertTrue(packet.payload.contentEquals(payload))
    }
    @Test(expected = IllegalArgumentException::class) fun buildUdpResponseRejectsTcp() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        val request = PacketCodec.parse(ipv4Packet(6, src, dst, tcpSegment(12345, 80, 1L, 2L, 2, 1024, byteArrayOf()), 0))
        PacketCodec.buildUdpResponse(request, byteArrayOf())
    }
    @Test(expected = IllegalArgumentException::class) fun buildTcpResponseRejectsUdp() {
        val src = addr(10, 0, 0, 3)
        val dst = addr(8, 8, 4, 4)
        val request = PacketCodec.parse(ipv4Packet(17, src, dst, udpDatagram(53, 5353, byteArrayOf(1)), 0))
        PacketCodec.buildTcpResponse(request, 1L, 2L, 2, 1024, byteArrayOf())
    }
    @Test(expected = IllegalArgumentException::class) fun buildRejectsMixedAddressFamilies() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(32, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2)
        PacketCodec.buildTcpPacket(src, dst, 12345, 80, 1L, 2L, 2, 1024, byteArrayOf())
    }
    @Test(expected = IllegalArgumentException::class) fun buildTcpPacketRejectsPort65536() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        PacketCodec.buildTcpPacket(src, dst, 65536, 80, 1L, 2L, 2, 1024, byteArrayOf())
    }
    @Test(expected = IllegalArgumentException::class) fun buildTcpPacketRejectsNegativeWindow() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        PacketCodec.buildTcpPacket(src, dst, 12345, 80, 1L, 2L, 2, -1, byteArrayOf())
    }
    @Test fun flowKeyFromPacket() {
        val src = addr(10, 0, 0, 2)
        val dst = addr(8, 8, 8, 8)
        val tcp = PacketCodec.parse(ipv4Packet(6, src, dst, tcpSegment(12345, 80, 1L, 2L, 2, 1024, byteArrayOf()), 0))
        val key = FlowKey.from(tcp)
        assertNotNull(key)
        assertTrue(key == FlowKey(src, dst, 12345, 80, TransportProtocol.Tcp))
        assertTrue(key!!.reverse() == FlowKey(dst, src, 80, 12345, TransportProtocol.Tcp))
        assertTrue(key.isTcp)
        assertFalse(key.isUdp)
        val udp = PacketCodec.parse(ipv4Packet(17, src, dst, udpDatagram(53, 5353, byteArrayOf(1)), 0))
        val ukey = FlowKey.from(udp)
        assertNotNull(ukey)
        assertTrue(ukey!!.isUdp)
        assertFalse(ukey.isTcp)
        val icmp = PacketCodec.parse(ipv4Packet(1, src, dst, byteArrayOf(8, 0, 0, 0), 0))
        assertNull(FlowKey.from(icmp))
        val frag = PacketCodec.parse(ipv4Packet(6, src, dst, byteArrayOf(1, 2, 3, 4), 1))
        assertNull(FlowKey.from(frag))
    }
    @Test fun internetChecksumKnownValues() {
        assertTrue(PacketCodec.internetChecksum(byteArrayOf(0, 0), 0, 2) == 65535)
        assertTrue(PacketCodec.internetChecksum(byteArrayOf(0, 1), 0, 2) == 65534)
        assertTrue(PacketCodec.internetChecksum(byteArrayOf(1, 2, 3), 0, 3) == 64509)
    }
}
