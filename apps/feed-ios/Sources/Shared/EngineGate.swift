import Foundation

public enum EngineAvailability: Equatable {
    case available
    case missing(reason: String)
}

public struct ForwardingEngineGate {
    public static func availability() -> EngineAvailability {
        return .missing(reason: forwardingEngineMissingReason)
    }

    public static func requireAvailable() throws {
        switch availability() {
        case .available:
            return
        case .missing:
            throw FeedFailure.engineMissing
        }
    }
}

public struct AppGroup {
    public static let identifier = "group.com.packetflow.feed"

    public static func containerURL(fileManager: FileManager = .default) -> URL? {
        return fileManager.containerURL(forSecurityApplicationGroupIdentifier: identifier)
    }

    public static func isAvailable(fileManager: FileManager = .default) -> Bool {
        return containerURL(fileManager: fileManager) != nil
    }
}
