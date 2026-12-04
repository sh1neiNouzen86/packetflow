import Foundation
import Network

public struct OutboundConnectionRequest: Equatable {
    public let host: String
    public let port: UInt16

    public init(host: String, port: UInt16) {
        self.host = host
        self.port = port
    }
}

public struct NetworkOutboundAdapter {
    public static func parameters() -> NWParameters {
        let parameters = NWParameters.tcp
        parameters.preferNoProxies = true
        return parameters
    }

    public static func endpoint(for request: OutboundConnectionRequest) -> NWEndpoint? {
        guard request.port != 0, let port = NWEndpoint.Port(rawValue: request.port) else {
            return nil
        }
        return NWEndpoint.hostPort(host: NWEndpoint.Host(request.host), port: port)
    }

    public static func connect(_ request: OutboundConnectionRequest, engine: EngineAvailability) -> Result<NWConnection, FeedFailure> {
        switch engine {
        case .available:
            guard let endpoint = endpoint(for: request) else {
                return .failure(.outboundRefused)
            }
            return .success(NWConnection(to: endpoint, using: parameters()))
        case .missing:
            return .failure(.engineMissing)
        }
    }
}
