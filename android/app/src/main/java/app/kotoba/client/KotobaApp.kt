package app.kotoba.client

import android.app.Application
import android.os.Build
import app.kotoba.core.CoreConfig
import app.kotoba.core.KotobaCore

/** Process entry point: owns the single [KotobaCore] instance shared by all screens. */
class KotobaApp : Application() {
    lateinit var core: KotobaCore
        private set

    override fun onCreate() {
        super.onCreate()
        core = KotobaCore(
            CoreConfig(
                dataDir = filesDir.absolutePath,
                deviceName = "${Build.MANUFACTURER} ${Build.MODEL} (Android ${Build.VERSION.RELEASE})",
                platform = "android",
            ),
        )
    }
}
