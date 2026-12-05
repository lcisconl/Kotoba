import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.roborazzi)
}

// ---------------------------------------------------------------------------------------------
// Rust core: cargo-ndk builds libkotoba_core.so per ABI, uniffi-bindgen generates the Kotlin API.
// Both are wired in as generated sources, so `./gradlew assembleDebug` is all that is needed.
// ---------------------------------------------------------------------------------------------

/** Builds the Rust core for the requested Android ABIs with cargo-ndk. */
abstract class CargoNdkBuild : DefaultTask() {
    @get:Inject abstract val execOps: ExecOperations

    @get:InputFiles @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Input abstract val abis: ListProperty<String>
    @get:Input abstract val profile: Property<String>
    @get:Input abstract val minSdk: Property<Int>
    @get:Internal abstract val coreDir: DirectoryProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        val args = mutableListOf("ndk")
        abis.get().forEach { args += listOf("-t", it) }
        args += listOf("-P", minSdk.get().toString(), "-o", out.absolutePath, "build", "-p", "kotoba-core")
        if (profile.get() == "release") args += "--release"
        execOps.exec {
            workingDir = coreDir.get().asFile
            executable = "cargo"
            args(args)
        }
    }
}

/** Generates the Kotlin bindings from the built library (metadata is read from the .so). */
abstract class UniffiKotlin : DefaultTask() {
    @get:Inject abstract val execOps: ExecOperations

    @get:InputDirectory @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val jniLibs: DirectoryProperty

    @get:InputFile @get:PathSensitive(PathSensitivity.NONE)
    abstract val uniffiToml: RegularFileProperty

    @get:Internal abstract val coreDir: DirectoryProperty
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        val lib = jniLibs.get().asFile.walkTopDown().first { it.name == "libkotoba_core.so" }
        execOps.exec {
            workingDir = coreDir.get().asFile
            executable = "cargo"
            args(
                "run", "-q", "-p", "uniffi-bindgen", "--", "generate",
                "--library", lib.absolutePath,
                "--language", "kotlin", "--no-format",
                "--out-dir", out.absolutePath,
            )
        }
    }
}

val rustCoreDir = rootProject.layout.projectDirectory.dir("../core")
val rustAbis = providers.gradleProperty("kotoba.rustAbis").map { it.split(",").map(String::trim) }
val rustProfile = providers.gradleProperty("kotoba.rustProfile").orElse("release")

val cargoNdkBuild = tasks.register<CargoNdkBuild>("cargoNdkBuild") {
    group = "rust"
    description = "Builds libkotoba_core.so for ${rustAbis.get()}"
    coreDir.set(rustCoreDir)
    sources.from(
        rustCoreDir.dir("kotoba-core/src"),
        rustCoreDir.file("kotoba-core/Cargo.toml"),
        rustCoreDir.file("Cargo.toml"),
        rustCoreDir.file("Cargo.lock"),
    )
    abis.set(rustAbis)
    profile.set(rustProfile)
    minSdk.set(26)
    outputDir.set(layout.buildDirectory.dir("rust/jniLibs"))
}

val uniffiKotlin = tasks.register<UniffiKotlin>("uniffiKotlin") {
    group = "rust"
    description = "Generates Kotlin bindings for the Rust core"
    coreDir.set(rustCoreDir)
    jniLibs.set(cargoNdkBuild.flatMap { it.outputDir })
    uniffiToml.set(rustCoreDir.file("kotoba-core/uniffi.toml"))
    outputDir.set(layout.buildDirectory.dir("generated/uniffi/kotlin"))
}

android {
    namespace = "app.kotoba.client"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        applicationId = "app.kotoba.client"
        minSdk = 26
        targetSdk = 36
        // The release workflow passes -Pkotoba.versionName=<tag without v> -Pkotoba.versionCode=<run number>.
        versionCode = providers.gradleProperty("kotoba.versionCode").map(String::toInt).getOrElse(1)
        versionName = providers.gradleProperty("kotoba.versionName").getOrElse("0.1.0")
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    // Release signing: when KOTOBA_KEYSTORE (path) and its passwords are set (the release
    // workflow decodes a repository secret into a file), releases are signed with that stable
    // key so installed apps can be upgraded. Otherwise the debug key is used (local builds).
    val releaseKeystore = providers.environmentVariable("KOTOBA_KEYSTORE").orNull
    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = providers.environmentVariable("KOTOBA_KEYSTORE_PASSWORD").get()
                keyAlias = providers.environmentVariable("KOTOBA_KEY_ALIAS").get()
                keyPassword = providers.environmentVariable("KOTOBA_KEY_PASSWORD").get()
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    testOptions {
        unitTests {
            isIncludeAndroidResources = true
        }
    }

    packaging {
        resources.excludes += "/META-INF/{AL2.0,LGPL2.1}"
    }
}

androidComponents {
    onVariants { variant ->
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoNdkBuild, CargoNdkBuild::outputDir)
        variant.sources.kotlin?.addGeneratedSourceDirectory(uniffiKotlin, UniffiKotlin::outputDir)
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.process)
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.graphics)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.compose.material3)
    implementation(libs.compose.material.icons)
    implementation(libs.kotlinx.coroutines.android)
    implementation("${libs.jna.get()}@aar")

    debugImplementation(libs.compose.ui.tooling)
    debugImplementation(libs.compose.ui.test.manifest)

    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.robolectric)
    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.compose.ui.test.junit4)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.compose)
    testImplementation(libs.roborazzi.junit.rule)

    androidTestImplementation(libs.androidx.junit)
    androidTestImplementation(libs.androidx.espresso)
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test.junit4)
}
