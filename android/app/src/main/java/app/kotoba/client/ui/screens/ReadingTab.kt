package app.kotoba.client.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Book
import androidx.compose.material.icons.outlined.CameraAlt
import androidx.compose.material.icons.outlined.ContentPaste
import androidx.compose.material.icons.outlined.Description
import androidx.compose.material.icons.outlined.EditNote
import androidx.compose.material.icons.outlined.Image
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.Link
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.ConfirmHost
import app.kotoba.client.ui.components.ConfirmRequest
import app.kotoba.client.ui.components.DifficultySummary
import app.kotoba.client.ui.components.EmptyState
import app.kotoba.client.ui.components.ErrorView
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.Segmented
import app.kotoba.client.ui.components.formatRelativeTime
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Radius
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.SourceSort
import app.kotoba.core.SourceSummary
import app.kotoba.core.SourceType
import app.kotoba.core.SourcesQuery
import app.kotoba.core.WorkSummary
import app.kotoba.client.ui.components.ButtonSize
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.PollWhile
import androidx.compose.material.icons.automirrored.outlined.MenuBook
import kotlinx.coroutines.launch

fun sourceTypeIcon(t: SourceType): ImageVector = when (t) {
    SourceType.TEXT -> Icons.Outlined.Description
    SourceType.URL -> Icons.Outlined.Language
    SourceType.IMAGE -> Icons.Outlined.Image
    SourceType.MANUAL -> Icons.Outlined.EditNote
    else -> Icons.Outlined.Description
}

/** Cursor-paged list state shared by the list screens. */
class PagedList<T> {
    val items = mutableStateListOf<T>()
    var cursor by mutableStateOf<String?>(null)
    var done by mutableStateOf(false)
    var loading by mutableStateOf(false)
    /** Loading a further page (not a reload of the first one). */
    var loadingMore by mutableStateOf(false)
    var refreshing by mutableStateOf(false)
    var error by mutableStateOf<Throwable?>(null)
    var loaded by mutableStateOf(false)
    /** The library tick of the last successful first-page load (cached lists reload when it moved). */
    var stamp: Int = -1

    /**
     * Loads the first page ([reset]) or the next one. [pulled] = started by pull to refresh (shows
     * the indicator; background reloads keep the shown items without it).
     */
    suspend fun load(reset: Boolean, fetch: suspend (cursor: String?) -> Pair<List<T>, String?>, pulled: Boolean = false) {
        if (loading && !reset) return
        if (!reset && done) return
        loading = true
        loadingMore = !reset
        if (reset) refreshing = pulled && loaded
        try {
            val (page, next) = fetch(if (reset) null else cursor)
            if (reset) items.clear()
            items.addAll(page)
            cursor = next
            done = next == null
            error = null
            loaded = true
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e
        } finally {
            loading = false
            loadingMore = false
            refreshing = false
        }
    }

    /** First load, or a reload when [tick] (library changes) moved since the last one. */
    suspend fun ensureFresh(tick: Int, fetch: suspend (cursor: String?) -> Pair<List<T>, String?>) {
        if (loaded && stamp == tick && error == null) return
        load(true, fetch)
        if (error == null) stamp = tick
    }
}

