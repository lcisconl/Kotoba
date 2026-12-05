package app.kotoba.client.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.DoneAll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Scaffold
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import org.json.JSONObject
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.ui.BackTopBar
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.Body
import app.kotoba.client.ui.components.ButtonSize
import app.kotoba.client.ui.components.ButtonVariant
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.ConfirmHost
import app.kotoba.client.ui.components.ConfirmRequest
import app.kotoba.client.ui.components.EmptyState
import app.kotoba.client.ui.components.ErrorView
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.LevelBadge
import app.kotoba.client.ui.components.LoadingView
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.RubyWord
import app.kotoba.client.ui.components.Segmented
import app.kotoba.client.ui.components.SurfaceCard
import app.kotoba.client.ui.components.rememberAsync
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Radius
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.AddGrammar
import app.kotoba.core.GrammarListItem
import app.kotoba.core.GrammarQuery
import app.kotoba.core.GrammarStatusFilter
import app.kotoba.core.JlptLevel
import app.kotoba.core.LevelProgress
import app.kotoba.core.LevelWord
import app.kotoba.core.LevelWordsQuery
import app.kotoba.core.LevelWordsStatus
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** JLPT N5..N1: total words vs in my library vs known; tap a level to browse it. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LevelsScreen() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val settings by app.model.settings.collectAsState()
    val libraryTick by app.model.libraryTick.collectAsState()
    val progress = rememberAsync(libraryTick) { app.core.levelProgress() }
    Scaffold(containerColor = c.background, topBar = { BackTopBar(Zh.Screens.levels) }) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            val list = progress.data
            when {
                list == null && progress.error != null -> ErrorView(progress.error!!, { progress.reload() })
                list == null -> LoadingView()
                else -> PullToRefreshBox(progress.refreshing, { progress.refresh() }, Modifier.fillMaxSize()) {
                    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(Space.lg), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        item { Body(Zh.Lib.levelsIntro, color = c.textSecondary) }
                        items(list, key = { it.level.name }) { p -> LevelCard(p, settings.myLevel == p.level) }
                    }
                }
            }
        }
    }
}

@Composable
private fun ProgressBar(known: Int, inLibrary: Int, total: Int, height: Int) {
    val c = Kotoba.colors
    val t = maxOf(1, total).toFloat()
    Row(Modifier.fillMaxWidth().height(height.dp).clip(RoundedCornerShape(4.dp)).background(c.surfaceAlt)) {
        if (known > 0) Box(Modifier.weight(known / t).fillMaxHeight().background(c.success))
        val lib = maxOf(inLibrary - known, 0)
        if (lib > 0) Box(Modifier.weight(lib / t).fillMaxHeight().background(c.token.learningUnderline))
        val rest = t - known - lib
        if (rest > 0) Box(Modifier.weight(rest / t).fillMaxHeight())
    }
}

@Composable
private fun LevelCard(p: LevelProgress, mine: Boolean) {
    val app = LocalApp.current
    val c = Kotoba.colors
    // Expo: the card opens the level in the saved mode ("levels.mode"); only "语法 ›" forces grammar.
    SurfaceCard(Modifier.semantics { contentDescription = "${p.level.name} ${Zh.Lib.browseLevel}" }, onClick = { app.nav.navigate("levels/${p.level.name}") }) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            LevelBadge(p.level, large = true)
            if (mine) Caption(Zh.Lib.myLevelMark, color = c.primary)
            Box(Modifier.weight(1f))
            Caption("${(p.known * 100.0 / maxOf(1, p.total)).roundToInt()}%")
        }
        ProgressBar(p.known, p.inLibrary, p.total, 8)
        Caption("${Zh.Grammar.libWords}：${Zh.Lib.levelBar(p.inLibrary, p.known, p.total)}", color = c.textSecondary)
        if (p.grammarTotal > 0) {
            ProgressBar(p.grammarKnown, p.grammarInLibrary, p.grammarTotal, 5)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Caption("${Zh.Grammar.libGrammar}：${Zh.Grammar.levelsProgress(p.grammarInLibrary, p.grammarKnown, p.grammarTotal)}", Modifier.weight(1f), color = c.textSecondary)
                Caption("${Zh.Grammar.libGrammar} ›", Modifier.clickable { app.nav.navigate("levels/${p.level.name}?mode=grammar") }.padding(4.dp), color = c.primary)
            }
        }
    }
}

