// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package org.aerobag.app

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.IBinder
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import org.aerobag.app.domain.OwnshipSourcePowerState
import org.aerobag.app.domain.SituationControlInput

class AerobagGpsService : Service() {
    private var subscription: AndroidGnssSubscription? = null
    private var finalStatusPublished = false

    override fun onCreate() {
        super.onCreate()
        ensureNotificationChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ActionApplyPausedState -> {
                pauseGps(postPausedNotification = true)
                return START_NOT_STICKY
            }
            AndroidGpsPower.NotificationDismissedAction -> {
                AndroidGpsPower.requestControl(this, SituationControlInput.Pause)
                pauseGps(postPausedNotification = false)
                return START_NOT_STICKY
            }
        }

        if (AndroidGpsPower.isGpsPaused(this)) {
            publishFinalStatus(AndroidGpsSource.pausedStatus())
            stopSelf()
            return START_NOT_STICKY
        }

        if (!hasPreciseLocationPermission()) {
            publishFinalStatus(AndroidGpsSource.unavailableStatus("Precise location required"))
            stopSelf()
            return START_NOT_STICKY
        }

        ServiceCompat.startForeground(
            this,
            NotificationId,
            buildActiveNotification(),
            android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION,
        )
        if (subscription == null) {
            finalStatusPublished = false
            val gnss = AndroidGnssSubscription(applicationContext)
            subscription = gnss
            try {
                gnss.start()
            } catch (error: SecurityException) {
                Log.e(LogTag, "Location permission revoked", error)
                stopAfterTerminalFailure(AndroidGpsSource.unavailableStatus("Precise location required"))
            } catch (error: IllegalArgumentException) {
                Log.e(LogTag, "No satellite location provider", error)
                stopAfterTerminalFailure(AndroidGpsSource.unavailableStatus("No GPS provider"))
            }
        }
        return START_STICKY
    }

    override fun onDestroy() {
        subscription?.close()
        if (!finalStatusPublished) {
            AndroidGpsSource.publishStatus(AndroidGpsSource.pausedStatus())
        }
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun stopAfterTerminalFailure(status: org.aerobag.app.domain.OwnshipSourceStatusUpdate) {
        publishFinalStatus(status)
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun pauseGps(postPausedNotification: Boolean) {
        AndroidGpsPower.markGpsPaused(this)
        publishFinalStatus(AndroidGpsSource.pausedStatus())
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        if (postPausedNotification) {
            postPausedNotification()
        }
        stopSelf()
    }

    private fun publishFinalStatus(status: org.aerobag.app.domain.OwnshipSourceStatusUpdate) {
        subscription?.close()
        subscription = null
        finalStatusPublished = true
        AndroidGpsSource.publishStatus(status)
    }

    private fun hasPreciseLocationPermission(): Boolean =
        ContextCompat.checkSelfPermission(this, Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED

    private fun ensureNotificationChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = getSystemService(NotificationManager::class.java)
        val channel = NotificationChannel(
            NotificationChannelId,
            "GPS",
            NotificationManager.IMPORTANCE_LOW,
        )
        channel.description = "Satellite location while Aerobag is running"
        manager.createNotificationChannel(channel)
    }

    private fun buildActiveNotification() =
        NotificationCompat.Builder(this, NotificationChannelId)
            .setSmallIcon(R.drawable.notification_aircraft)
            .setContentTitle("Aerobag GPS")
            .setContentText("Listening for satellite fixes")
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setDeleteIntent(
                serviceIntent(AndroidGpsPower.NotificationDismissedAction, 3),
            )
            .addAction(
                R.drawable.notification_aircraft,
                "Pause GPS",
                activityIntent(AndroidGpsPower.PauseAction, 1),
            )
            .setContentIntent(
                PendingIntent.getActivity(
                    this,
                    0,
                    Intent(this, MainActivity::class.java),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                ),
            )
            .build()

    private fun buildPausedNotification() =
        NotificationCompat.Builder(this, NotificationChannelId)
            .setSmallIcon(R.drawable.notification_aircraft)
            .setContentTitle("GPS paused")
            .setContentText("GPS remains selected. Tap Resume GPS to continue.")
            .setAutoCancel(true)
            .setOnlyAlertOnce(true)
            .addAction(
                R.drawable.notification_aircraft,
                "Resume GPS",
                activityIntent(AndroidGpsPower.ResumeAction, 2),
            )
            .setContentIntent(
                PendingIntent.getActivity(
                    this,
                    0,
                    Intent(this, MainActivity::class.java),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                ),
            )
            .build()

    private fun activityIntent(action: String, requestCode: Int): PendingIntent =
        PendingIntent.getActivity(
            this,
            requestCode,
            Intent(this, MainActivity::class.java)
                .setAction(action)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    private fun serviceIntent(action: String, requestCode: Int): PendingIntent =
        PendingIntent.getService(
            this,
            requestCode,
            Intent(this, AerobagGpsService::class.java).setAction(action),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    private fun postPausedNotification() {
        if (!hasNotificationPermission()) return
        runCatching {
            getSystemService(NotificationManager::class.java)
                .notify(PausedNotificationId, buildPausedNotification())
        }.onFailure { error ->
            Log.w(LogTag, "Failed to post paused GPS notification", error)
        }
    }

    private fun hasNotificationPermission(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    companion object {
        private const val LogTag = "AerobagGps"
        private const val NotificationChannelId = "aerobag_gps"
        private const val NotificationId = 1001
        private const val PausedNotificationId = 1002
        private const val ActionApplyPausedState = "org.aerobag.app.action.APPLY_PAUSED_GPS_STATE"

        fun startHighPrecisionGps(context: Context) {
            AndroidGpsPower.markGpsActive(context)
            context.getSystemService(NotificationManager::class.java).cancel(PausedNotificationId)
            ContextCompat.startForegroundService(
                context,
                Intent(context, AerobagGpsService::class.java),
            )
        }

        fun applyCorePowerState(context: Context, powerState: OwnshipSourcePowerState) {
            when (powerState) {
                OwnshipSourcePowerState.Running -> startHighPrecisionGps(context)
                OwnshipSourcePowerState.Paused -> {
                    AndroidGpsPower.markGpsPaused(context)
                    AndroidGpsSource.publishStatus(AndroidGpsSource.pausedStatus())
                    context.startService(
                        Intent(context, AerobagGpsService::class.java).setAction(ActionApplyPausedState),
                    )
                }
                OwnshipSourcePowerState.Sleeping -> {
                    AndroidGpsPower.markGpsActive(context)
                    AndroidGpsSource.publishStatus(AndroidGpsSource.pausedStatus("Sleeping"))
                    context.getSystemService(NotificationManager::class.java).cancel(PausedNotificationId)
                    context.stopService(Intent(context, AerobagGpsService::class.java))
                }
            }
        }
    }
}
