package dev.packetflow.feed.net

import dev.packetflow.feed.vpn.EngineResult
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume
import org.junit.Test

class UdpForwarderTest {
    private val forwarders = mutableListOf<UdpForwarder>()
    private val sockets = mutableListOf<DatagramSocket>()

    @After
    fun tearDown() {
        forwarders.forEach { try { it.close() } catch (e: Exception) { } }
        sockets.forEach { try { it.close() } catch (e: Exception) { } }
    }

    private fun track(forwarder: UdpForwarder): UdpForwarder {
        forwarders.add(forwarder)
        return forwarder
    }

    private fun trackSocket(socket: DatagramSocket): DatagramSocket {
        sockets.add(socket)
        return socket
    }

    private fun startEcho(address: InetAddress): DatagramSocket {
        val server = trackSocket(DatagramSocket(0, address))
        Thread({
            val buffer = ByteArray(1500)
            while (!server.isClosed) {
                try {
                    val packet = DatagramPacket(buffer, buffer.size)
                    server.receive(packet)
                    server.send(DatagramPacket(packet.data, packet.length, packet.address, packet.port))
                } catch (e: Exception) {
                    break
                }
            }
        }, "packetflow-echo").apply { isDaemon = true; start() }
        return server
    }

    private fun loopbackPacket(serverPort: Int, sourcePort: Int, payload: ByteArray): ByteArray {
        val loopback = InetAddress.getLoopbackAddress()
        return PacketCodec.buildUdpPacket(loopback, loopback, sourcePort, serverPort, payload)
    }

    @Test
    fun ipv4LoopbackEcho() {
        val server = startEcho(InetAddress.getLoopbackAddress())
        val forwarder = track(UdpForwarder())
        val queue = LinkedBlockingQueue<ByteArray>()
        val payload = byteArrayOf(1, 2, 3, 4)
        val result = forwarder.handlePacket(loopbackPacket(server.localPort, 40001, payload)) { queue.offer(it) }
        assertTrue(result is EngineResult.Forwarded)
        val returned = queue.poll(5, TimeUnit.SECONDS)
        assertTrue(returned != null)
        val parsed = PacketCodec.parse(returned!!)
        assertTrue(parsed.payload.contentEquals(payload))
        assertTrue(parsed.sourcePort == server.localPort)
        assertTrue(parsed.destinationPort == 40001)
        assertTrue(forwarder.snapshot().returned >= 1)
    }

    @Test
    fun ipv6LoopbackEcho() {
        val v6 = InetAddress.getByAddress(byteArrayOf(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1))
        val server = try {
            startEcho(v6)
        } catch (e: Exception) {
            Assume.assumeTrue(false)
            return
        }
        val forwarder = track(UdpForwarder())
        val queue = LinkedBlockingQueue<ByteArray>()
        val payload = byteArrayOf(5, 6, 7, 8)
        val packet = PacketCodec.buildUdpPacket(v6, v6, 40002, server.localPort, payload)
        val result = forwarder.handlePacket(packet) { queue.offer(it) }
        assertTrue(result is EngineResult.Forwarded)
        val returned = queue.poll(5, TimeUnit.SECONDS)
        assertTrue(returned != null)
        val parsed = PacketCodec.parse(returned!!)
        assertTrue(parsed.payload.contentEquals(payload))
        assertTrue(parsed.sourcePort == server.localPort)
        assertTrue(parsed.destinationPort == 40002)
    }

    @Test
    fun tcpPacketUnsupported() {
        val loopback = InetAddress.getLoopbackAddress()
        val forwarder = track(UdpForwarder())
        val queue = LinkedBlockingQueue<ByteArray>()
        val packet = PacketCodec.buildTcpPacket(loopback, loopback, 40001, 40002, 0, 0, 2, 1024)
        val result = forwarder.handlePacket(packet) { queue.offer(it) }
        assertTrue(result is EngineResult.Unsupported)
        assertNull(queue.poll(100, TimeUnit.MILLISECONDS))
    }