/** Reading tab: import entry points, my sources (recent / by difficulty) and my works. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReadingTab() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var sort by rememberSaveable { mutableStateOf(SourceSort.RECENT) }
    var showWorks by rememberSaveable { mutableStateOf(false) }
    val list = remember(sort) { app.cache.getOrPut("sources:$sort") { PagedList<SourceSummary>() } }
    val works = remember { app.cache.getOrPut(WORKS_LIST_KEY) { PagedList<WorkSummary>() } }
    val libraryTick by app.model.libraryTick.collectAsState()
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    val fetch: suspend (String?) -> Pair<List<SourceSummary>, String?> = { cursor ->
        val page = app.core.listSources(SourcesQuery(sort = sort, sourceType = null, cursor = cursor, limit = 20))
        page.items to page.nextCursor
    }
    val fetchWorks: suspend (String?) -> Pair<List<WorkSummary>, String?> = { cursor ->
        val page = app.core.listWorks(cursor)
        page.items to page.nextCursor
    }
    LaunchedEffect(sort, libraryTick, showWorks) { if (!showWorks) list.ensureFresh(libraryTick, fetch) }
    // Works: reloaded every time they are shown (the part read last changes while reading).
    LaunchedEffect(libraryTick, showWorks) { if (showWorks) works.load(true, fetchWorks) }
    PollWhile(showWorks && works.items.analysing(), ANALYSIS_POLL_MS) { if (!works.loading) scope.launch { works.load(true, fetchWorks) } }
    val listState = rememberLazyListState()
    LoadMoreEffect(listState, {
        if (showWorks) works.loaded && !works.done && !works.loading else list.loaded && !list.done && !list.loading
    }) { if (showWorks) works.load(false, fetchWorks) else list.load(false, fetch) }
    val refreshing = if (showWorks) works.refreshing else list.refreshing

    PullToRefreshBox(refreshing, { scope.launch { if (showWorks) works.load(true, fetchWorks, pulled = true) else list.load(true, fetch, pulled = true) } }, Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), listState, contentPadding = androidx.compose.foundation.layout.PaddingValues(Space.lg), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(Space.lg), modifier = Modifier.padding(bottom = Space.xs)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        ImportButton(Icons.Outlined.ContentPaste, Zh.Reading.importText, Modifier.weight(1f)) { app.nav.navigate("import/text?url=false") }
                        ImportButton(Icons.Outlined.Link, Zh.Reading.importUrl, Modifier.weight(1f)) { app.nav.navigate("import/text?url=true") }
                        ImportButton(Icons.Outlined.CameraAlt, Zh.Reading.importImage, Modifier.weight(1f)) { app.nav.navigate("import/image") }
                        ImportButton(Icons.AutoMirrored.Outlined.MenuBook, Zh.Reading.importWork, Modifier.weight(1f)) { app.nav.navigate("import/work?paste=false") }
                    }
                    // Fixed height: the row does not jump when the sort switch hides for works.
                    Row(Modifier.heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                            HeadingTab(Zh.Reading.sources, !showWorks) { showWorks = false }
                            HeadingTab(Zh.Works.works, showWorks) { showWorks = true }
                        }
                        if (!showWorks) {
                            Segmented(listOf(SourceSort.RECENT to Zh.Reading.sortRecent, SourceSort.DIFFICULTY to Zh.Reading.sortDifficulty), sort, { sort = it }, Modifier.width(120.dp))
                        }
                    }
                }
            }
            if (showWorks) {
                items(works.items, key = { "work:" + it.id }) { w ->
                    WorkRow(
                        w,
                        onOpen = { app.nav.navigate("work/${w.id}") },
                        onContinue = {
                            val last = w.lastSourceId
                            if (last != null) {
                                app.openPart(last)
                            } else {
                                scope.launch {
                                    try {
                                        app.startWork(w.id)
                                    } catch (e: kotlinx.coroutines.CancellationException) {
                                        throw e
                                    } catch (e: Exception) {
                                        app.toast(errorMessage(e))
                                    }
                                }
                            }
                        },
                        onLongClick = {
                            confirm = ConfirmRequest("${Zh.Works.deleteWork}「${w.title}」？", Zh.Works.deleteWorkConfirm, Zh.Common.delete, true) {
                                scope.launch {
                                    try {
                                        app.deleteWork(w.id)
                                    } catch (e: kotlinx.coroutines.CancellationException) {
                                        throw e
                                    } catch (e: Exception) {
                                        app.toast(errorMessage(e))
                                    }
                                }
                            }
                        },
                    )
                }
                if (works.items.isEmpty()) {
                    item {
                        when {
                            !works.loaded && works.error == null -> Box(Modifier.fillMaxWidth().padding(Space.xxl), Alignment.Center) { CircularProgressIndicator() }
                            works.error != null -> ErrorView(works.error!!, { scope.launch { works.load(true, fetchWorks) } })
                            else -> EmptyState(Zh.Works.empty, hint = Zh.Works.emptyHint, icon = Icons.AutoMirrored.Outlined.MenuBook) {
                                KButton(Zh.Works.import, { app.nav.navigate("import/work?paste=false") }, size = ButtonSize.Sm)
                            }
                        }
                    }
                } else if (works.loadingMore) {
                    item { Box(Modifier.fillMaxWidth().padding(Space.lg), Alignment.Center) { CircularProgressIndicator(Modifier.size(24.dp)) } }
                }
                return@LazyColumn
            }
            items(list.items, key = { it.id }) { s ->
                SourceRow(s, onClick = { app.nav.navigate("source/${s.id}") }, onLongClick = {
                    confirm = ConfirmRequest("${Zh.Reading.deleteSource}「${s.title}」？", Zh.Reading.deleteSourceConfirm, Zh.Common.delete, true) {
                        scope.launch {
                            try {
                                app.core.deleteSource(s.id)
                                list.items.remove(s)
                            } catch (e: Exception) {
                                app.toast(errorMessage(e))
                            }
                        }
                    }
                })
            }
            if (list.items.isEmpty()) {
                item {
                    when {
                        !list.loaded && list.error == null -> Box(Modifier.fillMaxWidth().padding(Space.xxl), Alignment.Center) { CircularProgressIndicator() }
                        list.error != null -> ErrorView(list.error!!, { scope.launch { list.load(true, fetch) } })
                        else -> EmptyState(Zh.Reading.emptySources, hint = Zh.Reading.emptySourcesHint, icon = Icons.Outlined.Book)
                    }
                }
            } else if (list.loading && !list.refreshing) {
                item { Box(Modifier.fillMaxWidth().padding(Space.lg), Alignment.Center) { CircularProgressIndicator(Modifier.size(24.dp)) } }
            }
        }
    }
    ConfirmHost(confirm) { confirm = null }
}

/** "我的文章 | 我的作品": the selected one is a heading, the other a muted link. */
@Composable
private fun HeadingTab(label: String, selected: Boolean, onClick: () -> Unit) {
    val c = Kotoba.colors
    Text(
        label,
        Modifier.clip(RoundedCornerShape(6.dp)).combinedClickable(onClick = onClick).padding(vertical = 2.dp),
        color = if (selected) c.text else c.textMuted,
        fontSize = 18.sp,
        fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
    )
}

