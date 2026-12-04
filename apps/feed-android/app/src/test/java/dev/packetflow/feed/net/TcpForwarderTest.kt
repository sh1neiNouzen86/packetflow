package dev.packetflow.feed.net

import dev.packetflow.feed.vpn.EngineResult
import java.io.OutputStream
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketAddress
import java.util.Collections
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume
import org.junit.Test

class TcpForwarderTest {
    private val forwarders = mutableListOf<TcpForwarder>()
    private val servers = mutableListOf<ServerSocket>()
    private val sockets = Collections.synchronizedList(mutableListOf<Socket>())

    @After
    fun tearDown() {
        forwarders.forEach { try { it.close() } catch (e: Exception) { } }
        servers.forEach { try { it.close() } catch (e: Exception) { } }
        sockets.forEach { try { it.close() } catch (e: Exception) { } }
    }

    private fun track(forwarder: TcpForwarder): TcpForwarder {
        forwarders.add(forwarder)
        return forwarder
    }

    private fun startEcho(address: InetAddress): ServerSocket {
        val server = ServerSocket(0, 50, address)
        servers.add(server)
        Thread({
            while (!server.isClosed) {
                val socket = try { server.accept() } catch (e: Exception) { break }
                sockets.add(socket)
                Thread({
                    val input = socket.getInputStream()
                    val output = socket.getOutputStream()
                    val buffer = ByteArray(1400)
                    while (!socket.isClosed) {
                        val n = try { input.read(buffer) } catch (e: Exception) { break }
                        if (n < 0) break
                        if (n == 0) continue
                        try { output.write(buffer, 0, n); output.flush() } catch (e: Exception) { break }
                    }
                    try { socket.close() } catch (e: Exception) { }
                }).apply { isDaemon = true; start() }
            }
        }).apply { isDaemon = true; start() }
        return server
    }

    private fun tcpPacket(source: InetAddress, destination: InetAddress, sourcePort: Int, destinationPort: Int, seq: Long, ack: Long, flags: Int, payload: ByteArray = byteArrayOf()): ByteArray {
        return PacketCodec.buildTcpPacket(source, destination, sourcePort, destinationPort, seq, ack, flags, 32768, payload)
    }

    private fun v6(): InetAddress {
        return InetAddress.getByAddress(byteArrayOf(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1))
    }

    private fun pollParsed(queue: LinkedBlockingQueue<ByteArray>): IpPacket? {
        val raw = queue.poll(5, TimeUnit.SECONDS) ?: return null
        return PacketCodec.parse(raw)
    }

    private fun establish(forwarder: TcpForwarder, queue: LinkedBlockingQueue<ByteArray>, address: InetAddress, serverPort: Int, clientPort: Int, clientSeq: Long): Long {
        val syn = tcpPacket(address, address, clientPort, serverPort, clientSeq, 0, PacketCodec.TCP_FLAG_SYN)
        val result = forwarder.handlePacket(syn) { queue.offer(it) }
        assertTrue(result is EngineResult.Forwarded)
        val synAck = pollParsed(queue)
        assertTrue(synAck != null)
        assertTrue((synAck!!.tcpFlags ?: 0) and PacketCodec.TCP_FLAG_SYN != 0)
        assertTrue((synAck.tcpFlags ?: 0) and PacketCodec.TCP_FLAG_ACK != 0)
        assertTrue(synAck.tcpAcknowledgment == clientSeq + 1)
        assertTrue(synAck.sourcePort == serverPort)
        assertTrue(synAck.destinationPort == clientPort)
        val isn = synAck.tcpSequence ?: -1
        assertTrue(isn >= 0)
        val ack = tcpPacket(address, address, clientPort, serverPort, clientSeq + 1, isn + 1, PacketCodec.TCP_FLAG_ACK)
        val ackResult = forwarder.handlePacket(ack) { queue.offer(it) }
        assertTrue(ackResult is EngineResult.Forwarded)
        assertTrue(forwarder.flowCount() >= 1)
        return isn
    }

    private fun sendData(forwarder: TcpForwarder, queue: LinkedBlockingQueue<ByteArray>, address: InetAddress, serverPort: Int, clientPort: Int, seq: Long, ack: Long, payload: ByteArray): EngineResult {
        val flags = PacketCodec.TCP_FLAG_PSH or PacketCodec.TCP_FLAG_ACK
        return forwarder.handlePacket(tcpPacket(address, address, clientPort, serverPort, seq, ack, flags, payload)) { queue.offer(it) }
    }

