package app.kotoba.client.ui

import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.AccountCircle
import androidx.compose.material.icons.filled.Book
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.ViewAgenda
import androidx.compose.material.icons.outlined.AccountCircle
import androidx.compose.material.icons.outlined.Book
import androidx.compose.material.icons.outlined.Layers
import androidx.compose.material.icons.outlined.ViewAgenda
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.CenterAlignedTopAppBar
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import app.kotoba.client.AppModel
import app.kotoba.client.AudioPlayer
import app.kotoba.client.ui.components.AppHandles
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.screens.AboutScreen
import app.kotoba.client.ui.screens.AdminScreen
import app.kotoba.client.ui.screens.GrammarScreen
import app.kotoba.client.ui.screens.ImportImageScreen
import app.kotoba.client.ui.screens.ImportTextScreen
import app.kotoba.client.ui.screens.ImportWorkScreen
import app.kotoba.client.ui.screens.WorkScreen
import app.kotoba.client.ui.screens.LevelWordsScreen
import app.kotoba.client.ui.screens.LevelsScreen
import app.kotoba.client.ui.screens.LibraryTab
import app.kotoba.client.ui.screens.LoginScreen
import app.kotoba.client.ui.screens.MeTab
import app.kotoba.client.ui.screens.ReadingTab
import app.kotoba.client.ui.screens.ReviewSessionScreen
import app.kotoba.client.ui.screens.ReviewTab
import app.kotoba.client.ui.screens.SessionsScreen
import app.kotoba.client.ui.screens.SettingsScreen
import app.kotoba.client.ui.screens.SourceScreen
import app.kotoba.client.ui.screens.StatsScreen
import app.kotoba.client.ui.screens.WordScreen
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.KotobaTheme
import app.kotoba.core.CardFilter
import app.kotoba.core.JlptLevel
import app.kotoba.core.SessionStatus
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Root: splash while bootstrapping, login when signed out, else the app. */
@Composable
fun AppRoot(model: AppModel, audio: AudioPlayer) {
    KotobaTheme {
        val ready by model.ready.collectAsState()
        val session by model.session.collectAsState()
        Box(Modifier.fillMaxSize().background(Kotoba.colors.background)) {
            when {
                !ready -> CircularProgressIndicator(Modifier.align(Alignment.Center))
                session.status == SessionStatus.SIGNED_OUT -> LoginScreen(model)
                else -> MainNav(model, audio)
            }
        }
    }
}

private data class TabSpec(val title: String, val icon: ImageVector, val selectedIcon: ImageVector)

private val TABS = listOf(
    TabSpec(Zh.Tabs.reading, Icons.Outlined.Book, Icons.Filled.Book),
    TabSpec(Zh.Tabs.library, Icons.Outlined.ViewAgenda, Icons.Filled.ViewAgenda),
    TabSpec(Zh.Tabs.review, Icons.Outlined.Layers, Icons.Filled.Layers),
    TabSpec(Zh.Tabs.me, Icons.Outlined.AccountCircle, Icons.Filled.AccountCircle),
)

