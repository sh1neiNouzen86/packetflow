package dev.packetflow.feed.vpn

import android.content.Context
import android.content.Intent
import android.net.VpnService

/**
 * Consent helper for the Activity (UI owns the launcher).
 *
 * Call [prepareIntent] before starting [PacketFlowVpnService]. A null
 * result means consent was already granted; a non-null Intent must be
 * launched (ActivityResultLauncher / startActivityForResult) and the
 * service started only on RESULT_OK. Re-check on every start: the user
 * may have granted another app since the last call (see
 * https://developer.android.com/develop/connectivity/vpn, accessed 2026-12-04).
 */
object VpnConsent {
    const val REQUEST_CODE = 1001

    fun prepareIntent(context: Context): Intent? = VpnService.prepare(context)

    fun isGranted(context: Context): Boolean = prepareIntent(context) == null
}