    @Test
    fun ipv4LoopbackEcho() {
        val loopback = InetAddress.getLoopbackAddress()
        val server = startEcho(loopback)
        val forwarder = track(TcpForwarder())
        val queue = LinkedBlockingQueue<ByteArray>()
        val clientSeq = 1000L
        val isn = establish(forwarder, queue, loopback, server.localPort, 40001, clientSeq)
        val payload = byteArrayOf(1, 2, 3, 4)
        val result = sendData(forwarder, queue, loopback, server.localPort, 40001, clientSeq + 1, isn + 1, payload)
        assertTrue(result is EngineResult.Forwarded)
        val ackPacket = pollParsed(queue)
        assertTrue(ackPacket != null)
        assertTrue((ackPacket!!.tcpFlags ?: 0) and PacketCodec.TCP_FLAG_ACK != 0)
        assertTrue(ackPacket.payload.isEmpty())
        assertTrue(ackPacket.tcpAcknowledgment == clientSeq + 1 + payload.size)
        assertTrue(ackPacket.tcpSequence == isn + 1)
        val echoed = pollParsed(queue)
        assertTrue(echoed != null)
        assertTrue(echoed!!.payload.contentEquals(payload))
        assertTrue((echoed.tcpFlags ?: 0) and PacketCodec.TCP_FLAG_PSH != 0)
        assertTrue(echoed.sourcePort == server.localPort)
        assertTrue(echoed.destinationPort == 40001)
        assertTrue(forwarder.snapshot().returned >= 2)
    }

    @Test
    fun ipv6LoopbackEcho() {
        val address = v6()
        val server = try { startEcho(address) } catch (e: Exception) { Assume.assumeTrue(false); return }
        val forwarder = track(TcpForwarder())
        val queue = LinkedBlockingQueue<ByteArray>()
        val clientSeq = 2000L
        val isn = establish(forwarder, queue, address, server.localPort, 40002, clientSeq)
        val payload = byteArrayOf(5, 6, 7, 8)
        val result = sendData(forwarder, queue, address, server.localPort, 40002, clientSeq + 1, isn + 1, payload)
        assertTrue(result is EngineResult.Forwarded)
        val ackPacket = pollParsed(queue)
        assertTrue(ackPacket != null)
        assertTrue(ackPacket!!.payload.isEmpty())
        val echoed = pollParsed(queue)
        assertTrue(echoed != null)
        assertTrue(echoed!!.payload.contentEquals(payload))
        assertTrue(echoed.sourcePort == server.localPort)
        assertTrue(echoed.destinationPort == 40002)
    }

    @Test
    fun retransmittedSynReemitsSynAck() {
        val loopback = InetAddress.getLoopbackAddress()
        val server = startEcho(loopback)
        val forwarder = track(TcpForwarder())
        val queue = LinkedBlockingQueue<ByteArray>()
        val syn = tcpPacket(loopback, loopback, 40001, server.localPort, 1000, 0, PacketCodec.TCP_FLAG_SYN)
        assertTrue(forwarder.handlePacket(syn) { queue.offer(it) } is EngineResult.Forwarded)
        val first = pollParsed(queue)
        assertTrue(first != null)
        assertTrue(forwarder.handlePacket(syn) { queue.offer(it) } is EngineResult.Forwarded)
        val second = pollParsed(queue)
        assertTrue(second != null)
        assertTrue(second!!.tcpSequence == first!!.tcpSequence)
        assertTrue(second.tcpAcknowledgment == 1001L)
        assertTrue(forwarder.flowCount() == 1)
    }

    @Test
    fun invalidHandshakeAckClosesFlow() {
        val loopback = InetAddress.getLoopbackAddress()
        val server = startEcho(loopback)
        val forwarder = track(TcpForwarder())
        val queue = LinkedBlockingQueue<ByteArray>()
        val syn = tcpPacket(loopback, loopback, 40001, server.localPort, 1000, 0, PacketCodec.TCP_FLAG_SYN)
        assertTrue(forwarder.handlePacket(syn) { queue.offer(it) } is EngineResult.Forwarded)
        val synAck = pollParsed(queue)
        assertTrue(synAck != null)
        val isn = synAck!!.tcpSequence ?: -1
        val badAck = tcpPacket(loopback, loopback, 40001, server.localPort, 1001, isn + 99, PacketCodec.TCP_FLAG_ACK)
        val result = forwarder.handlePacket(badAck) { queue.offer(it) }
        assertTrue(result is EngineResult.Failed)
        assertTrue(forwarder.snapshot().invalidAck >= 1)
        assertTrue(forwarder.snapshot().rstSent >= 1)
        assertTrue(forwarder.flowCount() == 0)
    }

