// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

package org.aerobag.app.e2e

import org.aerobag.app.E2eProjectionProvider
import org.aerobag.app.E2eProjectionRegistry
import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Rect
import android.graphics.PathMeasure
import android.os.Handler
import android.view.accessibility.AccessibilityWindowInfo
import org.json.JSONArray
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.shadows.ShadowContentResolver
import org.robolectric.util.ReflectionHelpers
import org.robolectric.util.ReflectionHelpers.ClassParameter
import java.util.concurrent.Executors
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], shadows = [SemanticDriverObservationTest.ImeProbe::class, SemanticDriverObservationTest.GestureProbe::class])
class SemanticDriverObservationTest {
    private val owner = Any()
    private val tags = mutableListOf<String>()
    private val timer = Executors.newSingleThreadScheduledExecutor()
    private lateinit var driver: SemanticDriverService

    @Before fun setUp() {
        ImeProbe.reads = 0
        ImeProbe.ready = true
        GestureProbe.gestures.clear()
        GestureProbe.deliver = { gesture, callback -> callback?.onCompleted(gesture); true }
        driver = Robolectric.buildService(SemanticDriverService::class.java).create().get()
        ReflectionHelpers.setField(driver, "providerQueryTimeoutExecutor", timer)
        val provider = Robolectric.buildContentProvider(E2eProjectionProvider::class.java).create().get()
        ShadowContentResolver.registerProviderInternal("org.aerobag.app.e2e-projections", provider)
    }

    @After fun tearDown() {
        tags.forEach { E2eProjectionRegistry.remove(it, owner) }
        timer.shutdownNow()
    }

    private fun publish(tag: String, state: String, bounds: String = "[20,20][60,60]") {
        tags.add(tag)
        E2eProjectionRegistry.publish(tag, state, owner, bounds)
    }

    private fun read(tag: String, prefix: Boolean = false): JSONArray {
        val projection = if (prefix) {
            ReflectionHelpers.callInstanceMethod<Any>(driver, "providerProjectionPrefix",
                ClassParameter.from(String::class.java, tag))
        } else {
            ReflectionHelpers.callInstanceMethod<Any>(driver, "providerProjection",
                ClassParameter.from(String::class.java, tag),
                ClassParameter.from(Boolean::class.javaPrimitiveType, false))
        }
        return ReflectionHelpers.getField(projection, "values")
    }

    @Test fun wholeIndexReadNeverContactsTheAppThroughItsInputConnection() {
        repeat(100) { publish("parity:test-map-$it", "enabled:true:window-focus:true") }
        // Even if search retains focus, map hit-testing only needs published geometry/state.
        publish("parity:test-search", "kind:text:enabled:true:focused:true:window-focus:true")
        assertEquals(101, read("parity:test-", prefix = true).length())
        assertEquals("a batch must be independent of main-thread IME responses", 0, ImeProbe.reads)
    }

    @Test fun exactNonTextAndInactiveEditorsNeverProbeTheInputConnection() {
        for ((index, state) in listOf(
            "enabled:true:window-focus:true",
            "kind:text:enabled:true:focused:false:window-focus:true",
            "kind:text:enabled:false:focused:true:window-focus:true",
            "kind:text:enabled:true:focused:true:window-focus:false",
        ).withIndex()) {
            val tag = "parity:test-$index"
            publish(tag, state)
            assertFalse(read(tag).getJSONObject(0).getBoolean("input-connection-ready"))
        }
        assertEquals(0, ImeProbe.reads)
    }

    @Test fun exactFocusedEditorStillRequiresAWorkingInputConnection() {
        publish("parity:test-search", "kind:text:enabled:true:focused:true:window-focus:true")
        ImeProbe.ready = false
        assertFalse(read("parity:test-search").getJSONObject(0).getBoolean("input-connection-ready"))
        ImeProbe.ready = true
        assertTrue(read("parity:test-search").getJSONObject(0).getBoolean("input-connection-ready"))
        assertEquals(2, ImeProbe.reads)
    }

    @Test fun absentControlsDoNotProbeTheInputConnection() {
        assertEquals(0, read("parity:test-absent").length())
        assertEquals(0, ImeProbe.reads)
    }

