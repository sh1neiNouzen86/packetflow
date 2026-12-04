import Foundation

public let packetFlowErrorDomain = "com.packetflow.feed.error"

public let forwardingEngineMissingReason = "Rust forwarding engine is not integrated yet. Tunnel start is refused until the real engine is linked and the M2 physical-device gate passes."

public enum FeedErrorCode: Int {
    case engineMissing = 1001
    case appGroupUnavailable = 1002
    case tunnelRefused = 1003
    case outboundRefused = 1004
    case packetFlowUnavailable = 1005
}

public enum FeedFailure: Error, Equatable {
    case engineMissing
    case appGroupUnavailable
    case tunnelRefused
    case outboundRefused
    case packetFlowUnavailable

    public var code: Int {
        switch self {
        case .engineMissing:
            return FeedErrorCode.engineMissing.rawValue
        case .appGroupUnavailable:
            return FeedErrorCode.appGroupUnavailable.rawValue
        case .tunnelRefused:
            return FeedErrorCode.tunnelRefused.rawValue
        case .outboundRefused:
            return FeedErrorCode.outboundRefused.rawValue
        case .packetFlowUnavailable:
            return FeedErrorCode.packetFlowUnavailable.rawValue
        }
    }

    public var message: String {
        switch self {
        case .engineMissing:
            return forwardingEngineMissingReason
        case .appGroupUnavailable:
            return "App Group container is unavailable. Check the App Group identifier and entitlements."
        case .tunnelRefused:
            return "Tunnel start was refused. No tunnel network settings were installed."
        case .outboundRefused:
            return "Outbound connection was refused. No outbound connection was opened."
        case .packetFlowUnavailable:
            return "packetFlow is unavailable until the forwarding engine is integrated."
        }
    }

    public var nsError: NSError {
        return NSError(domain: packetFlowErrorDomain, code: code, userInfo: [NSLocalizedDescriptionKey: message])
    }
}
