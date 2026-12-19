// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package org.aerobag.app

import android.location.Location
import android.location.LocationManager
import androidx.core.location.LocationCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.aerobag.app.generated.DeviceGnssFix
import org.aerobag.app.generated.NativePositionInput
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [28, 34], manifest = Config.NONE)
class AndroidGpsSampleTest {
    @Test
    fun exportedAltitudeIsMslNotEllipsoidHeight() {
        // Pixel 8 readings that exposed the bug: 255 ft ellipsoid, 329 ft MSL.
        val sample = sample(ellipsoidM = 77.6, mslM = 100.34946, mslAccuracyM = 0.64f)
        assertEquals(100.34946, requireNotNull(sample.mslAltitudeM), 0.001)
        assertEquals(0.64, requireNotNull(sample.mslAccuracyM), 0.0001)
        assertEquals(77.6, requireNotNull(sample.ellipsoidAltitudeM), 0.001)
        assertEquals(false, sample.mslFromGeoid)
    }

    @Test
    fun geoidSeparationIsNotAConstantSeattleOffset() {
        val sample = sample(ellipsoidM = 130.0, mslM = 100.0)
        assertEquals(100.0, requireNotNull(sample.mslAltitudeM), 0.001)
    }

    @Test
    fun ellipsoidOnlySatelliteFixGetsGeoidCorrectedMslAltitude() {
        val sample = sample(ellipsoidM = 77.6, mslM = null, mslAccuracyM = 0.64f)
        // Android's framework and backported geoid grids can differ slightly
        // from the phone's newer model; allow one metre, not ellipsoid height.
        assertEquals(100.35, requireNotNull(sample.mslAltitudeM), 1.0)
        assertEquals(true, sample.mslFromGeoid)
        assertEquals(77.6, requireNotNull(sample.ellipsoidAltitudeM), 0.001)
    }

    @Test
    fun missingMslAccuracyDoesNotReuseEllipsoidAccuracy() {
        val sample = sample(mslM = 100.0)
        assertEquals(100.0, requireNotNull(sample.mslAltitudeM), 0.001)
        assertNull(sample.mslAccuracyM)
    }

    @Test
    fun zeroAndBelowSeaLevelAltitudesAreValid() {
        for (altitude in listOf(0.0, -100.0)) {
            val sample = sample(mslM = altitude)
            assertEquals(altitude, requireNotNull(sample.mslAltitudeM), 0.001)
        }
    }

    @Test
    fun suppliedMslDoesNotRequireEllipsoidAltitude() {
        val sample = sample(ellipsoidM = null, mslM = 100.0, mslAccuracyM = 2f)
        assertEquals(100.0, requireNotNull(sample.mslAltitudeM), 0.001)
        assertEquals(2.0, requireNotNull(sample.mslAccuracyM), 0.0)
    }

    @Test
    fun missingAltitudeDoesNotDiscardOtherNavigationMeasurements() {
        val sample = sample(ellipsoidM = null, mslM = null)
        assertNull(sample.mslAltitudeM)
        assertNull(sample.mslAccuracyM)
        assertEquals(AndroidGpsSource.SourceId, sample.sourceId)
        assertEquals(1_000L, sample.fixUtcEpochMs)
        assertEquals(950L, sample.fixElapsedMs)
        assertEquals(1_100L, sample.callbackElapsedMs)
        assertEquals(47.67845, sample.latitude, 0.0)
        assertEquals(-122.30912, sample.longitude, 0.0)
        assertEquals(5.0, sample.horizontalAccuracyM, 0.0)
        assertEquals(42.0, requireNotNull(sample.bearingDeg), 0.0)
        assertEquals(10.0, requireNotNull(sample.speedMps), 0.0)
        assertEquals(7, sample.satellitesUsed)
        assertEquals(890L, sample.satelliteStatusElapsedMs)
        val input: NativePositionInput = NativePositionInput.Gnss(1_200L, 9_000L, sample)
        val wire = Json.parseToJsonElement(Json.encodeToString(input)).jsonObject
        assertEquals("gnss", wire.getValue("kind").jsonPrimitive.content)
        assertEquals("950", wire.getValue("fix").jsonObject.getValue("fix_elapsed_ms").jsonPrimitive.content)
    }

    @Test
    fun preciseLookingEstimatesAreNotSatelliteFixes() {
        val context = RuntimeEnvironment.getApplication()
        for (name in listOf("fused", LocationManager.NETWORK_PROVIDER, LocationManager.PASSIVE_PROVIDER)) {
            val location = Location(name).apply {
                // A fresh-looking estimate on the taxiway, based on the PAE-SFO capture.
                time = 1_797_033_960_110L
                elapsedRealtimeNanos = 950_000_000L
                latitude = 37.6168669
                longitude = -122.372186
                accuracy = 52.368f
                verticalAccuracyMeters = 4.876f
                LocationCompat.setMslAltitudeMeters(this, 2036.64)
            }
            assertNull(location.toGnssFix(context, 1_100L, null))
        }
    }

    private fun sample(
        ellipsoidM: Double? = 77.6,
        mslM: Double?,
        mslAccuracyM: Float? = null,
    ): DeviceGnssFix {
        val location = Location(LocationManager.GPS_PROVIDER).apply {
            time = 1_000L
            elapsedRealtimeNanos = 950_000_000L
            latitude = 47.67845
            longitude = -122.30912
            accuracy = 5f
            bearing = 42f
            speed = 10f
            if (ellipsoidM != null) altitude = ellipsoidM
            verticalAccuracyMeters = 0.58f
            // API 34 has dedicated fields; older Android uses AndroidX extras.
            if (mslM != null) LocationCompat.setMslAltitudeMeters(this, mslM)
            if (mslAccuracyM != null) LocationCompat.setMslAltitudeAccuracyMeters(this, mslAccuracyM)
        }
        return runBlocking(Dispatchers.IO) {
            requireNotNull(location.toGnssFix(RuntimeEnvironment.getApplication(), 1_100L, SatelliteStatus(890L, 7)))
        }
    }
}