    @Test fun tapRevalidatesTheRenderedOwnerAtInputTime() {
        val tag = "parity:test-replay"
        val state = "enabled:true:window-focus:true"
        fun target(evidence: String): Rect? = ReflectionHelpers.callInstanceMethod(
            driver, "renderedTapBounds",
            ClassParameter.from(String::class.java, tag),
            ClassParameter.from(Rect::class.java, Rect(20, 20, 60, 60)),
            ClassParameter.from(String::class.java, evidence))
        publish(tag, state)
        val evidence = read(tag).getJSONObject(0).getString("semantic-path")
        assertEquals(Rect(20, 20, 60, 60), target(evidence))
        assertNull(target(evidence.replace("projection-provider:", "projection-provider:other-process-")))
        for (unready in listOf("enabled:false:window-focus:true", "enabled:true:window-focus:false")) {
            publish(tag, unready)
            assertNull(target(evidence))
            assertNull(target(read(tag).getJSONObject(0).getString("semantic-path")))
        }
        E2eProjectionRegistry.remove(tag, owner)
        assertNull(target(evidence))
        publish(tag, state)
        assertNull(target(evidence)) // remount is not the former owner/revision
        val replacement = read(tag).getJSONObject(0).getString("semantic-path")
        assertNotNull(target(replacement))
        E2eProjectionRegistry.publish(tag, state, owner, "[80,20][120,60]")
        assertNull(target(replacement))
        assertNull(target(read(tag).getJSONObject(0).getString("semantic-path")))
        assertEquals(0, ImeProbe.reads)
        assertTrue(GestureProbe.gestures.isEmpty())
    }

    private fun progress(tag: String, value: Float, evidence: String): Boolean =
        ReflectionHelpers.callInstanceMethod(driver, "setRenderedProgress",
            ClassParameter.from(String::class.java, tag),
            ClassParameter.from(Float::class.javaPrimitiveType, value),
            ClassParameter.from(Rect::class.java, Rect(20, 20, 60, 60)),
            ClassParameter.from(String::class.java, evidence))

    @Test fun progressUsesOnePhysicalGestureWithoutReadingTheAccessibilityTree() {
        val tag = "parity:test-slider"
        publish(tag, "kind:horizontal-progress:min:0.25:max:11.0:enabled:true:window-focus:true")
        val evidence = read(tag).getJSONObject(0).getString("semantic-path")
        assertTrue(progress(tag, 5.625f, evidence))
        assertEquals(1, GestureProbe.gestures.size)
        val bounds = android.graphics.RectF()
        GestureProbe.gestures.single().getStroke(0).path.computeBounds(bounds, true)
        assertEquals(40f, bounds.left, 0.01f)
        assertEquals(40f, bounds.top, 0.01f)
        assertEquals(0, ImeProbe.reads)
    }

    @Test fun progressRejectsDisabledChangedAndUnmountedControlsWithoutInput() {
        val tag = "parity:test-slider"
        val state = "kind:horizontal-progress:min:0:max:10:enabled:true:window-focus:true"
        publish(tag, state)
        val evidence = read(tag).getJSONObject(0).getString("semantic-path")
        assertFalse(progress(tag, -1f, evidence))
        assertFalse(progress(tag, Float.NaN, evidence))
        publish(tag, state.replace("enabled:true", "enabled:false"))
        assertFalse(progress(tag, 5f, evidence))
        E2eProjectionRegistry.remove(tag, owner)
        assertFalse(progress(tag, 5f, evidence))
        publish(tag, state)
        assertFalse(progress(tag, 5f, evidence))
        assertTrue(GestureProbe.gestures.isEmpty())
    }

    private fun drag(tag: String, evidence: String, endY: Float = 25f): Boolean =
        ReflectionHelpers.callInstanceMethod(driver, "dragRenderedSurface",
            ClassParameter.from(String::class.java, tag),
            ClassParameter.from(Rect::class.java, Rect(20, 20, 60, 60)),
            ClassParameter.from(String::class.java, evidence),
            ClassParameter.from(Float::class.javaPrimitiveType, 50f),
            ClassParameter.from(Float::class.javaPrimitiveType, 55f),
            ClassParameter.from(Float::class.javaPrimitiveType, 50f),
            ClassParameter.from(Float::class.javaPrimitiveType, endY))

