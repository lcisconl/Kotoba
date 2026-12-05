package app.kotoba.client.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.outlined.CloudOff
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.selection.selectable
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.navigation.NavHostController
import kotlinx.coroutines.delay
import app.kotoba.client.AppModel
import app.kotoba.client.AudioPlayer
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Radius
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.JlptLevel
import app.kotoba.core.KotobaCore
import app.kotoba.core.WordStatus
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

// =============================================================================================
// App-wide handles
// =============================================================================================

/** Everything a screen needs from the app shell. */
class AppHandles(
    val model: AppModel,
    val audio: AudioPlayer,
    val nav: NavHostController,
    val toast: (String) -> Unit,
) {
    val core: KotobaCore get() = model.core
    /** Screen data kept across navigation (Expo react-query cache): lists, opened readers, prefs. */
    val cache = UiCache()
}

/**
 * Small LRU of UI state that must outlive a screen's composition (a NavHost destination is
 * disposed when another screen is pushed). Main thread only.
 */
class UiCache(private val capacity: Int = 32) {
    private val map = object : LinkedHashMap<String, Any>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Any>?): Boolean = size > capacity
    }

    @Suppress("UNCHECKED_CAST")
    fun <T : Any> get(key: String): T? = map[key] as T?
    fun put(key: String, value: Any) {
        map[key] = value
    }
    fun remove(key: String) {
        map.remove(key)
    }
    fun <T : Any> getOrPut(key: String, create: () -> T): T = get(key) ?: create().also { put(key, it) }
}

val LocalApp = staticCompositionLocalOf<AppHandles> { error("no AppHandles") }

// =============================================================================================
// Async loading
// =============================================================================================

/** Result of an async load that a screen renders and can reload. */
@Stable
class AsyncState<T> internal constructor(
    private val dataState: MutableState<T?>,
    private val errorState: MutableState<Throwable?>,
    private val loadingState: MutableState<Boolean>,
    private val reloadKey: MutableState<Int>,
    private val pulled: MutableState<Boolean>,
) {
    val data: T? get() = dataState.value
    val error: Throwable? get() = errorState.value
    val loading: Boolean get() = loadingState.value
    /** A user-started [refresh] is running (pull-to-refresh indicator; polls do not show it). */
    val refreshing: Boolean get() = pulled.value && loadingState.value
    fun reload() {
        reloadKey.value++
    }
    /** Reload started by the user (pull to refresh). */
    fun refresh() {
        pulled.value = true
        reloadKey.value++
    }
    /** Replace the data locally (optimistic edits). */
    fun set(value: T?) {
        dataState.value = value
    }
}

/**
 * Runs [block] when the keys change (and on [AsyncState.reload]); keeps the previous data while
 * reloading so lists do not flash.
 */
@Composable
fun <T> rememberAsync(vararg keys: Any?, block: suspend () -> T): AsyncState<T> {
    val data = remember { mutableStateOf<T?>(null) }
    val error = remember { mutableStateOf<Throwable?>(null) }
    val loading = remember { mutableStateOf(true) }
    val reload = remember { mutableIntStateOf(0) }
    val pulled = remember { mutableStateOf(false) }
    val state = remember { AsyncState(data, error, loading, reload, pulled) }
    LaunchedEffect(*keys, reload.intValue) {
        loading.value = true
        try {
            data.value = block()
            error.value = null
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Exception) {
            error.value = e
        }
        // Not on cancellation: a newer load (key change, reload) has taken over.
        loading.value = false
        pulled.value = false
    }
    return state
}

/**
 * Calls [onPoll] every [intervalMs] for as long as [active] stays true (react-query
 * `refetchInterval` while a server flag is pending). Each poll re-reads the latest [active].
 */
