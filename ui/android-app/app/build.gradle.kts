// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import org.gradle.api.GradleException
import org.gradle.api.tasks.Exec
import org.gradle.api.tasks.Sync
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

val ndkVersion = "26.3.11579264"
val androidSdkRoot = System.getenv("ANDROID_SDK_ROOT")
    ?: System.getenv("ANDROID_HOME")
    ?: "/usr/lib/android-sdk"
val ndkRoot = System.getenv("ANDROID_NDK_ROOT")
    ?: "$androidSdkRoot/ndk/$ndkVersion"
val ndkToolchainBin = "$ndkRoot/toolchains/llvm/prebuilt/linux-x86_64/bin"
val rustArchiver = "$ndkRoot/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar"
val cargoHome = System.getenv("CARGO_HOME")
    ?: File(System.getProperty("user.home"), ".cargo").absolutePath
val rustupHome = System.getenv("RUSTUP_HOME")
    ?: File(System.getProperty("user.home"), ".rustup").absolutePath
val cargoBinary = System.getenv("CARGO")
    ?: "cargo"
val rustcBinary = System.getenv("RUSTC")
    ?: "rustc"

fun readBooleanBuildConfig(key: String, defaultValue: Boolean): Boolean {
    val rawValue = System.getenv(key)
        ?: readInstanceConfigValue(key)
        ?: return defaultValue
    return when (rawValue.lowercase()) {
        "1", "true", "yes", "on" -> true
        "0", "false", "no", "off" -> false
        else -> throw IllegalArgumentException("$key must be a boolean, got '$rawValue'")
    }
}

fun readStringListBuildConfig(key: String): List<String>? {
    val rawValue = System.getenv(key)
        ?: readInstanceConfigValue(key)
        ?: return null
    return rawValue
        .split(",")
        .map { it.trim() }
        .filter { it.isNotEmpty() }
}

data class RustAndroidTarget(
    val rustTriple: String,
    val abi: String,
    val linkerPrefix: String,
    val envPrefix: String,
)
val rustAndroidTargets = listOf(
    RustAndroidTarget(
        rustTriple = "x86_64-linux-android",
        abi = "x86_64",
        linkerPrefix = "x86_64-linux-android",
        envPrefix = "X86_64_LINUX_ANDROID",
    ),
    RustAndroidTarget(
        rustTriple = "aarch64-linux-android",
        abi = "arm64-v8a",
        linkerPrefix = "aarch64-linux-android",
        envPrefix = "AARCH64_LINUX_ANDROID",
    ),
)
val targetRootFile = file("../../target-root.txt")
val uiTargetRoot = File(
    System.getenv("AEROBAG_UI_TARGET_ROOT")
        ?: rootDir.parentFile.parentFile.resolve(targetRootFile.readText().trim()).absolutePath,
)
val rustTargetDir = System.getenv("AEROBAG_UI_RUST_TARGET_DIR")
    ?.let { file(it) }
    ?: uiTargetRoot.resolve("shared/rust-target")
val rustProjectDir = file("../../core-rust")
layout.buildDirectory.set(uiTargetRoot.resolve("android/build/app"))
val rustJniLibsDir = layout.buildDirectory.dir("generated/rustJniLibs")
val generatedPrototypeAssetsDir = project.objects.directoryProperty().convention(layout.dir(project.provider { uiTargetRoot.resolve("android/assets") }))
val repoRoot = file("../../..")
val instanceConfigFile = repoRoot.parentFile.resolve("INSTANCE_CONFIG")
fun readInstanceConfigValue(key: String): String? {
    if (!instanceConfigFile.isFile) return null
    return instanceConfigFile.readLines()
        .map { it.trim() }
        .filter { it.isNotEmpty() && !it.startsWith("#") }
        .firstNotNullOfOrNull { line ->
            val separator = line.indexOf('=')
            if (separator <= 0) return@firstNotNullOfOrNull null
            val parsedKey = line.substring(0, separator).trim()
            if (parsedKey != key) return@firstNotNullOfOrNull null
            line.substring(separator + 1).trim().trim('"', '\'')
        }
}

val webPort = System.getenv("WEB_PORT")
    ?: readInstanceConfigValue("WEB_PORT")
    ?: "8080"