/** One JLPT level: its words or its grammar points (「单词 | 语法」). */
@Composable
fun LevelWordsScreen(level: JlptLevel?, modeParam: String?) {
    val c = Kotoba.colors
    // Expo: the route's mode wins, else the saved "levels.mode" pref; the switcher sets both.
    val (savedMode, setSavedMode) = rememberPref("levels.mode", { raw -> if (jsonString(raw) == "grammar") "grammar" else "words" }, { JSONObject.quote(it) })
    var override by rememberSaveable { mutableStateOf(modeParam?.takeIf { it == "grammar" || it == "words" }) }
    val mode = override ?: savedMode
    if (mode == null) return
    val grammar = mode == "grammar"
    Scaffold(
        containerColor = c.background,
        topBar = { BackTopBar(if (level == null) Zh.Screens.levels else if (grammar) "${level.name} ${Zh.Grammar.grammar}" else Zh.Screens.levelWords(level.name)) },
    ) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            if (level == null) {
                EmptyState("等级不存在")
                return@Box
            }
            val switcher: @Composable () -> Unit = {
                Segmented(listOf(false to Zh.Grammar.libWords, true to Zh.Grammar.libGrammar), grammar, {
                    val m = if (it) "grammar" else "words"
                    setSavedMode(m)
                    override = m
                }, Modifier.fillMaxWidth())
            }
            if (grammar) GrammarLevelList(level, switcher) else LevelWordList(level, switcher)
        }
    }
}

@Composable
private fun LevelWordList(level: JlptLevel, switcher: @Composable () -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var status by rememberSaveable { mutableStateOf(LevelWordsStatus.UNLEARNED) }
    val list = remember(level, status) { PagedList<LevelWord>() }
    var adding by remember { mutableStateOf(setOf<Long>()) }
    var added by remember { mutableStateOf(setOf<Long>()) }
    var marking by remember { mutableStateOf(false) }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    val fetch: suspend (String?) -> Pair<List<LevelWord>, String?> = { cursor ->
        val page = app.core.levelWords(level, LevelWordsQuery(status, cursor, 50))
        page.items to page.nextCursor
    }
    LaunchedEffect(level, status) { list.load(true, fetch) }
    val state = rememberLazyListState()
    LoadMoreEffect(state, { list.loaded && !list.done && !list.loading }) { list.load(false, fetch) }

    LazyColumn(Modifier.fillMaxSize(), state, PaddingValues(Space.lg), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.padding(bottom = 4.dp)) {
                switcher()
                Segmented(listOf(LevelWordsStatus.UNLEARNED to Zh.Lib.unlearned, LevelWordsStatus.ALL to Zh.Lib.allWords), status, { status = it }, Modifier.fillMaxWidth())
                KButton(Zh.Lib.markLevelKnown, {
                    confirm = ConfirmRequest(Zh.Lib.markLevelKnownTitle(level.name), Zh.Lib.markLevelKnownConfirm(level.name), Zh.Lib.markLevelKnown, false) {
                        marking = true
                        scope.launch {
                            try {
                                val r = app.core.markLevelKnown(level)
                                app.toast("${Zh.Lib.markLevelKnownDoneTitle}：${Zh.Lib.markLevelKnownDone(r.created, r.updated)}")
                                list.load(true, fetch)
                            } catch (e: Exception) {
                                app.toast(errorMessage(e))
                            } finally {
                                marking = false
                            }
                        }
                    }
                }, variant = ButtonVariant.Secondary, icon = Icons.Outlined.DoneAll, loading = marking)
            }
        }
        items(list.items, key = { it.jmdictId }) { w ->
            val inLib = w.inLibrary || w.jmdictId in added
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(Radius.lg)).background(c.surface).border(1.dp, c.divider, RoundedCornerShape(Radius.lg)).padding(Space.lg),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    RubyWord(w.kanji ?: w.kana, if (w.kanji != null) w.kana else null, fontSize = 20.sp)
                    Caption(if (w.zh.isNotEmpty()) w.zh.take(3).joinToString("；") else Zh.Token.noMeaning, color = if (w.zh.isNotEmpty()) c.textSecondary else c.textMuted, maxLines = 2)
                    w.freqRank?.let { Caption(Zh.Lib.freqRank(it)) }
                }
                if (inLib) Caption(Zh.Lib.inLibrary, color = c.success)
                else {
                    val busy = w.jmdictId in adding
                    KButton(if (busy) Zh.Lib.adding else Zh.Lib.addWord, {
                        adding = adding + w.jmdictId
                        scope.launch {
                            try {
                                app.core.addLevelWord(w)
                                added = added + w.jmdictId
                            } catch (e: Exception) {
                                app.toast("${Zh.Lib.addFailed}：${errorMessage(e)}")
                            } finally {
                                adding = adding - w.jmdictId
                            }
                        }
                    }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm, icon = Icons.Filled.Add, loading = busy)
                }
            }
        }
        if (list.items.isEmpty()) {
            item {
                when {
                    !list.loaded && list.error == null -> Box(Modifier.fillMaxWidth().padding(Space.xxl), Alignment.Center) { CircularProgressIndicator() }
                    list.error != null -> ErrorView(list.error!!, { scope.launch { list.load(true, fetch) } })
                    else -> EmptyState(if (status == LevelWordsStatus.UNLEARNED) Zh.Lib.levelEmptyUnlearned else Zh.Lib.levelEmpty, icon = Icons.Outlined.CheckCircle)
                }
            }
        } else if (list.loading) {
            item { Box(Modifier.fillMaxWidth().padding(Space.lg), Alignment.Center) { CircularProgressIndicator(Modifier.size(24.dp)) } }
        }
    }
    ConfirmHost(confirm) { confirm = null }
}