@Composable
fun PollWhile(active: Boolean, intervalMs: Long, onPoll: () -> Unit) {
    val stillActive by rememberUpdatedState(active)
    val poll by rememberUpdatedState(onPoll)
    LaunchedEffect(active) {
        while (stillActive) {
            delay(intervalMs)
            if (stillActive) poll()
        }
    }
}

// =============================================================================================
// Time formatting
// =============================================================================================

private val dateFmt = DateTimeFormatter.ofPattern("yyyy-MM-dd")
private val dateTimeFmt = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm")

fun formatDate(ms: Long): String = dateFmt.format(Instant.ofEpochMilli(ms).atZone(ZoneId.systemDefault()))
fun formatDateTime(ms: Long): String = dateTimeFmt.format(Instant.ofEpochMilli(ms).atZone(ZoneId.systemDefault()))

/**
 * "刚刚" / "5 分钟前" / "3 小时前" (today) / "昨天" / "4 天前" (calendar days) / "2026-11-02"
 * (Expo `formatRelativeTime`, src/utils/time.ts). Future times read as "刚刚".
 */
fun formatRelativeTime(ms: Long, now: Long = System.currentTimeMillis()): String {
    val diff = now - ms
    if (diff < 60_000) return Zh.Common.justNow
    if (diff < 3_600_000) return Zh.Common.minutesAgo(diff / 60_000)
    val zone = ZoneId.systemDefault()
    val today = Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
    val day = Instant.ofEpochMilli(ms).atZone(zone).toLocalDate()
    if (!day.isBefore(today)) return Zh.Common.hoursAgo(diff / 3_600_000)
    val days = java.time.temporal.ChronoUnit.DAYS.between(day, today)
    return when {
        days == 1L -> Zh.Common.yesterday
        days < 30 -> Zh.Common.daysAgo(days)
        else -> formatDate(ms)
    }
}

/** "1.2 MB". */
fun formatBytes(bytes: Long): String = when {
    bytes < 1024 -> "$bytes B"
    bytes < 1024 * 1024 -> "%.1f KB".format(bytes / 1024.0)
    else -> "%.1f MB".format(bytes / 1024.0 / 1024.0)
}

// =============================================================================================
// Text, buttons
// =============================================================================================

@Composable
fun Caption(text: String, modifier: Modifier = Modifier, color: Color = Kotoba.colors.textMuted, align: TextAlign? = null, maxLines: Int = Int.MAX_VALUE) {
    Text(text, modifier, color = color, fontSize = 13.sp, lineHeight = 18.sp, textAlign = align, maxLines = maxLines, overflow = TextOverflow.Ellipsis)
}

@Composable
fun Body(text: String, modifier: Modifier = Modifier, color: Color = Kotoba.colors.text, align: TextAlign? = null, weight: FontWeight? = null, maxLines: Int = Int.MAX_VALUE) {
    Text(text, modifier, color = color, fontSize = 16.sp, lineHeight = 23.sp, textAlign = align, fontWeight = weight, maxLines = maxLines, overflow = TextOverflow.Ellipsis)
}

@Composable
fun Heading(text: String, modifier: Modifier = Modifier, color: Color = Kotoba.colors.text, align: TextAlign? = null, size: Int = 20) {
    Text(text, modifier, color = color, fontSize = size.sp, lineHeight = (size * 1.35).sp, fontWeight = FontWeight.SemiBold, textAlign = align)
}

enum class ButtonVariant { Primary, Secondary, Ghost, Danger }
enum class ButtonSize { Sm, Md, Lg }