val androidDevServerBaseUrl = System.getenv("ANDROID_DEV_SERVER_BASE_URL")
    ?: readInstanceConfigValue("ANDROID_DEV_SERVER_BASE_URL")
    ?: "http://10.0.2.2:$webPort"
val androidPackageSourceBaseUrl = System.getenv("ANDROID_PACKAGE_SOURCE_BASE_URL")
    ?: readInstanceConfigValue("ANDROID_PACKAGE_SOURCE_BASE_URL")
    ?: "$androidDevServerBaseUrl/packages/"
val androidLiveFeedSourceBaseUrl = System.getenv("ANDROID_LIVE_FEED_SOURCE_BASE_URL")
    ?: readInstanceConfigValue("ANDROID_LIVE_FEED_SOURCE_BASE_URL")
    ?: ""
val androidCloudServerBaseUrl = System.getenv("ANDROID_CLOUD_SERVER_BASE_URL")?.takeIf { it.isNotBlank() }
    ?: readInstanceConfigValue("ANDROID_CLOUD_SERVER_BASE_URL")
    ?: ""
val serviceBulletinUrls = readStringListBuildConfig("AEROBAG_SERVICE_BULLETIN_URLS")
    ?: listOf("http://aerobag-dev.iac.jonh.net:18080/service/bulletins-v2.json")
fun readIntegerBuildConfig(key: String, defaultValue: Int): Int {
    val rawValue = System.getenv(key)
        ?: readInstanceConfigValue(key)
        ?: return defaultValue
    return rawValue.toIntOrNull()
        ?: throw IllegalArgumentException("$key must be an integer, got '$rawValue'")
}

fun readRequiredBuildConfig(key: String): String =
    System.getenv(key)
        ?: readInstanceConfigValue(key)
        ?: throw GradleException("$key must be set")

fun buildConfigStringLiteral(value: String): String =
    "\"" + value.replace("\\", "\\\\").replace("\"", "\\\"") + "\""

fun gitOutput(vararg args: String): String? {
    return runCatching {
        val process = ProcessBuilder(listOf("git", "-C", repoRoot.absolutePath, *args))
            .redirectErrorStream(false)
            .start()
        val output = process.inputStream.bufferedReader().readText().trim()
        if (process.waitFor() == 0 && output.isNotEmpty()) output else null
    }.getOrNull()
}

val androidBuildInstant = Instant.now()
val androidBuildStampUtc = System.getenv("AEROBAG_BUILD_STAMP_UTC")
    ?: DateTimeFormatter.ofPattern("yyyyMMddHHmm")
        .withZone(ZoneOffset.UTC)
        .format(androidBuildInstant)
val androidBuiltAtUtc = System.getenv("AEROBAG_BUILT_AT_UTC")
    ?: DateTimeFormatter.ISO_INSTANT.format(androidBuildInstant)
val androidGitCommit = System.getenv("AEROBAG_GIT_COMMIT")
    ?: gitOutput("rev-parse", "HEAD")
    ?: "unknown"
val androidShortCommit = System.getenv("AEROBAG_SHORT_COMMIT")
    ?: gitOutput("rev-parse", "--short=8", "HEAD")
    ?: if (androidGitCommit == "unknown") "unknown" else androidGitCommit.take(8)
val androidBuildDirty = System.getenv("AEROBAG_BUILD_DIRTY")
    ?.let { it.lowercase() in setOf("1", "true", "yes", "on") }
    ?: ((gitOutput("status", "--porcelain") ?: "").isNotEmpty())
val androidBuildId = androidShortCommit + if (androidBuildDirty) ".dirty" else ""
val defaultAndroidVersionName = "0.1.$androidBuildStampUtc+$androidBuildId"
val androidVersionCode = readIntegerBuildConfig(
    "ANDROID_VERSION_CODE",
    (androidBuildInstant.epochSecond / 60).toInt(),
)
val androidVersionName = System.getenv("ANDROID_VERSION_NAME")
    ?: readInstanceConfigValue("ANDROID_VERSION_NAME")
    ?: System.getenv("AEROBAG_VERSION_NAME")
    ?: defaultAndroidVersionName
