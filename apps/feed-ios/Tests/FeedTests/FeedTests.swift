import XCTest
import Foundation
import Network
import NetworkExtension

final class EngineGateTests: XCTestCase {
    func testAvailabilityIsMissingWithReason() {
        let availability = ForwardingEngineGate.availability()
        guard case .missing(let reason) = availability else {
            return XCTFail("Engine gate must report missing until the Rust engine is integrated.")
        }
        XCTAssertTrue(reason.contains("Rust forwarding engine"))
    }

    func testRequireAvailableThrowsEngineMissing() {
        XCTAssertThrowsError(try ForwardingEngineGate.requireAvailable()) { error in
            XCTAssertEqual(error as? FeedFailure, .engineMissing)
        }
    }

    func testFeedFailureCodesAndNSError() {
        XCTAssertEqual(FeedFailure.engineMissing.code, 1001)
        XCTAssertEqual(FeedFailure.appGroupUnavailable.code, 1002)
        XCTAssertEqual(FeedFailure.tunnelRefused.code, 1003)
        XCTAssertEqual(FeedFailure.outboundRefused.code, 1004)
        XCTAssertEqual(FeedFailure.packetFlowUnavailable.code, 1005)
        let nsError = FeedFailure.engineMissing.nsError
        XCTAssertEqual(nsError.domain, "com.packetflow.feed.error")
        XCTAssertEqual(nsError.code, 1001)
        XCTAssertFalse(nsError.localizedDescription.isEmpty)
    }

    func testAppGroupIdentifierIsPlaceholder() {
        XCTAssertEqual(AppGroup.identifier, "group.com.packetflow.feed")
    }
}

final class BootstrapTests: XCTestCase {
    func testBlockedWhenAppGroupContainerIsMissing() {
        let state = FeedBootstrap.state(appGroupContainerURL: nil, engine: .available)
        guard case .blocked(let reason) = state else {
            return XCTFail("Bootstrap must block when the App Group container is missing.")
        }
        XCTAssertFalse(reason.isEmpty)
    }

    func testBlockedWhenEngineIsMissing() {
        let container = URL(fileURLWithPath: "/tmp")
        let state = FeedBootstrap.state(appGroupContainerURL: container, engine: .missing(reason: "test engine missing"))
        XCTAssertEqual(state, .blocked(reason: "test engine missing"))
    }

    func testReadyOnlyWithContainerAndEngine() {
        let container = URL(fileURLWithPath: "/tmp")
        XCTAssertEqual(FeedBootstrap.state(appGroupContainerURL: container, engine: .available), .ready)
    }

    func testCurrentStateIsBlockedUntilEngineIntegration() {
        guard case .blocked = FeedBootstrap.currentState() else {
            return XCTFail("Current bootstrap state must be blocked until the engine is integrated.")
        }
    }
}

final class NetworkOutboundAdapterTests: XCTestCase {
    func testParametersPreferNoProxies() {
        XCTAssertTrue(NetworkOutboundAdapter.parameters().preferNoProxies)
    }

    func testEndpointRejectsPortZero() {
        XCTAssertNil(NetworkOutboundAdapter.endpoint(for: OutboundConnectionRequest(host: "example.com", port: 0)))
    }

    func testEndpointBuildsHostPort() {
        let endpoint = NetworkOutboundAdapter.endpoint(for: OutboundConnectionRequest(host: "example.com", port: 443))
        XCTAssertNotNil(endpoint)
    }

    func testConnectRefusesWhileEngineMissing() {
        let result = NetworkOutboundAdapter.connect(OutboundConnectionRequest(host: "example.com", port: 443), engine: .missing(reason: "test"))
        guard case .failure(let failure) = result else {
            return XCTFail("Outbound connect must fail while the engine is missing.")
        }
        XCTAssertEqual(failure, .engineMissing)
    }

    func testConnectWithEngineAvailableDoesNotStartConnection() {
        let result = NetworkOutboundAdapter.connect(OutboundConnectionRequest(host: "example.com", port: 443), engine: .available)
        guard case .success(let connection) = result else {
            return XCTFail("Connect with an available engine must build a connection.")
        }
        guard case .setup = connection.state else {
            return XCTFail("A built connection must not be started by connect.")
        }
    }

    func testConnectWithEngineAvailableRefusesPortZero() {
        let result = NetworkOutboundAdapter.connect(OutboundConnectionRequest(host: "example.com", port: 0), engine: .available)
        guard case .failure(let failure) = result else {
            return XCTFail("Port zero must be refused.")
        }
        XCTAssertEqual(failure, .outboundRefused)
    }
}

final class PacketTunnelProviderTests: XCTestCase {
    func testStartTunnelFailsClosedWithEngineMissingError() {
        let provider = PacketTunnelProvider()
        let done = expectation(description: "startTunnel completes with error")
        var receivedError: NSError?
        provider.startTunnel(options: nil) { error in
            receivedError = error as NSError?
            done.fulfill()
        }
        wait(for: [done], timeout: 5)
        guard let nsError = receivedError else {
            return XCTFail("startTunnel must call its completion handler with an error.")
        }
        XCTAssertEqual(nsError.domain, "com.packetflow.feed.error")
        XCTAssertEqual(nsError.code, 1001)
        XCTAssertTrue(nsError.localizedDescription.contains("Rust forwarding engine"))
    }

    func testStopTunnelCompletes() {
        let provider = PacketTunnelProvider()
        let done = expectation(description: "stopTunnel completes")
        provider.stopTunnel(with: .userInitiated) {
            done.fulfill()
        }
        wait(for: [done], timeout: 5)
    }
}
