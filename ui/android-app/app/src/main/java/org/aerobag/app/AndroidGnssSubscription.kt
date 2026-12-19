// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package org.aerobag.app

import android.annotation.SuppressLint
import android.content.Context
import android.location.GnssStatus
import android.location.Location
import android.location.LocationManager
import android.location.LocationManager.GPS_PROVIDER
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.core.location.LocationListenerCompat
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** One subscription, owned by the foreground service. All callbacks run on main. */
internal class AndroidGnssSubscription(
    private val context: Context,
    private val conversionDispatcher: CoroutineDispatcher = Dispatchers.IO,
) : LocationListenerCompat, AutoCloseable {
    private val manager = context.getSystemService(LocationManager::class.java)
    private var satellites: SatelliteStatus? = null
    private var listening = false
    private var conversion: Job? = null
    private var pending: Channel<ReceivedLocation>? = null

    private data class ReceivedLocation(
        val location: Location,
        val callbackElapsedMs: Long,
        val satellites: SatelliteStatus?,
    )

    // Satellite status is asynchronous evidence for the capture, not a fix.
    private val sky = object : GnssStatus.Callback() {
        override fun onSatelliteStatusChanged(status: GnssStatus) {
            satellites = SatelliteStatus(
                SystemClock.elapsedRealtime(),
                (0 until status.satelliteCount).count(status::usedInFix),
            )
        }

        override fun onStopped() {
            satellites = null
        }
    }

    @SuppressLint("MissingPermission") // The service checks fine location and handles revocation.
    @Suppress("DEPRECATION") // Handler overload also works on API 26-29.
    fun start() {
        val main = Looper.getMainLooper()
        manager.requestLocationUpdates(GPS_PROVIDER, 1_000L, 0f, this, main)
        listening = true
        manager.registerGnssStatusCallback(sky, Handler(main))
        if (manager.isProviderEnabled(GPS_PROVIDER)) onProviderEnabled(GPS_PROVIDER)
        else onProviderDisabled(GPS_PROVIDER)
    }

    override fun onProviderEnabled(provider: String) {
        if (!listening || pending != null) return
        AndroidGpsSource.publishStatus(AndroidGpsSource.searchingStatus())
        // A cold geoid read must neither block the main thread nor queue old fixes.
        val locations = Channel<ReceivedLocation>(Channel.CONFLATED)
        pending = locations
        conversion = CoroutineScope(Dispatchers.Main.immediate).launch {
            for ((location, callback, sky) in locations) {
                withContext(conversionDispatcher) {
                    location.toGnssFix(context, callback, sky)
                }?.let(AndroidGpsSource::publishFix)
            }
        }
    }

    override fun onLocationChanged(location: Location) {
        pending?.trySend(ReceivedLocation(Location(location), SystemClock.elapsedRealtime(), satellites))
    }

    override fun onProviderDisabled(provider: String) {
        if (!listening) return
        stopConversion()
        AndroidGpsSource.publishStatus(AndroidGpsSource.unavailableStatus("GPS disabled"))
    }

    private fun stopConversion() {
        // Never publish work from a previous subscription after disable/pause.
        conversion?.cancel()
        conversion = null
        pending?.cancel()
        pending = null
        satellites = null
    }

    override fun close() {
        if (!listening) return
        listening = false
        stopConversion()
        manager.removeUpdates(this)
        manager.unregisterGnssStatusCallback(sky)
    }
}
