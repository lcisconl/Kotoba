package app.kotoba.client

import android.content.res.Configuration
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import app.kotoba.client.ui.AppRoot

/**
 * The single activity. Like the Expo app it is portrait-only and handles orientation, size and
 * light/dark (uiMode) changes itself (manifest configChanges), so a running review session and
 * other screen state survive them.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val app = application as KotobaApp
        setContent { AppRoot(app.model, app.audio) }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        // Re-pick the light / dark system bar icons after a uiMode change.
        enableEdgeToEdge()
    }
}