    @Test
    fun nonSynFirstPacketGetsRst() {
        val loopback = InetAddress.getLoopbackAddress()
        val forwarder = track(TcpForwarder())
        val queue = LinkedBlockingQueue<ByteArray>()
        val ackOnly = tcpPacket(loopback, loopback, 40001, 80, 5000, 0, PacketCodec.TCP_FLAG_ACK)
        val result = forwarder.handlePacket(ackOnly) { queue.offer(it) }
        assertTrue(result is EngineResult.Forwarded)
        val rst = pollParsed(queue)
        assertTrue(rst != null)
        assertTrue((rst!!.tcpFlags ?: 0) and PacketCodec.TCP_FLAG_RST != 0)
        assertTrue(forwarder.snapshot().rstSent >= 1)
        assertTrue(forwarder.flowCount() == 0)
    }

    @Test
    fun stalledConnectDoesNotStallOtherFlow() {
        val loopback = InetAddress.getLoopbackAddress()
        val server = startEcho(loopback)
        val stallLatch = CountDownLatch(1)
        val stalledPort = 59999
        val factory = TcpSocketFactory {
            object : Socket() {
                override fun connect(endpoint: SocketAddress?, timeout: Int) {
                    val addr = endpoint as InetSocketAddress
                    if (addr.port == stalledPort) stallLatch.await(10, TimeUnit.SECONDS) else super.connect(endpoint, timeout)
                }
            }
        }
        val forwarder = track(TcpForwarder(socketFactory = factory))
        val queue = LinkedBlockingQueue<ByteArray>()
        try {
            val synStart = System.nanoTime()
            val syn = tcpPacket(loopback, loopback, 40001, stalledPort, 1000, 0, PacketCodec.TCP_FLAG_SYN)
            assertTrue(forwarder.handlePacket(syn) { queue.offer(it) } is EngineResult.Forwarded)
            assertTrue((System.nanoTime() - synStart) / 1000000 < 2000)
            assertTrue(forwarder.snapshot().pendingConnects >= 1)
            assertTrue(forwarder.flowCount() == 1)
            val isn = establish(forwarder, queue, loopback, server.localPort, 40002, 2000)
            val payload = byteArrayOf(9, 8, 7, 6)
            assertTrue(sendData(forwarder, queue, loopback, server.localPort, 40002, 2001, isn + 1, payload) is EngineResult.Forwarded)
            pollParsed(queue)
            val echoed = pollParsed(queue)
            assertTrue(echoed != null)
            assertTrue(echoed!!.payload.contentEquals(payload))
        } finally {
            stallLatch.countDown()
        }
    }

    @Test
    fun stalledSendDoesNotStallOtherFlow() {
        val loopback = InetAddress.getLoopbackAddress()
        val stalledServer = startEcho(loopback)
        val echoServer = startEcho(loopback)
        val writeLatch = CountDownLatch(1)
        val stalledPort = stalledServer.localPort
        val factory = TcpSocketFactory {
            object : Socket() {
                @Volatile var stalled = false
                override fun connect(endpoint: SocketAddress?, timeout: Int) {
                    val addr = endpoint as InetSocketAddress
                    if (addr.port == stalledPort) stalled = true
                    super.connect(endpoint, timeout)
                }
                override fun getOutputStream(): OutputStream {
                    val real = super.getOutputStream()
                    if (!stalled) return real
                    return object : OutputStream() {
                        override fun write(b: Int) { writeLatch.await(10, TimeUnit.SECONDS); real.write(b) }
                        override fun write(b: ByteArray, off: Int, len: Int) { writeLatch.await(10, TimeUnit.SECONDS); real.write(b, off, len) }
                        override fun flush() { real.flush() }
                    }
                }
            }
        }
        val forwarder = track(TcpForwarder(socketFactory = factory))
        val queue = LinkedBlockingQueue<ByteArray>()
        try {
            val isn1 = establish(forwarder, queue, loopback, stalledPort, 40001, 1000)
            val sendStart = System.nanoTime()
            val payload1 = byteArrayOf(1, 2, 3, 4)
            assertTrue(sendData(forwarder, queue, loopback, stalledPort, 40001, 1001, isn1 + 1, payload1) is EngineResult.Forwarded)
            assertTrue((System.nanoTime() - sendStart) / 1000000 < 2000)
            val ack1 = pollParsed(queue)
            assertTrue(ack1 != null)
            assertTrue(ack1!!.tcpAcknowledgment == 1001L + payload1.size)
            val isn2 = establish(forwarder, queue, loopback, echoServer.localPort, 40002, 2000)
            val payload2 = byteArrayOf(5, 6, 7, 8)
            assertTrue(sendData(forwarder, queue, loopback, echoServer.localPort, 40002, 2001, isn2 + 1, payload2) is EngineResult.Forwarded)
            pollParsed(queue)
            val echoed = pollParsed(queue)
            assertTrue(echoed != null)
            assertTrue(echoed!!.payload.contentEquals(payload2))
        } finally {
            writeLatch.countDown()
        }
    }
}