    private fun tap(tag: String, evidence: String, point: Map<String, String> = emptyMap()): Boolean =
        ReflectionHelpers.callInstanceMethod(driver, "tapRenderedNode",
            ClassParameter.from(Map::class.java, mapOf(
                "tag" to tag, "path" to evidence, "bounds" to "[20,20][60,60]",
            ) + point))

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun mapInputRevalidatesTheExposedPixelEvenWhenTheSurfaceItselfHasNotChanged() {
        val tag = "parity:map-surface"
        val state = "enabled:true:window-focus:true"
        val point = mapOf("x" to "50", "y" to "55")
        publish(tag, state)
        publish("parity:page:map", state, "[0,0][100,100]")
        publish("parity:instrument", state, "[35,35][45,45]")
        val evidence = read(tag).getJSONObject(0).getString("semantic-path")
        assertTrue(tap(tag, evidence, point))
        val stroke = GestureProbe.gestures.single().getStroke(0)
        assertEquals(80L, stroke.duration)
        val bounds = android.graphics.RectF()
        stroke.path.computeBounds(bounds, true)
        assertEquals(50f, bounds.left, 0.01f)
        assertEquals(55f, bounds.top, 0.01f)
        assertTrue(drag(tag, evidence))
        assertEquals(650L, GestureProbe.gestures.last().getStroke(0).duration)
        publish("parity:instrument", state, "[46,49][60,60]")
        assertEquals(evidence, read(tag).getJSONObject(0).getString("semantic-path"))
        assertFalse(tap(tag, evidence, point))
        assertFalse(drag(tag, evidence))
        assertEquals(2, GestureProbe.gestures.size)
        assertEquals(0, ImeProbe.reads)
    }

    @Test fun mapRejectsMissingOrStaleGeometryWithoutSubstitutingACenterTap() {
        val tag = "parity:map-surface"
        val point = mapOf("x" to "50", "y" to "55")
        val state = "enabled:true:window-focus:true"
        publish(tag, state)
        val evidence = read(tag).getJSONObject(0).getString("semantic-path")
        assertFalse(tap(tag, evidence))
        assertFalse(tap(tag, evidence, point - "x"))
        assertFalse(tap(tag, evidence, point + ("x" to "NaN")))
        assertFalse(tap(tag, evidence, point + ("y" to "60")))
        assertFalse(drag(tag, evidence, 55f))
        for (unready in listOf("enabled:false:window-focus:true", "enabled:true:window-focus:false")) {
            publish(tag, unready)
            val current = read(tag).getJSONObject(0).getString("semantic-path")
            assertFalse(tap(tag, current, point))
            assertFalse(drag(tag, current))
        }
        E2eProjectionRegistry.remove(tag, owner)
        publish(tag, state)
        assertFalse(tap(tag, evidence, point))
        assertFalse(drag(tag, evidence))
        publish(tag, state, "[25,20][65,60]")
        val moved = read(tag).getJSONObject(0).getString("semantic-path")
        assertFalse(tap(tag, moved, point))
        assertFalse(drag(tag, moved))
        assertTrue(GestureProbe.gestures.isEmpty())
    }

    @Test fun playbackUsesTheRetainedControlAndNeverAReplacementAtTheSamePosition() {
        val tag = "parity:playback-play-toggle"
        val state = "enabled:true:window-focus:true"
        publish(tag, state)
        val evidence = read(tag).getJSONObject(0).getString("semantic-path")
        assertFalse(tap(tag, evidence, mapOf("x" to "50", "y" to "55")))
        assertTrue(tap(tag, evidence))
        E2eProjectionRegistry.remove(tag, owner)
        publish(tag, state)
        assertFalse(tap(tag, evidence))
        assertEquals(1, GestureProbe.gestures.size)
    }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun dragSubmitsTheWholePathWithoutReadingTheAccessibilityTree() {
        val tag = "parity:test-scroll"
        publish(tag, "enabled:true:window-focus:true")
        assertTrue(drag(tag, read(tag).getJSONObject(0).getString("semantic-path")))
        val gesture = GestureProbe.gestures.single()
        assertEquals(1, gesture.strokeCount)
        val stroke = gesture.getStroke(0)
        assertEquals(650L, stroke.duration)
        val measure = PathMeasure(stroke.path, false)
        val position = FloatArray(2)
        measure.getPosTan(0f, position, null)
        assertArrayEquals(floatArrayOf(50f, 55f), position, 0.01f)
        measure.getPosTan(measure.length, position, null)
        assertArrayEquals(floatArrayOf(50f, 25f), position, 0.01f)
        assertEquals(0, ImeProbe.reads)
    }