val androidSigningKeystore = File(readRequiredBuildConfig("AEROBAG_ANDROID_KEYSTORE"))
val androidSigningKeystorePassword = readRequiredBuildConfig("AEROBAG_ANDROID_KEYSTORE_PASSWORD")
val androidSigningKeyAlias = readRequiredBuildConfig("AEROBAG_ANDROID_KEY_ALIAS")
val androidSigningKeyPassword = readRequiredBuildConfig("AEROBAG_ANDROID_KEY_PASSWORD")
val androidBuildRustRelease = readBooleanBuildConfig("ANDROID_BUILD_RUST_RELEASE", false)
val androidBuildNativeLibraries = readBooleanBuildConfig("ANDROID_BUILD_NATIVE_LIBRARIES", true)
val androidE2eEnabled = readBooleanBuildConfig("AEROBAG_E2E_ENABLED", false)
val receiverSimulatorEnabled = readBooleanBuildConfig("ANDROID_RECEIVER_SIMULATOR", false)
gradle.taskGraph.whenReady {
    if (receiverSimulatorEnabled && allTasks.any { it.name.contains("Release", ignoreCase = true) }) {
        throw GradleException("Receiver simulator is only allowed in development debug APKs, never release builds")
    }
}
val androidRustProfileArgs = if (androidBuildRustRelease) listOf("--release") else emptyList()
val androidRustProfileDir = if (androidBuildRustRelease) "release" else "debug"
val androidRust16KbPageSizeRustFlags = listOf(
    "-Clink-arg=-Wl,-z,max-page-size=16384",
)
val androidTargetAbiFilters = readStringListBuildConfig("ANDROID_TARGET_ABIS")
val enabledRustAndroidTargets = androidTargetAbiFilters
    ?.let { requestedAbis ->
        val knownAbis = rustAndroidTargets.map { it.abi }.toSet()
        val unknownAbis = requestedAbis.filter { it !in knownAbis }
        if (unknownAbis.isNotEmpty()) {
            throw IllegalArgumentException("ANDROID_TARGET_ABIS contains unsupported Rust ABI(s): ${unknownAbis.joinToString(", ")}")
        }
        rustAndroidTargets.filter { it.abi in requestedAbis }
    }
    ?: rustAndroidTargets
if (enabledRustAndroidTargets.isEmpty()) {
    throw IllegalArgumentException("ANDROID_TARGET_ABIS did not select any Rust Android targets")
}
fun rustFlagsForAndroidTarget(target: RustAndroidTarget): String {
    val envKey = "CARGO_TARGET_${target.envPrefix}_RUSTFLAGS"
    val existingFlags = System.getenv(envKey)?.trim()?.takeIf { it.isNotEmpty() }
    return (listOfNotNull(existingFlags) + androidRust16KbPageSizeRustFlags).joinToString(" ")
}
val artifactReadPathConfigFile = repoRoot.resolve(".aerobag-artifact-read-path")
val configuredArtifactRoot = artifactReadPathConfigFile.readText().trim()
val defaultArtifactRoot =
    if (File(configuredArtifactRoot).isAbsolute) {
        File(configuredArtifactRoot)
    } else {
        repoRoot.resolve(configuredArtifactRoot)
    }
val artifactRoot = File(
    System.getenv("AEROBAG_ARTIFACT_READ_PATH")
        ?: defaultArtifactRoot.absolutePath,
)

val uiThemeFile = file("../../shared-fixtures/ui-theme.json")
val generatedSymbolSourceDir = layout.buildDirectory.dir("generated/aerobagSymbols/kotlin")
val generatedWireSourceDir = layout.buildDirectory.dir("generated/aerobagWire/kotlin")
val generatedCanonicalResourcesDir = layout.buildDirectory.dir("generated/aerobagCanonicalResources/res")
val canonicalIconsDir = repoRoot.resolve("ui/icons/icons")
val canonicalHomePageBackdropFile = repoRoot.resolve("ui/icons/backdrops/home-page-backdrop.jpg")

fun linkOrCopy(source: File, target: File) {
    target.parentFile.mkdirs()
    Files.deleteIfExists(target.toPath())
    try {
        Files.createLink(target.toPath(), source.toPath())
    } catch (_: Exception) {
        Files.copy(source.toPath(), target.toPath(), StandardCopyOption.REPLACE_EXISTING)
    }
}