@Composable
private fun MainNav(model: AppModel, audio: AudioPlayer) {
    val nav = rememberNavController()
    val snackbar = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val handles = remember(nav) {
        AppHandles(model, audio, nav) { msg -> scope.launch { snackbar.showSnackbar(msg) } }
    }
    CompositionLocalProvider(LocalApp provides handles) {
        Box(Modifier.fillMaxSize()) {
            NavHost(
                nav, "main",
                enterTransition = { fadeIn() }, exitTransition = { fadeOut() },
                popEnterTransition = { EnterTransition.None }, popExitTransition = { ExitTransition.None },
            ) {
                composable("main") { Tabs() }
                composable("import/text?url={url}", listOf(navArgument("url") { type = NavType.BoolType; defaultValue = false })) {
                    ImportTextScreen(it.arguments?.getBoolean("url") ?: false)
                }
                composable("import/image") { ImportImageScreen() }
                composable("import/work?paste={paste}", listOf(navArgument("paste") { type = NavType.BoolType; defaultValue = false })) {
                    ImportWorkScreen(it.arguments?.getBoolean("paste") ?: false)
                }
                composable("work/{id}", listOf(navArgument("id") { type = NavType.LongType })) { WorkScreen(it.arguments!!.getLong("id")) }
                composable("source/{id}", listOf(navArgument("id") { type = NavType.LongType })) { SourceScreen(it.arguments!!.getLong("id")) }
                composable("word/{id}", listOf(navArgument("id") { type = NavType.LongType })) { WordScreen(it.arguments!!.getLong("id")) }
                composable("grammar/{id}", listOf(navArgument("id") { type = NavType.LongType })) { GrammarScreen(it.arguments!!.getLong("id")) }
                composable("levels") { LevelsScreen() }
                composable("levels/{level}?mode={mode}", listOf(navArgument("level") { type = NavType.StringType }, navArgument("mode") { type = NavType.StringType; nullable = true; defaultValue = null })) {
                    val level = runCatching { JlptLevel.valueOf(it.arguments!!.getString("level")!!) }.getOrNull()
                    LevelWordsScreen(level, it.arguments?.getString("mode"))
                }
                composable("review/session") { ReviewSessionScreen() }
                composable("stats") { StatsScreen() }
                composable("settings") { SettingsScreen() }
                composable("sessions") { SessionsScreen() }
                composable("admin") { AdminScreen() }
                composable("about") { AboutScreen() }
            }
            SnackbarHost(snackbar, Modifier.align(Alignment.BottomCenter).padding(bottom = androidx.compose.ui.unit.Dp(88f)))
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Tabs() {
    val app = LocalApp.current
    val c = Kotoba.colors
    var tab by rememberSaveable { mutableIntStateOf(0) }
    val reviewTick by app.model.reviewTick.collectAsState()
    val settings by app.model.settings.collectAsState()
    var todo by remember { mutableIntStateOf(0) }
    // Expo useLocalReviewCounts keys on the daily new limits too: a change in settings updates the badge at once.
    LaunchedEffect(reviewTick, settings.dailyNewLimit, settings.dailyNewGrammarLimit) {
        while (true) {
            todo = try {
                app.core.reviewOverview(CardFilter(null, null, null, null, null, null, null)).allCounts.let { it.dueCount + it.newCount }
            } catch (_: Exception) {
                todo
            }
            delay(60_000)
        }
    }
    Scaffold(
        containerColor = c.background,
        topBar = {
            CenterAlignedTopAppBar(
                title = { Text(TABS[tab].title, fontWeight = FontWeight.SemiBold) },
                colors = TopAppBarDefaults.centerAlignedTopAppBarColors(containerColor = c.surface, titleContentColor = c.text),
            )
        },
        bottomBar = {
            NavigationBar(containerColor = c.tabBar) {
                TABS.forEachIndexed { i, spec ->
                    NavigationBarItem(
                        selected = tab == i,
                        onClick = { tab = i },
                        icon = {
                            BadgedBox(badge = {
                                if (i == 2 && todo > 0) Badge(containerColor = c.danger) { Text(if (todo > 99) "99+" else todo.toString()) }
                            }) { Icon(if (tab == i) spec.selectedIcon else spec.icon, spec.title) }
                        },
                        label = { Text(spec.title) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = c.primary, selectedTextColor = c.primary, indicatorColor = c.primaryMuted,
                            unselectedIconColor = c.textMuted, unselectedTextColor = c.textMuted,
                        ),
                    )
                }
            }
        },
    ) { padding ->
        // Each tab keeps its saveable state (search text, scroll position…) while another is shown.
        val tabStates = rememberSaveableStateHolder()
        Box(Modifier.padding(padding).fillMaxSize()) {
            tabStates.SaveableStateProvider(tab) {
                when (tab) {
                    0 -> ReadingTab()
                    1 -> LibraryTab()
                    2 -> ReviewTab()
                    else -> MeTab()
                }
            }
        }
    }
}

/** Top bar with a back arrow for pushed screens. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun BackTopBar(title: String, actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {}) {
    val app = LocalApp.current
    val c = Kotoba.colors
    TopAppBar(
        title = { Text(title, fontWeight = FontWeight.SemiBold, maxLines = 1) },
        navigationIcon = { IconButton({ app.nav.popBackStack() }) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "返回") } },
        actions = actions,
        colors = TopAppBarDefaults.topAppBarColors(containerColor = c.surface, titleContentColor = c.text),
    )
}
