// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package org.aerobag.app

import android.content.Context
import android.location.Location
import android.location.LocationManager
import android.util.Log
import androidx.annotation.WorkerThread
import androidx.core.location.LocationCompat
import androidx.core.location.altitude.AltitudeConverterCompat
import java.io.IOException
import org.aerobag.app.generated.DeviceGnssFix

internal data class SatelliteStatus(val elapsedMs: Long, val used: Int)

@WorkerThread
internal fun Location.toGnssFix(context: Context, callbackElapsedMs: Long, satellites: SatelliteStatus?): DeviceGnssFix? {
    // This boundary accepts only the named provider, never a high-accuracy
    // fused estimate. Non-finite values cannot cross the JSON bridge.
    if (provider != LocationManager.GPS_PROVIDER || !hasAccuracy() ||
        !accuracy.isFinite() || !latitude.isFinite() || !longitude.isFinite()
    ) return null
    val suppliedMsl = LocationCompat.hasMslAltitude(this)
    val ellipsoid = altitude.takeIf { hasAltitude() && it.isFinite() }
    if (!suppliedMsl && ellipsoid != null && latitude in -90.0..90.0 && longitude in -180.0..180.0) {
        try {
            AltitudeConverterCompat.addMslAltitudeToLocation(context, this)
        } catch (error: IOException) {
            // A failed model read must not discard the horizontal GPS fix.
            Log.w("AerobagGps", "GPS geoid model unavailable", error)
        }
    }
    val msl = if (LocationCompat.hasMslAltitude(this)) {
        LocationCompat.getMslAltitudeMeters(this).takeIf { it.isFinite() }
    } else null
    return DeviceGnssFix(
        sourceId = AndroidGpsSource.SourceId,
        fixUtcEpochMs = time,
        fixElapsedMs = elapsedRealtimeNanos / 1_000_000L,
        callbackElapsedMs = callbackElapsedMs,
        latitude = latitude,
        longitude = longitude,
        horizontalAccuracyM = accuracy.toDouble(),
        ellipsoidAltitudeM = ellipsoid,
        ellipsoidAccuracyM = verticalAccuracyMeters.measurement(hasVerticalAccuracy()),
        mslAltitudeM = msl,
        mslAccuracyM = if (msl != null && LocationCompat.hasMslAltitudeAccuracy(this)) {
            LocationCompat.getMslAltitudeAccuracyMeters(this).toDouble().takeIf { it.isFinite() }
        } else null,
        mslFromGeoid = !suppliedMsl && msl != null,
        bearingDeg = bearing.measurement(hasBearing()),
        bearingAccuracyDeg = bearingAccuracyDegrees.measurement(hasBearingAccuracy()),
        speedMps = speed.measurement(hasSpeed()),
        speedAccuracyMps = speedAccuracyMetersPerSecond.measurement(hasSpeedAccuracy()),
        satellitesUsed = satellites?.used,
        satelliteStatusElapsedMs = satellites?.elapsedMs,
        mock = LocationCompat.isMock(this),
    )
}

private fun Float.measurement(present: Boolean): Double? = takeIf { present && it.isFinite() }?.toDouble()