val copyRustLibraries = if (androidBuildNativeLibraries) {
    enabledRustAndroidTargets.map { target ->
        val linker = "$ndkToolchainBin/${target.linkerPrefix}21-clang"
        val buildTask = tasks.register<Exec>("buildRust${target.abi.replace("-", "").replace("_", "")}Android") {
            workingDir = rustProjectDir
            environment("CARGO_HOME", cargoHome)
            environment("RUSTUP_HOME", rustupHome)
            environment("RUSTC", rustcBinary)
            environment("CARGO_TARGET_DIR", rustTargetDir.absolutePath)
            environment("CARGO_TARGET_${target.envPrefix}_LINKER", linker)
            environment("CC_${target.rustTriple.replace("-", "_")}", linker)
            environment("CC_${target.rustTriple}", linker)
            environment("CXX_${target.rustTriple.replace("-", "_")}", linker.replace("clang", "clang++"))
            environment("AR_${target.rustTriple.replace("-", "_")}", rustArchiver)
            environment("CARGO_TARGET_${target.envPrefix}_RUSTFLAGS", rustFlagsForAndroidTarget(target))
            environment("ANDROID_NDK_ROOT", ndkRoot)
            environment("NDK_HOME", ndkRoot)
            val features = buildList {
                if (androidE2eEnabled) add("cloud-format-test")
                if (receiverSimulatorEnabled) add("receiver-simulator")
            }
            val featureArgs = if (features.isEmpty()) emptyList() else listOf("--features", features.joinToString(","))
            commandLine(listOf(cargoBinary, "build", "-p", "app-ffi", "--target", target.rustTriple) + androidRustProfileArgs + featureArgs)
        }
        tasks.register<Copy>("copyRust${target.abi.replace("-", "").replace("_", "")}Library") {
            dependsOn(buildTask)
            from(File(rustTargetDir, "${target.rustTriple}/$androidRustProfileDir/libapp_ffi.so"))
            into(rustJniLibsDir.map { it.dir(target.abi) })
            rename { "libapp_ffi.so" }
        }
    }
} else {
    emptyList()
}

val stageCanonicalAndroidAssets by tasks.registering {
    outputs.dir(generatedPrototypeAssetsDir)
    outputs.upToDateWhen { false }
    doFirst {
        delete(generatedPrototypeAssetsDir.get().asFile)
    }
    doLast {
        val assetRoot = generatedPrototypeAssetsDir.get().asFile
        val fixturesDir = assetRoot.resolve("fixtures")
        fixturesDir.mkdirs()
        linkOrCopy(uiThemeFile, fixturesDir.resolve("ui-theme.json"))
        fixturesDir.resolve("android-dev-server-base-url.txt").writeText(androidDevServerBaseUrl)
        fixturesDir.resolve("android-package-source-base-url.txt").writeText(androidPackageSourceBaseUrl)
        fixturesDir.resolve("android-live-feed-source-base-url.txt").writeText(androidLiveFeedSourceBaseUrl)
        fixturesDir.resolve("android-cloud-server-base-url.txt").writeText(androidCloudServerBaseUrl)
    }
}

val stageCanonicalAndroidResources by tasks.registering {
    inputs.dir(canonicalIconsDir)
    inputs.file(canonicalHomePageBackdropFile)
    outputs.dir(generatedCanonicalResourcesDir)
    doFirst {
        delete(generatedCanonicalResourcesDir.get().asFile)
    }
    doLast {
        val drawableDir = generatedCanonicalResourcesDir.get().asFile.resolve("drawable-nodpi")
        canonicalIconsDir.listFiles { file -> file.isFile && file.extension in setOf("png", "jpg") }
            .orEmpty()
            .forEach { icon ->
                linkOrCopy(icon, drawableDir.resolve(icon.name.replace('-', '_')))
            }
        linkOrCopy(canonicalHomePageBackdropFile, drawableDir.resolve("home_page_backdrop.jpg"))
    }
}

val generateSharedNavSymbols by tasks.registering(Exec::class) {
    workingDir = repoRoot
    inputs.file(repoRoot.resolve("ui/shared-symbols/nav-symbols.json"))
    inputs.file(repoRoot.resolve("tools/generate-nav-symbols.mjs"))
    outputs.dir(generatedSymbolSourceDir)
    commandLine(
        "node",
        repoRoot.resolve("tools/generate-nav-symbols.mjs").absolutePath,
        "--android-out",
        generatedSymbolSourceDir.get().asFile.resolve("org/aerobag/app/generated").absolutePath,
        "--web-out",
        repoRoot.resolve("ui/web-app/src/generated/navSymbols.ts").absolutePath,
    )
}