@Composable
fun KButton(
    title: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    variant: ButtonVariant = ButtonVariant.Primary,
    size: ButtonSize = ButtonSize.Md,
    icon: ImageVector? = null,
    loading: Boolean = false,
    enabled: Boolean = true,
    fullWidth: Boolean = false,
) {
    val c = Kotoba.colors
    val (bg, fg, border) = when (variant) {
        ButtonVariant.Primary -> Triple(c.primary, c.onPrimary, c.primary)
        ButtonVariant.Secondary -> Triple(c.surface, c.primary, c.border)
        ButtonVariant.Ghost -> Triple(Color.Transparent, c.primary, Color.Transparent)
        ButtonVariant.Danger -> Triple(c.danger, c.onPrimary, c.danger)
    }
    val height = when (size) {
        ButtonSize.Sm -> 36.dp
        ButtonSize.Md -> 44.dp
        ButtonSize.Lg -> 52.dp
    }
    val fontSize = when (size) {
        ButtonSize.Sm -> 14.sp
        ButtonSize.Md -> 16.sp
        ButtonSize.Lg -> 17.sp
    }
    val active = enabled && !loading
    Row(
        modifier
            .then(if (fullWidth) Modifier.fillMaxWidth() else Modifier)
            .defaultMinSize(minHeight = height)
            .clip(RoundedCornerShape(Radius.md))
            .background(if (active) bg else bg.copy(alpha = bg.alpha * 0.5f))
            .border(BorderStroke(1.dp, if (active) border else border.copy(alpha = border.alpha * 0.5f)), RoundedCornerShape(Radius.md))
            .clickable(enabled = active, onClick = onClick)
            .padding(horizontal = if (size == ButtonSize.Sm) 12.dp else 18.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val color = if (active) fg else fg.copy(alpha = 0.6f)
        if (loading) {
            CircularProgressIndicator(Modifier.size(18.dp), color = color, strokeWidth = 2.dp)
            Spacer(Modifier.width(8.dp))
        } else if (icon != null) {
            Icon(icon, null, tint = color, modifier = Modifier.size(if (size == ButtonSize.Sm) 16.dp else 20.dp))
            Spacer(Modifier.width(6.dp))
        }
        Text(title, color = color, fontSize = fontSize, fontWeight = FontWeight.SemiBold, maxLines = 1)
    }
}

// =============================================================================================
// Surfaces, rows, sections
// =============================================================================================

@Composable
fun SurfaceCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    padded: Boolean = true,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = Kotoba.colors
    Column(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Radius.lg))
            .background(c.surface)
            .border(1.dp, c.divider, RoundedCornerShape(Radius.lg))
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .then(if (padded) Modifier.padding(Space.lg) else Modifier),
        verticalArrangement = Arrangement.spacedBy(Space.sm),
        content = content,
    )
}

@Composable
fun ListRow(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    left: (@Composable () -> Unit)? = null,
    right: (@Composable RowScope.() -> Unit)? = null,
    onClick: (() -> Unit)? = null,
    chevron: Boolean = onClick != null,
    destructive: Boolean = false,
    enabled: Boolean = true,
) {
    val c = Kotoba.colors
    Row(
        modifier
            .fillMaxWidth()
            .then(if (onClick != null) Modifier.clickable(enabled = enabled, onClick = onClick) else Modifier)
            .padding(horizontal = Space.lg, vertical = Space.md),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Space.md),
    ) {
        left?.invoke()
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Body(title, color = if (destructive) c.danger else if (enabled) c.text else c.textMuted)
            if (subtitle != null) Caption(subtitle)
        }
        right?.invoke(this)
        if (chevron) Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null, tint = c.textMuted)
    }
}

/** Rows grouped in one card with dividers. */
@Composable
fun RowGroup(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val c = Kotoba.colors
    Column(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Radius.lg))
            .background(c.surface)
            .border(1.dp, c.divider, RoundedCornerShape(Radius.lg)),
        content = content,
    )
}

@Composable
fun KDivider(modifier: Modifier = Modifier, inset: Int = 0) {
    HorizontalDivider(modifier.padding(start = inset.dp), thickness = 0.5.dp, color = Kotoba.colors.divider)
}