@Composable
private fun ImportButton(icon: ImageVector, label: String, modifier: Modifier, onClick: () -> Unit) {
    val c = Kotoba.colors
    Column(
        modifier
            .clip(RoundedCornerShape(12.dp))
            .background(c.surface)
            .border(0.5.dp, c.border, RoundedCornerShape(12.dp))
            .combinedClickable(onClick = onClick)
            .padding(vertical = 14.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(icon, null, tint = c.primary, modifier = Modifier.size(24.dp))
        Text(label, color = c.text, fontSize = 14.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun SourceRow(s: SourceSummary, onClick: () -> Unit, onLongClick: () -> Unit) {
    val c = Kotoba.colors
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Radius.lg))
            .background(c.surface)
            .border(1.dp, c.divider, RoundedCornerShape(Radius.lg))
            .combinedClickable(onClick = onClick, onLongClick = onLongClick)
            .padding(Space.lg),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Icon(sourceTypeIcon(s.sourceType), null, tint = c.textSecondary, modifier = Modifier.size(18.dp).padding(top = 2.dp))
            Text(s.title.ifBlank { Zh.sourceType(s.sourceType) }, color = c.text, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 2)
        }
        Caption(listOf(Zh.sourceType(s.sourceType), formatRelativeTime(s.createdAt), "${s.charCount} 字").joinToString(" · "), Modifier.padding(top = 4.dp))
        s.difficulty?.let { DifficultySummary(it, Modifier.padding(top = 10.dp), compact = true) }
    }
}
