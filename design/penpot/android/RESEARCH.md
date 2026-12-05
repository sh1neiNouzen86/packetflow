# PacketFlow Android — Research

Method: curl -sL against developer.android.com only, 2026-12-05. Pages saved under .scratch-research/ during drafting and deleted at the end. Each section gives a confirmed fact, its URL, and a design implication for PacketFlow screens. Where a fetch did not confirm a detail, it says NOT CONFIRMED instead of guessing.

## 1. VpnService.prepare — consent dialog

Fact: VpnService.prepare(Context) returns null if the VPN app is already prepared or the user has previously consented. Otherwise it returns an Intent to a system activity; the app should launch it with startActivityForResult. The activity may pop up a dialog to require user action, and the result comes back via onActivityResult. RESULT_OK means the app becomes prepared and is granted permission to establish a VPN.

Source: https://developer.android.com/reference/android/net/VpnService

Design implication: show a pre-consent screen explaining that Android will ask in a system dialog, with one clear action to start it. Do not draw a fake system dialog, and do not promise capture starts without that user step. Show a distinct state for consent denied or not yet given.

## 2. One active VPN, always-on VPN, lockdown

Fact: There is only one active VPN service per user or profile. Starting a new service automatically stops an active service. VpnService has isAlwaysOn() and isLockdownEnabled(), and SERVICE_META_DATA_SUPPORTS_ALWAYS_ON marks support for always-on mode. Always-on VPN can also block connections that do not use the VPN. On Android 8.0 or higher, when an always-on VPN disconnects or cannot connect, the system shows a non-dismissible notification; tapping it shows a dialog, and it disappears when the VPN reconnects or always-on is turned off.

Source: https://developer.android.com/develop/connectivity/vpn
Source: https://developer.android.com/reference/android/net/VpnService

Design implication: screens must say only one VPN can run at a time, and starting PacketFlow stops the other VPN. Offer always-on as a system setting the user configures, not as an in-app toggle that guarantees it. If lockdown is on, say plainly that traffic without the VPN is blocked, and show the disconnected state as a non-dismissible system notification, not as an in-app banner the user can swipe away.

## 3. Foreground service types — Android 14 and higher

Fact: Foreground service types are required for apps targeting Android 14. Each type is declared in the manifest under android:foregroundServiceType, with a matching FOREGROUND_SERVICE_* permission and a constant passed to startForeground(). If an app targets Android 14 or higher, it must also declare its foreground service types in the Play Console app content page. The fetched service-types page lists no dedicated VPN foreground service type. It lists specialUse for valid cases not covered by other types, and systemExempted as reserved for system apps and specific integrations, with VPN apps configured in Settings as one eligibility criterion for that type; declaring systemExempted without meeting a criterion throws ForegroundServiceTypeNotAllowedException.

Source: https://developer.android.com/develop/background-work/services/fgs/service-types
Source: https://developer.android.com/about/versions/14/behavior-changes-14

Design implication: do not label a screen with a VPN foreground-service type, and do not claim a specific type was chosen. Show capture as a foreground service with its required persistent notification, and keep the notification visible while capture runs. NOT CONFIRMED from the fetched pages: which foreground service type PacketFlow should declare; that is an implementation decision, not a screen fact.

## 4. POST_NOTIFICATIONS — Android 13 and higher

Fact: Android 13 (API level 33) and higher supports a runtime permission for sending non-exempt notifications, including foreground-service notifications: POST_NOTIFICATIONS. Apps do not need to request POST_NOTIFICATIONS in order to launch a foreground service, but they must include a notification when they start a foreground service, just as on previous versions.

Source: https://developer.android.com/develop/ui/views/notifications/notification-permission

Design implication: the capture notification can appear when the foreground service starts without a separate permission grant, but other PacketFlow notifications need the runtime permission. Ask for notification permission in context, explain what it controls, and do not show alert-style screens as if they will always be delivered when permission is denied.

## 5. ConnectivityManager.getConnectionOwnerUid — app attribution

Fact: getConnectionOwnerUid(int protocol, InetSocketAddress local, InetSocketAddress remote) returns the UID of the owner of a network connection. Only IPPROTO_TCP and IPPROTO_UDP are supported; other protocols throw IllegalArgumentException. It returns the UID if the connection is found and the app has permission to observe it, for example if it is associated with the calling VPN app's VpnService tunnel, or Process.INVALID_UID if not found. It throws SecurityException if the caller is not the active VpnService for the current user.

Source: https://developer.android.com/reference/android/net/ConnectivityManager

Design implication: label attribution as Reported by Android, never as proven, and keep user labels as Labelled by you. Show Unknown app when the UID is not found or not observable. Do not show attribution for non-TCP/UDP traffic, and do not invent an app for a connection the VPN app cannot observe. API level for this method: NOT CONFIRMED in the fetched page text; do not print an API level on screens.

## 6. Storage Access Framework — ACTION_CREATE_DOCUMENT export

Fact: ACTION_CREATE_DOCUMENT is an activity action that lets the user create a new document. When invoked, the system displays the various DocumentsProvider instances installed on the device, letting the user navigate through them. The returned document may be newly created or an existing document with the requested MIME type, represented as a content:// URI backed by a DocumentsProvider. Callers must indicate the concrete MIME type with setType(String); it cannot be changed after the document is created.

Source: https://developer.android.com/reference/android/content/Intent
Source: https://developer.android.com/guide/topics/providers/document-provider

Design implication: export uses the system Save to picker, not a custom file browser or a fixed path. Screens should say the user chooses where the file goes, show the chosen name and MIME type before saving, and never promise a file location the picker did not return. Do not claim export writes directly to Downloads or to app storage.

## 7. Edge-to-edge enforcement — Android 15 and higher

Fact: Edge-to-edge is enforced by default on devices running Android 15 if the app targets Android 15 (API level 35). If an app is not already edge-to-edge, portions of it may be obscured and it must handle insets. The Material 3 Scaffold component can reduce the work required to be compatible.

Source: https://developer.android.com/about/versions/15/behavior-changes-15
Source: https://developer.android.com/develop/ui/views/layout/edge-to-edge

Design implication: design frames with content behind the status and navigation bars, and keep primary actions, the stop button, and the bottom nav clear of system-bar insets. Do not place text or controls where the gesture bar or status bar would cover them on Android 15. Test the layout with insets applied, not only in a full-bleed mock.

## 8. Predictive back gesture

Fact: Predictive back is enabled by default for apps that support it, and is no longer behind a developer option on Android 14. Supporting it requires updating the app, using the backward-compatible OnBackPressedCallback in AndroidX Activity 1.6.0 or higher, or the OnBackInvokedCallback platform API. To opt out, set android:enableOnBackInvokedCallback to false in the application tag in AndroidManifest.xml; that disables the system animation and ignores OnBackInvokedCallback, while OnBackPressedCallback calls continue to work.

Source: https://developer.android.com/guide/navigation/custom-back/predictive-back-gesture

Design implication: back navigation should preview where it goes instead of exiting abruptly, especially from a running capture screen. Do not draw a custom back animation that contradicts the system preview, and do not treat back as a stop-capture action unless the screen says so. If a screen must block back during an irreversible step, say so on that screen.

## Limits of this note

- Only developer.android.com pages fetched on 2026-12-05 were used. No other source was used for a fact above.
- Two details were not confirmed in the fetched text and are marked NOT CONFIRMED above: the API level of getConnectionOwnerUid, and the foreground service type PacketFlow should declare.
- These are design concepts, not implemented features. No screen should claim a behaviour works, is verified, or was tested on a device.
