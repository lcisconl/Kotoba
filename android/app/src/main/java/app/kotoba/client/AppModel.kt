package app.kotoba.client

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.util.Log
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ProcessLifecycleOwner
import app.kotoba.core.CoreEvent
import app.kotoba.core.CoreListener
import app.kotoba.core.KotobaCore
import app.kotoba.core.SessionState
import app.kotoba.core.SyncStatus
import app.kotoba.core.UserSettings
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

/**
 * App-wide state fed by the core's [CoreEvent]s: session, settings, sync status and two
 * "ticks" that screens observe to reload review counts and library lists. Also runs the
 * automatic sync triggers of the Expo app (foreground, connectivity back, every 10 minutes).
 */
class AppModel(val core: KotobaCore, context: Context) : CoreListener {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private val _ready = MutableStateFlow(false)
    val ready: StateFlow<Boolean> = _ready.asStateFlow()
    private val _session = MutableStateFlow(core.sessionState())
    val session: StateFlow<SessionState> = _session.asStateFlow()
    private val _settings = MutableStateFlow(core.settings())
    val settings: StateFlow<UserSettings> = _settings.asStateFlow()
    private val _sync = MutableStateFlow(core.syncStatus())
    val sync: StateFlow<SyncStatus> = _sync.asStateFlow()
    private val _reviewTick = MutableStateFlow(0)
    /** Increments when local review data changed (reload counts). */
    val reviewTick: StateFlow<Int> = _reviewTick.asStateFlow()
    private val _libraryTick = MutableStateFlow(0)
    /** Increments when words / grammar / sources changed (reload lists). */
    val libraryTick: StateFlow<Int> = _libraryTick.asStateFlow()

    private var ticker: Job? = null

    init {
        core.setListener(this)
        scope.launch {
            try {
                core.bootstrap()
            } catch (e: Exception) {
                Log.w(TAG, "bootstrap failed", e)
            }
            _session.value = core.sessionState()
            _settings.value = core.settings()
            _sync.value = core.syncStatus()
            _ready.value = true
        }
        ProcessLifecycleOwner.get().lifecycle.addObserver(object : DefaultLifecycleObserver {
            override fun onStart(owner: LifecycleOwner) {
                autoSync()
                ticker?.cancel()
                ticker = scope.launch {
                    while (isActive) {
                        delay(AUTO_SYNC_INTERVAL_MS)
                        autoSync()
                    }
                }
            }

            override fun onStop(owner: LifecycleOwner) {
                ticker?.cancel()
            }
        })
        val cm = context.getSystemService(ConnectivityManager::class.java)
        cm?.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                autoSync()
            }
        })
    }

    override fun onEvent(event: CoreEvent) {
        when (event) {
            is CoreEvent.SessionChanged -> {
                _session.value = event.state
                _settings.value = core.settings()
            }
            is CoreEvent.SettingsChanged -> _settings.value = event.settings
            is CoreEvent.SyncStatusChanged -> _sync.value = event.status
            CoreEvent.ReviewDataChanged -> _reviewTick.update { it + 1 }
            CoreEvent.LibraryChanged -> _libraryTick.update { it + 1 }
        }
    }

    fun autoSync() {
        if (_session.value.status != app.kotoba.core.SessionStatus.SIGNED_IN) return
        scope.launch {
            try {
                core.maybeAutoSync()
            } catch (e: Exception) {
                Log.w(TAG, "auto sync failed", e)
            }
        }
    }

    fun syncNow(full: Boolean = false) {
        scope.launch {
            try {
                core.syncNow(full)
            } catch (e: Exception) {
                Log.w(TAG, "sync failed", e)
            }
        }
    }

    /** Settings changed through a screen: publish at once (the core reverts on failure). */
    fun refreshSettings() {
        _settings.value = core.settings()
    }

    private companion object {
        const val TAG = "KotobaApp"
        const val AUTO_SYNC_INTERVAL_MS = 10 * 60_000L
    }
}
