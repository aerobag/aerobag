// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package org.aerobag.app

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.aerobag.app.domain.OwnshipSourceKind
import org.aerobag.app.domain.OwnshipSourceRegistration
import org.aerobag.app.domain.OwnshipSourcePowerState
import org.aerobag.app.domain.OwnshipSourceStatusUpdate
import org.aerobag.app.domain.SourceConnectionState
import org.aerobag.app.generated.DeviceGnssFix

object AndroidGpsSource {
    const val SourceId = "android-gps"

    sealed interface Update {
        data class Status(val status: OwnshipSourceStatusUpdate) : Update
        data class Fix(val fix: DeviceGnssFix) : Update
    }

    private val current = MutableStateFlow<Update>(Update.Status(searchingStatus("Waiting for permission")))
    val updates: StateFlow<Update> = current
    fun registration(paused: Boolean = false) =
        OwnshipSourceRegistration(
            sourceId = SourceId,
            sourceKind = OwnshipSourceKind.DeviceGps,
            displayName = "Android GPS",
            selectable = true,
            autoEligible = true,
            powerState = if (paused) {
                OwnshipSourcePowerState.Paused
            } else {
                OwnshipSourcePowerState.Running
            },
        )

    fun publishStatus(update: OwnshipSourceStatusUpdate) {
        current.value = Update.Status(update)
    }

    fun publishFix(fix: DeviceGnssFix) {
        current.value = Update.Fix(fix)
    }

    fun searchingStatus(label: String = "Searching") =
        OwnshipSourceStatusUpdate(
            sourceId = SourceId,
            connectionState = SourceConnectionState.Searching,
            enabled = true,
            statusLabel = label,
        )

    fun pausedStatus(label: String = "Paused") =
        OwnshipSourceStatusUpdate(
            sourceId = SourceId,
            connectionState = SourceConnectionState.Unavailable,
            enabled = true,
            statusLabel = label,
        )

    fun unavailableStatus(label: String) =
        OwnshipSourceStatusUpdate(
            sourceId = SourceId,
            connectionState = SourceConnectionState.Unavailable,
            enabled = false,
            statusLabel = label,
        )

}