    @Test
    fun oversizedPacketRejected() {
        val forwarder = track(UdpForwarder())
        val queue = LinkedBlockingQueue<ByteArray>()
        val result = forwarder.handlePacket(ByteArray(1501)) { queue.offer(it) }
        assertTrue(result is EngineResult.Failed)
        assertNull(queue.poll(100, TimeUnit.MILLISECONDS))
    }

    @Test
    fun protectFailureBlocksFlow() {
        val server = startEcho(InetAddress.getLoopbackAddress())
        val forwarder = track(UdpForwarder(protector = { false }))
        val queue = LinkedBlockingQueue<ByteArray>()
        val result = forwarder.handlePacket(loopbackPacket(server.localPort, 40001, byteArrayOf(1))) { queue.offer(it) }
        assertTrue(result is EngineResult.Failed)
        assertTrue(forwarder.snapshot().protectFailed >= 1)
        assertTrue(forwarder.flowCount() == 0)
    }

    @Test
    fun flowTableFullRejectsSecondFlow() {
        val server1 = startEcho(InetAddress.getLoopbackAddress())
        val server2 = startEcho(InetAddress.getLoopbackAddress())
        val forwarder = track(UdpForwarder(maxFlows = 1))
        val queue = LinkedBlockingQueue<ByteArray>()
        val first = forwarder.handlePacket(loopbackPacket(server1.localPort, 40001, byteArrayOf(1))) { queue.offer(it) }
        assertTrue(first is EngineResult.Forwarded)
        val second = forwarder.handlePacket(loopbackPacket(server2.localPort, 40003, byteArrayOf(2))) { queue.offer(it) }
        assertTrue(second is EngineResult.Failed)
        assertTrue(forwarder.flowCount() == 1)
        assertTrue(forwarder.snapshot().rejected >= 1)
    }

    @Test
    fun expiryAndClose() {
        val server = startEcho(InetAddress.getLoopbackAddress())
        val forwarder = track(UdpForwarder(flowTimeoutMillis = 200))
        val queue = LinkedBlockingQueue<ByteArray>()
        val packet = loopbackPacket(server.localPort, 40001, byteArrayOf(1, 2))
        val result = forwarder.handlePacket(packet) { queue.offer(it) }
        assertTrue(result is EngineResult.Forwarded)
        assertTrue(forwarder.flowCount() == 1)
        Thread.sleep(800)
        assertTrue(forwarder.flowCount() == 0)
        assertTrue(forwarder.snapshot().expired >= 1)
        forwarder.close()
        assertTrue(forwarder.isClosed())
        val afterClose = forwarder.handlePacket(packet) { queue.offer(it) }
        assertTrue(afterClose is EngineResult.Failed)
    }

    @Test
    fun spoofedSourceProducesNoReturn() {
        val loopback = InetAddress.getLoopbackAddress()
        val server = trackSocket(DatagramSocket(0, loopback))
        val spoof = trackSocket(DatagramSocket(0, loopback))
        Thread({
            try {
                val buffer = ByteArray(1500)
                val packet = DatagramPacket(buffer, buffer.size)
                server.receive(packet)
                spoof.send(DatagramPacket(byteArrayOf(9, 9, 9), 3, packet.address, packet.port))
                Thread.sleep(500)
                server.send(DatagramPacket(packet.data, packet.length, packet.address, packet.port))
            } catch (e: Exception) {
            }
        }, "packetflow-spoof").apply { isDaemon = true; start() }
        val forwarder = track(UdpForwarder())
        val queue = LinkedBlockingQueue<ByteArray>()
        val payload = byteArrayOf(1, 2, 3, 4)
        val result = forwarder.handlePacket(loopbackPacket(server.localPort, 40001, payload)) { queue.offer(it) }
        assertTrue(result is EngineResult.Forwarded)
        assertNull(queue.poll(300, TimeUnit.MILLISECONDS))
        val returned = queue.poll(5, TimeUnit.SECONDS)
        assertTrue(returned != null)
        assertTrue(PacketCodec.parse(returned!!).payload.contentEquals(payload))
    }
}