@Composable
fun SectionHeader(title: String, modifier: Modifier = Modifier, actionLabel: String? = null, onAction: (() -> Unit)? = null) {
    Row(modifier.fillMaxWidth().padding(top = Space.md, bottom = Space.xs), verticalAlignment = Alignment.CenterVertically) {
        Text(title, Modifier.weight(1f), color = Kotoba.colors.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
        if (actionLabel != null && onAction != null) {
            Text(actionLabel, Modifier.clickable(onClick = onAction).padding(4.dp), color = Kotoba.colors.primary, fontSize = 14.sp)
        }
    }
}

// =============================================================================================
// Badges, chips
// =============================================================================================

/** JLPT level pill: "N3", "约N2" (dashed outline), "超纲". */
@Composable
fun LevelBadge(level: JlptLevel?, modifier: Modifier = Modifier, estimated: Boolean = false, large: Boolean = false, showUnknown: Boolean = false) {
    if (level == null && !showUnknown) return
    val c = Kotoba.colors
    val color = if (level != null) c.level(level) else c.textMuted
    val label = Zh.levelLabel(level, estimated && level != null)
    val shape = RoundedCornerShape(6.dp)
    Box(
        modifier
            .semantics(mergeDescendants = true) { contentDescription = "等级 $label" }
            .clip(shape)
            .then(if (estimated) Modifier.dashedBorder(color, 6.dp) else Modifier.background(color).border(1.dp, color, shape))
            .padding(horizontal = if (large) 8.dp else 5.dp, vertical = if (large) 3.dp else 1.dp)
            .defaultMinSize(minWidth = if (large) 24.dp else 18.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = if (estimated) color else Color.White, fontSize = if (large) 13.sp else 11.sp, fontWeight = FontWeight.Bold, maxLines = 1)
    }
}

/**
 * Word / grammar status pill (Expo `StatusChip`): coloured border and dot, filled with the status
 * colour when [selected]. Pressable (a status picker) when [onClick] is given; [md] = picker size.
 */
@Composable
fun StatusChip(status: WordStatus, modifier: Modifier = Modifier, selected: Boolean = false, onClick: (() -> Unit)? = null, md: Boolean = false) {
    val c = Kotoba.colors
    val color = c.status(status)
    val fg = if (selected) c.surface else color
    val pill: @Composable (Modifier) -> Unit = { m ->
        Row(
            m.clip(RoundedCornerShape(50))
                .background(if (selected) color else Color.Transparent)
                .border(1.dp, color, RoundedCornerShape(50))
                .padding(horizontal = if (md) 12.dp else 8.dp, vertical = if (md) 6.dp else 2.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Box(Modifier.size(6.dp).clip(RoundedCornerShape(3.dp)).background(if (selected) c.surface else color))
            Text(Zh.status(status), color = fg, fontSize = if (md) 14.sp else 12.sp, lineHeight = if (md) 19.sp else 16.sp, fontWeight = FontWeight.SemiBold)
        }
    }
    if (onClick == null) {
        pill(modifier)
    } else {
        Box(
            modifier
                .defaultMinSize(minHeight = if (md) 44.dp else 0.dp)
                .clip(RoundedCornerShape(50))
                .selectable(selected, role = Role.Button, onClick = onClick),
            contentAlignment = Alignment.Center,
        ) { pill(Modifier) }
    }
}

/**
 * Filter / toggle chip (Expo `Chip`): selected = solid accent with onPrimary (white for a custom
 * [color]) text, unselected = surface with the text colour; optional small [count].
 */
@Composable
fun KChip(label: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, color: Color? = null, count: Int? = null) {
    val c = Kotoba.colors
    val accent = color ?: c.primary
    val fg = if (selected) (if (color != null) Color.White else c.onPrimary) else c.text
    Row(
        modifier
            .clip(RoundedCornerShape(50))
            .background(if (selected) accent else c.surface)
            .border(1.dp, if (selected) accent else c.border, RoundedCornerShape(50))
            .selectable(selected, role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = if (count != null) "$label $count" else label }
            .padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(label, color = fg, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1)
        if (count != null) Text(count.toString(), color = if (selected) fg else c.textMuted, fontSize = 12.sp)
    }
}

@Composable
fun <T> Segmented(options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit, modifier: Modifier = Modifier) {
    val c = Kotoba.colors
    Row(
        modifier
            .clip(RoundedCornerShape(Radius.md))
            .background(c.surfaceAlt)
            .padding(3.dp),
    ) {
        options.forEach { (value, label) ->
            val on = value == selected
            Box(
                Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(Radius.sm))
                    .background(if (on) c.surface else Color.Transparent)
                    .clickable { onSelect(value) }
                    .padding(vertical = 7.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(label, color = if (on) c.text else c.textSecondary, fontSize = 14.sp, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1)
            }
        }
    }
}

// =============================================================================================
// States
// =============================================================================================

@Composable
fun EmptyState(title: String, modifier: Modifier = Modifier, hint: String? = null, icon: ImageVector? = null, action: (@Composable () -> Unit)? = null) {
    Column(
        modifier.fillMaxWidth().padding(vertical = Space.xxl, horizontal = Space.xl),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(Space.sm),
    ) {
        if (icon != null) Icon(icon, null, tint = Kotoba.colors.textMuted, modifier = Modifier.size(40.dp))
        Heading(title, align = TextAlign.Center, size = 18)
        if (hint != null) Body(hint, color = Kotoba.colors.textSecondary, align = TextAlign.Center)
        if (action != null) {
            Spacer(Modifier.height(Space.sm))
            action()
        }
    }
}

@Composable
fun LoadingView(modifier: Modifier = Modifier, label: String? = null) {
    Column(modifier.fillMaxSize().padding(Space.xl), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        CircularProgressIndicator(color = Kotoba.colors.primary)
        if (label != null) {
            Spacer(Modifier.height(Space.md))
            Caption(label)
        }
    }
}

@Composable
fun ErrorView(error: Throwable, onRetry: (() -> Unit)?, modifier: Modifier = Modifier) {
    EmptyState(
        title = errorMessage(error),
        modifier = modifier,
        icon = if (error is app.kotoba.core.CoreException.Network) Icons.Outlined.CloudOff else Icons.Outlined.ErrorOutline,
        action = onRetry?.let { { KButton(Zh.Common.retry, it, variant = ButtonVariant.Secondary) } },
    )
}

/** Thin banner (offline, info). */
@Composable
fun Notice(text: String, modifier: Modifier = Modifier, tone: Color = Kotoba.colors.warning) {
    Row(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Radius.md))
            .background(tone.copy(alpha = 0.12f))
            .padding(horizontal = Space.md, vertical = Space.sm),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Icons.Outlined.CloudOff, null, tint = tone, modifier = Modifier.size(16.dp))
        Spacer(Modifier.width(Space.sm))
        Caption(text, color = tone)
    }
}

/** A confirm dialog driven by a nullable request. */
class ConfirmRequest(val title: String, val text: String?, val confirmLabel: String, val destructive: Boolean, val onConfirm: () -> Unit)

@Composable
fun ConfirmHost(request: ConfirmRequest?, onDismiss: () -> Unit) {
    if (request == null) return
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(request.title) },
        text = request.text?.let { { Text(it) } },
        confirmButton = {
            TextButton(onClick = { onDismiss(); request.onConfirm() }) {
                Text(request.confirmLabel, color = if (request.destructive) Kotoba.colors.danger else Kotoba.colors.primary)
            }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(Zh.Common.cancel) } },
    )
}

/** Standard screen content padding. */
val ScreenPadding = PaddingValues(horizontal = Space.lg, vertical = Space.md)

@Composable
fun WithContentColor(color: Color, content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalContentColor provides color, content = content)
}

@Composable
fun TitleText(text: String) {
    Text(text, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold)
}
