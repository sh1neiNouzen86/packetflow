package dev.packetflow.feed.vpn

import java.net.Inet4Address
import java.net.Inet6Address
import java.net.InetAddress

/**
 * Tunnel configuration for [PacketFlowVpnService]. Pure Kotlin, no Android
 * dependency, so it is unit-testable on the JVM.
 *
 * Defaults route all traffic through the tunnel (0.0.0.0/0 and ::/0).
 * The IPv6 route is applied best-effort: if the device has no IPv6 the
 * service keeps the IPv4 tunnel and records partial support instead of
 * failing the whole tunnel (see PacketFlowVpnService.appliedConfig).
 */
data class TunnelConfig(
    val ipv4Address: String = "10.19.0.2",
    val ipv4PrefixLength: Int = 32,
    val ipv6Address: String = "fd00:19::2",
    val ipv6PrefixLength: Int = 128,
    val mtu: Int = 1500,
    val dnsServers: List<String> = listOf("1.1.1.1", "2606:4700:4700::1111"),
    val ipv4Routes: List<String> = listOf("0.0.0.0/0"),
    val ipv6Routes: List<String> = listOf("::/0"),
    val sessionName: String = "PacketFlow",
) {
    companion object {
        const val MAX_PACKET_SIZE = 32767
        const val DEFAULT_QUEUE_CAPACITY = 256
        val DEFAULT = TunnelConfig()
    }

    fun validate(): TunnelConfig {
        require(mtu in 1280..9000) { "mtu must be 1280..9000, was $mtu" }
        require(ipv4PrefixLength in 0..32) { "ipv4 prefix must be 0..32" }
        require(ipv6PrefixLength in 0..128) { "ipv6 prefix must be 0..128" }
        require(sessionName.isNotBlank()) { "sessionName must not be blank" }
        ipv4InetAddress()
        ipv6InetAddress()
        dnsServers.forEach { parseAddress(it) }
        parseRoutes(ipv4Routes, false)
        parseRoutes(ipv6Routes, true)
        return this
    }

    fun ipv4InetAddress(): Inet4Address {
        val address = parseAddress(ipv4Address)
        require(address is Inet4Address) { "ipv4Address must be IPv4, was $ipv4Address" }
        return address
    }

    fun ipv6InetAddress(): Inet6Address {
        val address = parseAddress(ipv6Address)
        require(address is Inet6Address) { "ipv6Address must be IPv6, was $ipv6Address" }
        return address
    }

    fun dnsInetAddresses(): List<InetAddress> = dnsServers.map { parseAddress(it) }

    fun parsedIpv4Routes(): List<Pair<InetAddress, Int>> = parseRoutes(ipv4Routes, false)

    fun parsedIpv6Routes(): List<Pair<InetAddress, Int>> = parseRoutes(ipv6Routes, true)

    private fun parseAddress(value: String): InetAddress {
        return try {
            InetAddress.getByName(value)
        } catch (e: Exception) {
            throw IllegalArgumentException("invalid IP address: $value", e)
        }
    }

    private fun parseRoutes(routes: List<String>, ipv6: Boolean): List<Pair<InetAddress, Int>> {
        return routes.map { route ->
            val parts = route.split("/")
            require(parts.size == 2) { "route must be address/prefix, was $route" }
            val address = parseAddress(parts[0])
            if (ipv6) {
                require(address is Inet6Address) { "ipv6 route must be IPv6, was $route" }
            } else {
                require(address is Inet4Address) { "ipv4 route must be IPv4, was $route" }
            }
            val prefix = parts[1].toIntOrNull()
                ?: throw IllegalArgumentException("route prefix must be a number, was $route")
            val max = if (ipv6) 128 else 32
            require(prefix in 0..max) { "route prefix must be 0..$max, was $route" }
            address to prefix
        }
    }
}