    @Test fun dragWaitsForDeliveryAfterDispatchAcceptsTheGesture() {
        val tag = "parity:test-scroll"
        publish(tag, "enabled:true:window-focus:true")
        val evidence = read(tag).getJSONObject(0).getString("semantic-path")
        val submitted = CountDownLatch(1)
        lateinit var callback: AccessibilityService.GestureResultCallback
        GestureProbe.deliver = { _, result -> callback = result!!; submitted.countDown(); true }
        val executor = Executors.newSingleThreadExecutor()
        try {
            val result = executor.submit<Boolean> { drag(tag, evidence) }
            assertTrue(submitted.await(1, TimeUnit.SECONDS))
            assertFalse("dispatch acceptance is not delivery", result.isDone)
            val gesture = GestureProbe.gestures.single()
            callback.onCompleted(gesture)
            assertTrue(result.get(1, TimeUnit.SECONDS))
        } finally {
            executor.shutdownNow()
        }
    }

    @Test fun dragRejectsInvalidGeometryAndStaleOrUnmountedTargetsWithoutInput() {
        val tag = "parity:test-scroll"
        val state = "enabled:true:window-focus:true"
        publish(tag, state)
        val evidence = read(tag).getJSONObject(0).getString("semantic-path")
        assertFalse(drag(tag, evidence, Float.NaN))
        assertFalse(drag(tag, evidence, 15f))
        for (unready in listOf("enabled:false:window-focus:true", "enabled:true:window-focus:false")) {
            publish(tag, unready)
            assertFalse(drag(tag, read(tag).getJSONObject(0).getString("semantic-path")))
        }
        E2eProjectionRegistry.remove(tag, owner)
        assertFalse(drag(tag, evidence))
        publish(tag, state)
        assertFalse(drag(tag, evidence))
        E2eProjectionRegistry.publish(tag, state, owner, "[80,20][120,60]")
        assertFalse(drag(tag, read(tag).getJSONObject(0).getString("semantic-path")))
        assertTrue(GestureProbe.gestures.isEmpty())
    }

    @Test fun rejectedOrCancelledGesturesFailWithoutRetryingInput() {
        val tag = "parity:map-surface"
        publish(tag, "enabled:true:window-focus:true")
        val evidence = read(tag).getJSONObject(0).getString("semantic-path")
        for (send in listOf({ drag(tag, evidence) }, { tap(tag, evidence, mapOf("x" to "50", "y" to "55")) })) {
            val before = GestureProbe.gestures.size
            GestureProbe.deliver = { _, _ -> false }
            assertThrows(RuntimeException::class.java) { send() }
            assertEquals(before + 1, GestureProbe.gestures.size)
            GestureProbe.deliver = { gesture, callback -> callback?.onCancelled(gesture); true }
            assertThrows(RuntimeException::class.java) { send() }
            assertEquals(before + 2, GestureProbe.gestures.size)
        }
    }

    @Implements(AccessibilityService::class)
    class GestureProbe {
        companion object {
            val gestures = mutableListOf<GestureDescription>()
            lateinit var deliver: (GestureDescription, AccessibilityService.GestureResultCallback?) -> Boolean
        }
        @Implementation fun getWindows(): List<AccessibilityWindowInfo> =
            error("Rendered input must not wait for an accessibility-tree round trip")
        @Implementation fun dispatchGesture(gesture: GestureDescription,
            callback: AccessibilityService.GestureResultCallback?, handler: Handler?): Boolean {
            gestures.add(gesture)
            return deliver(gesture, callback)
        }
    }

    @Implements(SemanticDriverInputMethodService::class)
    class ImeProbe {
        companion object {
            var reads = 0
            var ready = true
            @JvmStatic @Implementation fun focusedInputConnectionReady(): Boolean {
                reads++
                return ready
            }
        }
    }
}