@Composable
private fun GrammarLevelList(level: JlptLevel, switcher: @Composable () -> Unit) {
    val app = LocalApp.current
    val scope = rememberCoroutineScope()
    var unlearned by rememberSaveable { mutableStateOf(true) }
    val query = GrammarQuery(level, if (unlearned) GrammarStatusFilter.NEW else GrammarStatusFilter.ALL, null, null, 50)
    val list = remember(query) { PagedList<GrammarListItem>() }
    var adding by remember { mutableStateOf(setOf<Long>()) }
    var marking by remember { mutableStateOf(false) }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    val fetch: suspend (String?) -> Pair<List<GrammarListItem>, String?> = { cursor ->
        val page = app.core.listGrammar(query.copy(cursor = cursor))
        page.items to page.nextCursor
    }
    LaunchedEffect(query) { list.load(true, fetch) }
    val state = rememberLazyListState()
    LoadMoreEffect(state, { list.loaded && !list.done && !list.loading }) { list.load(false, fetch) }

    LazyColumn(Modifier.fillMaxSize(), state, PaddingValues(Space.lg), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.padding(bottom = 4.dp)) {
                switcher()
                Segmented(listOf(true to Zh.Lib.unlearned, false to Zh.Common.all), unlearned, { unlearned = it }, Modifier.fillMaxWidth())
                KButton(Zh.Grammar.markAllKnown, {
                    confirm = ConfirmRequest(Zh.Grammar.markAllKnown, Zh.Grammar.markAllConfirm(level.name), Zh.Grammar.markAllKnown, false) {
                        marking = true
                        scope.launch {
                            try {
                                val r = app.core.markGrammarLevelKnown(level)
                                app.toast(Zh.Grammar.markedKnown(r.created + r.updated))
                                list.load(true, fetch)
                            } catch (e: Exception) {
                                app.toast(errorMessage(e))
                            } finally {
                                marking = false
                            }
                        }
                    }
                }, variant = ButtonVariant.Secondary, icon = Icons.Outlined.DoneAll, loading = marking)
            }
        }
        items(list.items, key = { it.id }) { g ->
            GrammarRow(g, { app.nav.navigate("grammar/${g.id}") }, onAdd = {
                adding = adding + g.id
                scope.launch {
                    try {
                        val row = app.core.addGrammar(g.id, AddGrammar(null, null))
                        val i = list.items.indexOfFirst { it.id == g.id }
                        if (i >= 0) list.items[i] = g.copy(status = row.status, userGrammarId = row.id)
                    } catch (e: Exception) {
                        app.toast("${Zh.Lib.addFailed}：${errorMessage(e)}")
                    } finally {
                        adding = adding - g.id
                    }
                }
            }, adding = g.id in adding)
        }
        if (list.items.isEmpty()) {
            item {
                when {
                    !list.loaded && list.error == null -> Box(Modifier.fillMaxWidth().padding(Space.xxl), Alignment.Center) { CircularProgressIndicator() }
                    list.error != null -> ErrorView(list.error!!, { scope.launch { list.load(true, fetch) } })
                    else -> EmptyState(if (unlearned) Zh.Lib.levelEmptyUnlearned else Zh.Lib.levelEmpty, icon = Icons.Outlined.CheckCircle)
                }
            }
        }
        // Expo footer: spinner while a next page loads, else the attribution (also on an empty list).
        if (list.loading && list.items.isNotEmpty()) {
            item { Box(Modifier.fillMaxWidth().padding(Space.lg), Alignment.Center) { CircularProgressIndicator(Modifier.size(24.dp)) } }
        } else if (list.loaded) {
            item { Caption(Zh.Grammar.attribution, Modifier.fillMaxWidth().padding(vertical = Space.lg), align = TextAlign.Center) }
        }
    }
    ConfirmHost(confirm) { confirm = null }
}
