// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package org.aerobag.app

import android.location.Location
import android.location.LocationManager
import android.location.LocationManager.GPS_PROVIDER
import android.os.Looper
import android.os.SystemClock
import java.util.concurrent.Executor
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.asCoroutineDispatcher
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [28, 34], manifest = Config.NONE)
class AndroidGnssSubscriptionTest {
    private val context = RuntimeEnvironment.getApplication()
    private val manager = shadowOf(context.getSystemService(LocationManager::class.java))
    private val main = shadowOf(Looper.getMainLooper())
    private fun fix(lat: Double) = Location(GPS_PROVIDER).apply {
        time = System.currentTimeMillis()
        elapsedRealtimeNanos = SystemClock.elapsedRealtimeNanos()
        latitude = lat
        longitude = -122.38
        accuracy = 4f
    }

    @Test
    fun onlySatelliteProviderIsSubscribedAndRecoveryNeedsANewFix() {
        manager.setProviderEnabled(GPS_PROVIDER, true)
        AndroidGnssSubscription(context, Dispatchers.Unconfined).use { subscription ->
            subscription.start()
            assertEquals(1, manager.getLocationRequests(GPS_PROVIDER).size)
            assertTrue(manager.getLocationRequests(LocationManager.NETWORK_PROVIDER).isEmpty())
            manager.simulateLocation(fix(37.62))
            main.idle()
            assertEquals(37.62, (AndroidGpsSource.updates.value as AndroidGpsSource.Update.Fix).fix.latitude, 0.0)
            manager.setProviderEnabled(GPS_PROVIDER, false)
            main.idle()
            assertEquals(AndroidGpsSource.Update.Status(AndroidGpsSource.unavailableStatus("GPS disabled")), AndroidGpsSource.updates.value)
            manager.setProviderEnabled(GPS_PROVIDER, true)
            main.idle()
            assertEquals(AndroidGpsSource.Update.Status(AndroidGpsSource.searchingStatus()), AndroidGpsSource.updates.value)
            main.idleFor(java.time.Duration.ofSeconds(1))
            manager.simulateLocation(fix(37.63))
            main.idle()
            assertEquals(37.63, (AndroidGpsSource.updates.value as AndroidGpsSource.Update.Fix).fix.latitude, 0.0)
        }
        assertTrue(manager.getLocationRequests(GPS_PROVIDER).isEmpty())
    }

    @Test
    fun conversionFromBeforeDisableCannotPublishAfterReenable() {
        val tasks = ArrayDeque<Runnable>()
        manager.setProviderEnabled(GPS_PROVIDER, true)
        AndroidGnssSubscription(context, Executor(tasks::addLast).asCoroutineDispatcher()).use { subscription ->
            subscription.start()
            manager.simulateLocation(fix(37.62))
            main.idle()
            assertEquals(1, tasks.size)
            manager.setProviderEnabled(GPS_PROVIDER, false)
            main.idle()
            manager.setProviderEnabled(GPS_PROVIDER, true)
            main.idle()
            tasks.removeFirst().run()
            main.idle()
            assertEquals(AndroidGpsSource.Update.Status(AndroidGpsSource.searchingStatus()), AndroidGpsSource.updates.value)
        }
    }
}
