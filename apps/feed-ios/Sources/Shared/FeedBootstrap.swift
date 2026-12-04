import Foundation

public enum BootstrapState: Equatable {
    case ready
    case blocked(reason: String)
}

public struct FeedBootstrap {
    public static func state(appGroupContainerURL: URL?, engine: EngineAvailability) -> BootstrapState {
        if appGroupContainerURL == nil {
            return .blocked(reason: FeedFailure.appGroupUnavailable.message)
        }
        switch engine {
        case .available:
            return .ready
        case .missing(let reason):
            return .blocked(reason: reason)
        }
    }

    public static func currentState() -> BootstrapState {
        return state(appGroupContainerURL: AppGroup.containerURL(), engine: ForwardingEngineGate.availability())
    }
}