val generateCoreUiContractSchemas by tasks.registering(Exec::class) {
    workingDir = rustProjectDir
    environment("CARGO_HOME", cargoHome)
    environment("RUSTUP_HOME", rustupHome)
    environment("RUSTC", rustcBinary)
    environment("CARGO_TARGET_DIR", rustTargetDir.absolutePath)
    inputs.dir(rustProjectDir.resolve("crates/app-ui-contracts/src"))
    inputs.file(rustProjectDir.resolve("crates/app-ui-contracts/Cargo.toml"))
    outputs.dir(rustProjectDir.resolve("schemas"))
    commandLine(
        cargoBinary,
        "run",
        "-p",
        "app-ui-contracts",
        "--features",
        "schema",
        "--bin",
        "generate-ui-contract-schemas",
    )
}

val generateSharedWireTypes by tasks.registering(Exec::class) {
    dependsOn(generateCoreUiContractSchemas)
    workingDir = repoRoot
    inputs.file(repoRoot.resolve("ui/core-rust/schemas/nexrad-overlay-wire.schema.json"))
    inputs.file(repoRoot.resolve("ui/core-rust/schemas/cloud-wire.schema.json"))
    inputs.file(repoRoot.resolve("tools/generate-ui-wire-types.mjs"))
    inputs.file(repoRoot.resolve("ui/core-rust/schemas/home-page-wire.schema.json"))
    inputs.file(repoRoot.resolve("ui/core-rust/schemas/nav-query-wire.schema.json"))
    inputs.file(repoRoot.resolve("ui/core-rust/schemas/session-page-wire.schema.json"))
    inputs.file(repoRoot.resolve("ui/core-rust/schemas/session-update-wire.schema.json"))
    inputs.file(repoRoot.resolve("ui/core-rust/schemas/session-work-wire.schema.json"))
    inputs.file(repoRoot.resolve("ui/core-rust/crates/app-ui-contracts/tests/goldens/session-update-conformance.json"))
    inputs.file(repoRoot.resolve("ui/core-rust/crates/app-ui-contracts/tests/goldens/ui-geometry-conformance.json"))
    outputs.dir(generatedWireSourceDir)
    outputs.file(repoRoot.resolve("ui/web-app/src/generated/nexradOverlayWire.ts"))
    outputs.file(repoRoot.resolve("ui/web-app/src/generated/cloudWire.ts"))
    outputs.file(repoRoot.resolve("ui/web-app/src/generated/homePageWire.ts"))
    outputs.file(repoRoot.resolve("ui/web-app/src/generated/navQueryWire.ts"))
    outputs.file(repoRoot.resolve("ui/web-app/src/generated/sessionPageWire.ts"))
    outputs.file(repoRoot.resolve("ui/web-app/src/generated/sessionUpdateWire.ts"))
    outputs.file(repoRoot.resolve("ui/web-app/src/generated/sessionWorkWire.ts"))
    outputs.file(repoRoot.resolve("ui/web-app/src/generated/sessionUpdateConformance.json"))
    outputs.file(repoRoot.resolve("ui/web-app/src/generated/uiGeometryConformance.json"))
    commandLine(
        "node",
        repoRoot.resolve("tools/generate-ui-wire-types.mjs").absolutePath,
        "--android-out",
        generatedWireSourceDir.get().asFile.resolve("org/aerobag/app/generated").absolutePath,
        "--web-out",
        repoRoot.resolve("ui/web-app/src/generated/nexradOverlayWire.ts").absolutePath,
    )
}

// Robolectric 4.16's instrumented jars for the SDKs used by @Config in our
// tests. Resolve them through Gradle's repositories/cache before starting the
// test JVM, instead of letting every test class download from Maven at runtime.
// Each SDK needs its own configuration: Gradle would otherwise select only the
// newest version of the same android-all-instrumented module.
val robolectricSdkConfigurations = mapOf(
    28 to "9-robolectric-4913185-2-i7",
    34 to "14-robolectric-10818077-i7",
).map { (sdk, version) ->
    configurations.create("robolectricSdk$sdk") {
        isCanBeConsumed = false
        isCanBeResolved = true
        isTransitive = false
    }.also { dependencies.add(it.name, "org.robolectric:android-all-instrumented:$version") }
}
val robolectricSdkDirectory = layout.buildDirectory.dir("robolectric-sdks")
val prepareRobolectricSdks = tasks.register<Sync>("prepareRobolectricSdks") {
    from(robolectricSdkConfigurations)
    into(robolectricSdkDirectory)
}

android {
    namespace = "org.aerobag.app"
    compileSdk = 35
    testBuildType = "release"

    defaultConfig {
        applicationId = "org.aerobag.app"
        minSdk = 26
        targetSdk = 34
        versionCode = androidVersionCode
        versionName = androidVersionName
        buildConfigField("String", "AEROBAG_BUILT_AT_UTC", buildConfigStringLiteral(androidBuiltAtUtc))
        buildConfigField("String", "AEROBAG_GIT_COMMIT", buildConfigStringLiteral(androidGitCommit))
        buildConfigField("boolean", "AEROBAG_BUILD_DIRTY", androidBuildDirty.toString())
        buildConfigField("boolean", "AEROBAG_E2E_ENABLED", androidE2eEnabled.toString())
        buildConfigField("String", "AEROBAG_SERVICE_BULLETIN_URLS", buildConfigStringLiteral(serviceBulletinUrls.joinToString(",")))
        manifestPlaceholders["e2eProjectionProviderEnabled"] = androidE2eEnabled.toString()

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        vectorDrawables {
            useSupportLibrary = true
        }
        if (androidTargetAbiFilters != null) {
            ndk {
                abiFilters += androidTargetAbiFilters
            }
        }
    }

    signingConfigs {
        create("aerobag") {
            storeFile = androidSigningKeystore
            storePassword = androidSigningKeystorePassword
            keyAlias = androidSigningKeyAlias
            keyPassword = androidSigningKeyPassword
        }
    }

    buildTypes {
        debug {
            signingConfig = signingConfigs.getByName("aerobag")
        }
        release {
            signingConfig = signingConfigs.getByName("aerobag")
            isDebuggable = androidE2eEnabled
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    buildFeatures {
        buildConfig = true
        compose = true
    }
    testOptions {
        unitTests.isIncludeAndroidResources = true
        unitTests.all {
            it.dependsOn(prepareRobolectricSdks)
            it.systemProperty("robolectric.dependency.dir", robolectricSdkDirectory.get().asFile.absolutePath)
        }
    }
    androidResources {
        noCompress += listOf("webp", "png", "db")
    }
    sourceSets.getByName("main").jniLibs.setSrcDirs(listOf(rustJniLibsDir))
    sourceSets.getByName("main").assets.setSrcDirs(listOf(generatedPrototypeAssetsDir))
    sourceSets.getByName("main").res.srcDir(generatedCanonicalResourcesDir)
    sourceSets.getByName("main").java.srcDir(generatedSymbolSourceDir)
    sourceSets.getByName("main").java.srcDir(generatedWireSourceDir)
    // Exercise the real journey driver under Robolectric without shipping it in the app.
    sourceSets.getByName("test").java.srcDir("src/androidTest/java")
    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

tasks.named("preBuild") {
    dependsOn(copyRustLibraries)
    dependsOn(stageCanonicalAndroidAssets)
    dependsOn(stageCanonicalAndroidResources)
    dependsOn(generateSharedNavSymbols)
    dependsOn(generateSharedWireTypes)
}

dependencies {
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.core:core-location-altitude:1.0.0")
    implementation("androidx.activity:activity-compose:1.9.2")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.6")
    implementation("androidx.work:work-runtime-ktx:2.9.1")
    implementation("androidx.compose.ui:ui:1.8.3")
    implementation("androidx.compose.ui:ui-tooling-preview:1.8.3")
    implementation("androidx.compose.foundation:foundation:1.8.3")
    implementation("androidx.compose.material3:material3:1.3.0")
    implementation("com.google.android.material:material:1.12.0")
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    implementation("com.google.android.gms:play-services-location:21.3.0")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.16")
    testImplementation("androidx.compose.ui:ui-test-junit4:1.8.3")

    androidTestImplementation("androidx.test:runner:1.6.2")
    androidTestImplementation("androidx.test.ext:junit:1.2.1")

    debugImplementation("androidx.compose.ui:ui-tooling:1.8.3")
    debugImplementation("androidx.compose.ui:ui-test-manifest:1.8.3")
}
