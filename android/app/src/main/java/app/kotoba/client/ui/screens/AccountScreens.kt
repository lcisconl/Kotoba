package app.kotoba.client.ui.screens

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Remove
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.selection.toggleable
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.BuildConfig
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
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KChip
import app.kotoba.client.ui.components.KTextField
import app.kotoba.client.ui.components.LoadingView
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.SectionHeader
import app.kotoba.client.ui.components.Segmented
import app.kotoba.client.ui.components.SurfaceCard
import app.kotoba.client.ui.components.formatBytes
import app.kotoba.client.ui.components.formatDateTime
import app.kotoba.client.ui.components.formatRelativeTime
import app.kotoba.client.ui.components.rememberAsync
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.AdminJobsQuery
import app.kotoba.core.AdminUser
import app.kotoba.core.AdminUserPatch
import app.kotoba.core.AudioTarget
import app.kotoba.core.CardType
import app.kotoba.core.CoreException
import app.kotoba.core.CreateInviteRequest
import app.kotoba.core.DeviceSession
import app.kotoba.core.JlptLevel
import app.kotoba.core.JobStatus
import app.kotoba.core.NullableJlptLevel
import app.kotoba.core.QuotaPatch
import app.kotoba.core.UserRole
import app.kotoba.core.UserSettingsPatch
import app.kotoba.core.coreVersion
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// =============================================================================================
// Settings
// =============================================================================================

private val WORD_CARD_TYPES = listOf(CardType.RECOGNITION, CardType.RECALL, CardType.LISTENING)

/** My level, furigana / grammar defaults, daily limits, card types, voice, audio cache. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    val settings by app.model.settings.collectAsState()
    val voices = rememberAsync(Unit) { app.core.listVoices() }
    var voiceSheet by remember { mutableStateOf(false) }
    // Directory walks: off the main thread.
    var cacheBytes by remember { mutableStateOf<Long?>(null) }
    LaunchedEffect(Unit) { cacheBytes = withContext(Dispatchers.IO) { app.core.cacheUsage().audioBytes.toLong() } }
    var limitDraft by remember(settings.dailyNewLimit) { mutableStateOf(settings.dailyNewLimit.toString()) }

    fun save(patch: UserSettingsPatch) {
        scope.launch {
            try {
                app.core.updateSettings(patch)
            } catch (e: Exception) {
                app.toast("${Zh.Settings.saveFailed}：${errorMessage(e)}")
            } finally {
                app.model.refreshSettings()
            }
        }
    }
    fun setLimit(n: Int) {
        val v = n.coerceIn(0, 500)
        limitDraft = v.toString()
        if (v != settings.dailyNewLimit) save(UserSettingsPatch(dailyNewLimit = v))
    }

    Scaffold(containerColor = c.background, topBar = { BackTopBar(Zh.Screens.settings) }) { padding ->
        Column(Modifier.padding(padding).fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(Space.lg), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            SectionHeader(Zh.Settings.reading)
            SurfaceCard {
                Body(Zh.Settings.myLevel, weight = FontWeight.SemiBold)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    KChip(Zh.Settings.myLevelUnset, settings.myLevel == null, { save(UserSettingsPatch(myLevel = NullableJlptLevel(null))) })
                    JlptLevel.entries.filter { it != JlptLevel.BEYOND }.forEach { l ->
                        KChip(Zh.levelLabel(l), settings.myLevel == l, { save(UserSettingsPatch(myLevel = NullableJlptLevel(l))) })
                    }
                }
                Caption(settings.myLevel?.let { Zh.Settings.myLevelCurrent(it.name) } ?: Zh.Settings.myLevelUnsetHint)
            }
            SwitchRow(Zh.Settings.furiganaDefault, Zh.Settings.furiganaHint, settings.furiganaDefault) { save(UserSettingsPatch(furiganaDefault = it)) }
            SwitchRow(Zh.Grammar.underline, null, settings.grammarUnderline) { save(UserSettingsPatch(grammarUnderline = it)) }

            SectionHeader(Zh.Settings.review)
            SurfaceCard {
                Body(Zh.Settings.dailyNewLimit, weight = FontWeight.SemiBold)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    FilledTonalIconButton({ setLimit(settings.dailyNewLimit - 5) }) { Icon(Icons.Filled.Remove, "减少") }
                    // Expo commits on submit and on end of editing (blur).
                    var focused by remember { mutableStateOf(false) }
                    KTextField(
                        limitDraft, { limitDraft = it.filter(Char::isDigit).take(3) },
                        Modifier.width(96.dp)
                            .onFocusChanged { f ->
                                if (focused && !f.hasFocus) setLimit(limitDraft.toIntOrNull() ?: 0)
                                focused = f.hasFocus
                            }
                            .semantics { contentDescription = Zh.Settings.dailyNewLimit },
                        keyboardType = KeyboardType.Number, imeAction = ImeAction.Done, onSubmit = { setLimit(limitDraft.toIntOrNull() ?: 0) },
                    )
                    FilledTonalIconButton({ setLimit(settings.dailyNewLimit + 5) }) { Icon(Icons.Filled.Add, "增加") }
                }
                Caption(Zh.Settings.dailyNewLimitHint)
            }
            SurfaceCard {
                Body(Zh.Grammar.dailyNewGrammar, weight = FontWeight.SemiBold)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    FilledTonalIconButton({ save(UserSettingsPatch(dailyNewGrammarLimit = (settings.dailyNewGrammarLimit - 1).coerceIn(0, 100))) }) { Icon(Icons.Filled.Remove, "减少") }
                    Heading(settings.dailyNewGrammarLimit.toString(), Modifier.width(56.dp), align = TextAlign.Center)
                    FilledTonalIconButton({ save(UserSettingsPatch(dailyNewGrammarLimit = (settings.dailyNewGrammarLimit + 1).coerceIn(0, 100))) }) { Icon(Icons.Filled.Add, "增加") }
                }
                Caption(Zh.Grammar.dailyNewGrammarHint)
            }
            SurfaceCard {
                Body(Zh.Settings.defaultCardTypes, weight = FontWeight.SemiBold)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    WORD_CARD_TYPES.forEach { t ->
                        val on = t in settings.defaultCardTypes
                        KChip(Zh.cardType(t), on, {
                            val next = if (on) settings.defaultCardTypes - t else WORD_CARD_TYPES.filter { it in settings.defaultCardTypes || it == t }
                            if (next.isEmpty()) app.toast(Zh.Settings.cardTypesAtLeastOne) else save(UserSettingsPatch(defaultCardTypes = next))
                        })
                    }
                }
                Caption(Zh.Settings.defaultCardTypesHint)
            }

            SectionHeader(Zh.Settings.audio)
            val voice = voices.data?.firstOrNull { it.id == settings.voiceId }
            SurfaceCard(onClick = { voiceSheet = true }) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Body(Zh.Settings.voice, weight = FontWeight.SemiBold)
                        Caption(voice?.let { "${it.speaker}（${it.style}）" } ?: if (voices.error != null) Zh.Settings.voiceNotLoaded else "#${settings.voiceId}", color = c.textSecondary)
                    }
                    Text("选择发音人", color = c.primary, fontSize = 14.sp)
                }
            }

            SectionHeader(Zh.Settings.storage)
            SurfaceCard {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Body(Zh.Settings.audioCache, weight = FontWeight.SemiBold)
                        Caption(Zh.Settings.cacheSize(formatBytes(cacheBytes ?: 0L)))
                    }
                    KButton(Zh.Settings.clearCache, {
                        scope.launch {
                            cacheBytes = withContext(Dispatchers.IO) {
                                runCatching { app.core.clearAudioCache() }
                                app.core.cacheUsage().audioBytes.toLong()
                            }
                            app.toast(Zh.Settings.cacheCleared)
                        }
                    }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm)
                }
            }
        }
    }
    if (voiceSheet) {
        ModalBottomSheet({ voiceSheet = false }, containerColor = c.surface) {
            VoiceSheet(settings.voiceId) { save(UserSettingsPatch(voiceId = it)) }
        }
    }
}

@Composable
private fun SwitchRow(title: String, hint: String?, value: Boolean, onChange: (Boolean) -> Unit) {
    val c = Kotoba.colors
    SurfaceCard {
        // One toggleable row so TalkBack announces the title with the switch (Expo accessibilityLabel).
        Row(
            Modifier.toggleable(value, role = Role.Switch, onValueChange = onChange),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Column(Modifier.weight(1f)) {
                Body(title, weight = FontWeight.SemiBold)
                hint?.let { Caption(it) }
            }
            Switch(value, null, colors = SwitchDefaults.colors(checkedTrackColor = c.primary, uncheckedTrackColor = c.border))
        }
    }
}

@Composable
private fun VoiceSheet(selected: Int, onSelect: (Int) -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val voices = rememberAsync(Unit) { app.core.listVoices() }
    val playing by app.audio.playing.collectAsState()
    var q by remember { mutableStateOf("") }
    val list = (voices.data ?: emptyList()).filter { q.isBlank() || it.speaker.contains(q.trim()) || it.style.contains(q.trim()) }
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = Space.lg).padding(bottom = Space.xl), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Heading("选择发音人", size = 18)
        KTextField(q, { q = it }, placeholder = Zh.Settings.voiceSearchPlaceholder)
        voices.error?.let { Body(errorMessage(it), color = c.danger) }
        list.forEach { v ->
            val target = AudioTarget.Text(Zh.Settings.voiceSample, null, v.id)
            val key = app.audio.key(target)
            SurfaceCard(
                if (v.id == selected) Modifier.border(1.5.dp, c.primary, RoundedCornerShape(16.dp)) else Modifier,
                onClick = { onSelect(v.id) },
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Column(Modifier.weight(1f)) {
                        Body(v.speaker, weight = FontWeight.SemiBold)
                        Caption(v.style, color = c.textSecondary)
                    }
                    if (v.id == selected) Caption("已选择", color = c.primary)
                    IconButton({ if (playing == key) app.audio.stop() else app.audio.play(target) { app.toast(Zh.Settings.voicePreviewFailed) } }) {
                        Icon(if (playing == key) Icons.Filled.Stop else Icons.Filled.PlayArrow, "试听 ${v.speaker}")
                    }
                }
            }
        }
        Caption(Zh.About.voiceCreditsHint)
    }
}

// =============================================================================================
// Sessions
// =============================================================================================

/** Signed-in devices (revoke) and password change (Expo `app/sessions.tsx`). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SessionsScreen() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    val sessions = rememberAsync(Unit) { app.core.listSessions() }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    var busy by remember { mutableStateOf<Long?>(null) }
    fun revoke(d: DeviceSession) {
        confirm = ConfirmRequest("${Zh.Auth.revokeSession}「${d.deviceName}」？", Zh.Auth.revokeSessionConfirm, Zh.Auth.revokeSession, true) {
            busy = d.id
            scope.launch {
                try {
                    app.core.revokeSession(d.id)
                    sessions.reload()
                } catch (e: Exception) {
                    app.toast(errorMessage(e))
                } finally {
                    busy = null
                }
            }
        }
    }
    fun revokeOthers(others: List<DeviceSession>) {
        confirm = ConfirmRequest(Zh.Sessions.revokeOthers, Zh.Sessions.revokeOthersConfirm(others.size), Zh.Auth.revokeSession, true) {
            scope.launch {
                for (d in others) {
                    try {
                        app.core.revokeSession(d.id)
                    } catch (e: Exception) {
                        app.toast(errorMessage(e))
                        break
                    }
                }
                sessions.reload()
            }
        }
    }
    Scaffold(containerColor = c.background, topBar = { BackTopBar(Zh.Screens.sessions) }) { padding ->
        PullToRefreshBox(sessions.refreshing, { sessions.refresh() }, Modifier.padding(padding).fillMaxSize()) {
            Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(Space.lg).padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                val list = sessions.data
                when {
                    list == null && sessions.error != null -> ErrorView(sessions.error!!, { sessions.reload() })
                    list == null -> Box(Modifier.fillMaxWidth().height(240.dp)) { LoadingView() }
                    list.isEmpty() -> Body(Zh.Sessions.empty, color = c.textMuted)
                    else -> list.forEach { d ->
                        SurfaceCard {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                    // Expo: the "当前设备" mark is inline after the name.
                                    Text(
                                        androidx.compose.ui.text.buildAnnotatedString {
                                            append(d.deviceName)
                                            if (d.current) {
                                                pushStyle(androidx.compose.ui.text.SpanStyle(color = c.primary, fontSize = 13.sp, fontWeight = FontWeight.Normal))
                                                append("  ${Zh.Auth.currentDevice}")
                                                pop()
                                            }
                                        },
                                        color = c.text, fontSize = 16.sp, lineHeight = 23.sp, fontWeight = FontWeight.SemiBold,
                                    )
                                    Caption(Zh.Auth.lastSeen(formatRelativeTime(d.lastSeenAt)), color = c.textSecondary)
                                    Caption(Zh.Sessions.createdAt(formatDateTime(d.createdAt)))
                                }
                                if (d.current) Caption(Zh.Sessions.revokeCurrentHint, Modifier.width(130.dp), align = TextAlign.End)
                                else KButton(Zh.Auth.revokeSession, { revoke(d) }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm, loading = busy == d.id)
                            }
                        }
                    }
                }
                val others = list.orEmpty().filter { !it.current }
                if (others.size > 1) KButton(Zh.Sessions.revokeOthers, { revokeOthers(others) }, variant = ButtonVariant.Ghost)

                SectionHeader(Zh.Auth.changePassword)
                PasswordForm { sessions.reload() }
            }
        }
    }
    ConfirmHost(confirm) { confirm = null }
}

/** Expo `PasswordForm` (sessions screen). */
@Composable
private fun PasswordForm(onChanged: () -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var old by remember { mutableStateOf("") }
    var new1 by remember { mutableStateOf("") }
    var new2 by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val newError = when {
        new1.isNotEmpty() && (new1.length < 8 || new1.length > 128) -> Zh.Auth.passwordHint
        new1.isNotEmpty() && new1 == old -> Zh.Auth.sameAsOld
        else -> null
    }
    val confirmError = if (new2.isNotEmpty() && new2 != new1) Zh.Auth.passwordMismatch else null
    val can = old.isNotEmpty() && new1.isNotEmpty() && newError == null && new1 == new2
    fun submit() {
        if (!can || busy) return
        busy = true
        error = null
        scope.launch {
            try {
                app.core.changePassword(old, new1)
                old = ""; new1 = ""; new2 = ""
                app.toast(Zh.Auth.passwordChanged)
                onChanged()
            } catch (e: Exception) {
                error = if (e is CoreException.Server && e.code == "invalid_credentials") Zh.Auth.wrongOld else errorMessage(e)
            } finally {
                busy = false
            }
        }
    }
    SurfaceCard {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            KTextField(old, { old = it }, label = Zh.Auth.oldPassword, password = true)
            KTextField(new1, { new1 = it }, label = Zh.Auth.newPassword, password = true, hint = Zh.Auth.passwordHint, error = newError)
            KTextField(new2, { new2 = it }, label = Zh.Auth.passwordConfirm, password = true, error = confirmError, imeAction = ImeAction.Done, onSubmit = { submit() })
            error?.let { Body(it, color = c.danger) }
            Caption(Zh.Me.changePasswordHint)
            KButton(Zh.Auth.changePassword, { submit() }, loading = busy, enabled = can, fullWidth = true)
        }
    }
}

// =============================================================================================
// About
// =============================================================================================

private fun openUrl(context: Context, url: String) {
    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
}

/** Version, data credits/licenses (required attribution) and VOICEVOX character credits. */
@Composable
fun AboutScreen() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val context = LocalContext.current
    val session by app.model.session.collectAsState()
    val voices = rememberAsync(Unit) { app.core.listVoices() }
    Scaffold(containerColor = c.background, topBar = { BackTopBar(Zh.Screens.about) }) { padding ->
        Column(Modifier.padding(padding).fillMaxSize().verticalScroll(rememberScrollState()).padding(Space.lg), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Column(Modifier.fillMaxWidth().padding(vertical = 16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Heading("Kotoba", size = 26)
                Body(Zh.About.tagline, color = c.textSecondary, align = TextAlign.Center)
                Caption("${Zh.Me.version(BuildConfig.VERSION_NAME)} · core ${coreVersion()}" + (session.serverUrl?.let { " · ${Zh.About.server} $it" } ?: ""), align = TextAlign.Center)
            }
            SectionHeader(Zh.About.dataCredits)
            Zh.About.credits.forEach { cr ->
                SurfaceCard {
                    Body(cr.name, weight = FontWeight.SemiBold)
                    Caption(cr.holder, color = c.textSecondary)
                    Caption("${Zh.About.license}：${cr.license}", color = c.text)
                    Caption("${Zh.About.usage}：${cr.use}")
                    cr.url?.let { url -> KButton("打开链接", { openUrl(context, url) }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm) }
                }
            }
            Caption(Zh.About.shareAlike)
            SectionHeader(Zh.About.voiceCredits)
            Body(Zh.About.voiceCreditsHint, color = c.textSecondary)
            SurfaceCard {
                Text(Zh.About.voiceCharacters, color = c.textSecondary, fontSize = 14.sp)
                val speakers = voices.data?.map { it.speaker }?.distinct() ?: emptyList()
                Body(if (speakers.isNotEmpty()) speakers.joinToString("、") { "VOICEVOX:$it" } else Zh.Settings.voiceNotLoaded)
            }
            Spacer(Modifier.height(24.dp))
        }
    }
}

// =============================================================================================
// Admin
// =============================================================================================

private enum class AdminTab(val label: String) { Overview("概况"), Invites("邀请码"), Users("用户"), Jobs("任务") }

/** Admin: overview, invites, users, jobs (role admin). */
@Composable
fun AdminScreen() {
    val app = LocalApp.current
    val c = Kotoba.colors
    var tab by remember { mutableStateOf(AdminTab.Overview) }
    Scaffold(containerColor = c.background, topBar = { BackTopBar(Zh.Screens.admin) }) { padding ->
        Column(Modifier.padding(padding).fillMaxSize()) {
            if (!app.core.isAdmin()) {
                EmptyState(Zh.Admin.forbidden, hint = "只有管理员可以访问此页面", icon = Icons.Outlined.Lock)
                return@Column
            }
            Segmented(AdminTab.entries.map { it to it.label }, tab, { tab = it }, Modifier.fillMaxWidth().padding(horizontal = Space.lg, vertical = 10.dp))
            Box(Modifier.weight(1f).fillMaxWidth()) {
                when (tab) {
                    AdminTab.Overview -> AdminOverview()
                    AdminTab.Invites -> AdminInvites()
                    AdminTab.Users -> AdminUsers()
                    AdminTab.Jobs -> AdminJobs()
                }
            }
        }
    }
}

/** Scrollable admin tab content with pull-to-refresh (Expo RefreshControl on every tab). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AdminTabContent(refreshing: Boolean, onRefresh: () -> Unit, content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) {
    PullToRefreshBox(refreshing, onRefresh, Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(horizontal = Space.lg).padding(bottom = Space.xl), verticalArrangement = Arrangement.spacedBy(10.dp), content = content)
    }
}

@Composable
private fun KeyValue(key: String, value: String, valueColor: androidx.compose.ui.graphics.Color = Kotoba.colors.textSecondary) {
    Row(Modifier.fillMaxWidth()) {
        Body(key, Modifier.weight(1f))
        Body(value, color = valueColor)
    }
}

@Composable
private fun AdminOverview() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val stats = rememberAsync(Unit) { app.core.adminStats() }
    val health = rememberAsync(Unit) { app.core.health() }
    AdminTabContent(stats.refreshing || health.refreshing, { stats.refresh(); health.refresh() }) {
    val s = stats.data
    if (s == null) {
        if (stats.error != null) ErrorView(stats.error!!, { stats.reload() }) else Box(Modifier.fillMaxWidth().height(200.dp)) { LoadingView() }
        return@AdminTabContent
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp), maxItemsInEachRow = 2) {
        listOf(Zh.Admin.users to s.users.toString(), Zh.Admin.words to s.words.toString(), Zh.Admin.sources to s.sources.toString(), Zh.Admin.disk to "%,d MB".format(s.diskMb)).forEach { (k, v) ->
            SurfaceCard(Modifier.weight(1f)) {
                Heading(v)
                Caption(k, color = c.textSecondary)
            }
        }
    }
    SurfaceCard {
        Text(Zh.Admin.queue, color = c.textSecondary, fontSize = 14.sp)
        if (s.queue.isEmpty()) Body(Zh.Admin.queueEmpty, color = c.textMuted)
        s.queue.forEach { (name, n) -> KeyValue(name, n.toString()) }
    }
    SurfaceCard {
        Text(Zh.Admin.services, color = c.textSecondary, fontSize = 14.sp)
        val h = health.data
        when {
            h != null -> listOf(Zh.Health.db to h.db, Zh.Health.ocr to h.ocr, Zh.Health.voicevox to h.voicevox, Zh.Health.llm to h.llm).forEach { (k, ok) ->
                KeyValue(k, if (ok) Zh.Health.ok else Zh.Health.down, if (ok) c.success else c.warning)
            }
            health.error != null -> Body(errorMessage(health.error!!), color = c.danger)
            else -> Body(Zh.Common.loading, color = c.textMuted)
        }
    }
    }
}

@Composable
private fun AdminInvites() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val invites = rememberAsync(Unit) { app.core.adminListInvites() }
    var days by remember { mutableStateOf("7") }
    var uses by remember { mutableStateOf("1") }
    var creating by remember { mutableStateOf(false) }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    fun copy(code: String) {
        context.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText("invite", code))
    }
    AdminTabContent(invites.refreshing, { invites.refresh() }) {
    SurfaceCard {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            KTextField(days, { days = it.filter(Char::isDigit) }, Modifier.weight(1f), label = Zh.Admin.expiresInDays, keyboardType = KeyboardType.Number)
            KTextField(uses, { uses = it.filter(Char::isDigit) }, Modifier.weight(1f), label = Zh.Admin.maxUses, keyboardType = KeyboardType.Number)
        }
        KButton(Zh.Admin.createInvite, {
            creating = true
            scope.launch {
                try {
                    val inv = app.core.adminCreateInvite(CreateInviteRequest(maxOf(1, days.toIntOrNull() ?: 7), maxOf(1, uses.toIntOrNull() ?: 1)))
                    copy(inv.code)
                    app.toast("${Zh.Admin.inviteCreated}：${inv.code}")
                    invites.reload()
                } catch (e: Exception) {
                    app.toast(errorMessage(e))
                } finally {
                    creating = false
                }
            }
        }, icon = Icons.Filled.Add, loading = creating)
    }
    val list = invites.data
    when {
        list == null && invites.error != null -> ErrorView(invites.error!!, { invites.reload() })
        list == null -> Box(Modifier.fillMaxWidth().height(160.dp)) { LoadingView() }
        list.isEmpty() -> Body(Zh.Admin.invitesEmpty, color = c.textMuted)
        else -> list.forEach { inv ->
            val expired = inv.expiresAt < System.currentTimeMillis()
            val usedUp = inv.uses >= inv.maxUses
            SurfaceCard {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(inv.code, color = c.text, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, fontFamily = FontFamily.Monospace)
                        Caption("${Zh.Admin.uses(inv.uses, inv.maxUses)} · ${Zh.Admin.expiresAt(formatDateTime(inv.expiresAt))}", color = c.textSecondary)
                        if (expired || usedUp) Caption(if (expired) Zh.Admin.inviteExpired else Zh.Admin.inviteUsedUp, color = c.warning)
                    }
                    KButton(Zh.Common.copy, { copy(inv.code); app.toast("${Zh.Common.copied}：${inv.code}") }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm)
                    KButton(Zh.Common.delete, {
                        confirm = ConfirmRequest(Zh.Common.delete, Zh.Admin.inviteDeleteConfirm(inv.code), Zh.Common.delete, true) {
                            scope.launch {
                                try {
                                    app.core.adminDeleteInvite(inv.code)
                                    invites.reload()
                                } catch (e: Exception) {
                                    app.toast(errorMessage(e))
                                }
                            }
                        }
                    }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm)
                }
            }
        }
    }
    }
    ConfirmHost(confirm) { confirm = null }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AdminUsers() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    val me by app.model.session.collectAsState()
    val users = rememberAsync(Unit) { app.core.adminListUsers() }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    var editing by remember { mutableStateOf<AdminUser?>(null) }
    fun patch(u: AdminUser, body: AdminUserPatch, text: String) {
        if (u.id == me.user?.id && (body.role != null || body.disabled != null)) {
            app.toast(Zh.Admin.selfLocked)
            return
        }
        confirm = ConfirmRequest(u.username, text, Zh.Common.confirm, false) {
            scope.launch {
                try {
                    app.core.adminUpdateUser(u.id, body)
                    users.reload()
                } catch (e: Exception) {
                    app.toast(errorMessage(e))
                }
            }
        }
    }
    AdminTabContent(users.refreshing, { users.refresh() }) {
    val list = users.data
    when {
        list == null && users.error != null -> ErrorView(users.error!!, { users.reload() })
        list == null -> Box(Modifier.fillMaxWidth().height(160.dp)) { LoadingView() }
        list.isEmpty() -> Body("没有用户", color = c.textMuted)
        else -> list.forEach { u ->
            SurfaceCard {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Body(u.username, weight = FontWeight.SemiBold)
                        if (u.id == me.user?.id) Caption(Zh.Admin.you, color = c.primary)
                    }
                    KChip(Zh.Me.role(u.role == UserRole.ADMIN), u.role == UserRole.ADMIN, {})
                    if (u.disabled) KChip(Zh.Admin.disabled, false, {})
                }
                Caption(listOf(Zh.Admin.wordCount(u.wordCount), Zh.Admin.ocrQuota(u.ocrToday, u.quota.ocrPerDay), Zh.Admin.storageQuota(u.quota.storageMb), Zh.Admin.createdAt(formatDateTime(u.createdAt))).joinToString(" · "), color = c.textSecondary)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    KButton(if (u.disabled) Zh.Admin.enable else Zh.Admin.disable, {
                        patch(u, AdminUserPatch(disabled = !u.disabled), if (u.disabled) Zh.Admin.enableConfirm(u.username) else Zh.Admin.disableConfirm(u.username))
                    }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm)
                    KButton(if (u.role == UserRole.ADMIN) Zh.Admin.makeUser else Zh.Admin.makeAdmin, {
                        val admin = u.role == UserRole.ADMIN
                        patch(u, AdminUserPatch(role = if (admin) UserRole.USER else UserRole.ADMIN), if (admin) Zh.Admin.makeUserConfirm(u.username) else Zh.Admin.makeAdminConfirm(u.username))
                    }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm)
                    KButton(Zh.Admin.editQuota, { editing = u }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm)
                }
            }
        }
    }
    }
    ConfirmHost(confirm) { confirm = null }
    editing?.let { u ->
        ModalBottomSheet({ editing = null }, containerColor = c.surface) {
            var ocr by remember(u.id) { mutableStateOf(u.quota.ocrPerDay.toString()) }
            var storage by remember(u.id) { mutableStateOf(u.quota.storageMb.toString()) }
            var busy by remember { mutableStateOf(false) }
            val valid = ocr.isNotEmpty() && ocr.all(Char::isDigit) && storage.isNotEmpty() && storage.all(Char::isDigit)
            Column(Modifier.padding(horizontal = Space.lg).padding(bottom = Space.xl), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Heading("${Zh.Admin.editQuota} · ${u.username}", size = 18)
                KTextField(ocr, { ocr = it }, label = Zh.Admin.ocrPerDay, keyboardType = KeyboardType.Number, error = if (!valid) Zh.Admin.quotaInvalid else null)
                KTextField(storage, { storage = it }, label = Zh.Admin.storageMb, keyboardType = KeyboardType.Number)
                KButton(Zh.Common.save, {
                    busy = true
                    scope.launch {
                        try {
                            app.core.adminUpdateUser(u.id, AdminUserPatch(quota = QuotaPatch(ocr.toInt(), storage.toInt())))
                            editing = null
                            users.reload()
                        } catch (e: Exception) {
                            app.toast(errorMessage(e))
                        } finally {
                            busy = false
                        }
                    }
                }, loading = busy, enabled = valid, fullWidth = true)
            }
        }
    }
}

@Composable
private fun AdminJobs() {
    val app = LocalApp.current
    val c = Kotoba.colors
    var status by remember { mutableStateOf<JobStatus?>(null) }
    val jobs = rememberAsync(status) { app.core.adminListJobs(AdminJobsQuery(status)) }
    // Expo refetchInterval: 5000 while the jobs tab is shown.
    LaunchedEffect(Unit) {
        while (true) {
            kotlinx.coroutines.delay(5_000)
            if (!jobs.loading) jobs.reload()
        }
    }
    AdminTabContent(jobs.refreshing, { jobs.refresh() }) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        KChip(Zh.Common.all, status == null, { status = null })
        listOf(JobStatus.QUEUED, JobStatus.RUNNING, JobStatus.FAILED, JobStatus.DONE).forEach { s ->
            KChip(Zh.jobStatus(s, admin = true), status == s, { status = s })
        }
    }
    val list = jobs.data
    when {
        list == null && jobs.error != null -> ErrorView(jobs.error!!, { jobs.reload() })
        list == null -> Box(Modifier.fillMaxWidth().height(160.dp)) { LoadingView() }
        list.isEmpty() -> Body(Zh.Admin.jobsEmpty, color = c.textMuted)
        else -> list.forEach { j ->
            SurfaceCard {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Body("#${j.id} ${Zh.jobType(j.jobType)}", Modifier.weight(1f), weight = FontWeight.SemiBold)
                    Caption(Zh.jobStatus(j.status, admin = true), color = when (j.status) {
                        JobStatus.FAILED -> c.danger
                        JobStatus.DONE -> c.success
                        else -> c.warning
                    })
                }
                Caption(Zh.Admin.jobUpdated(formatRelativeTime(j.updatedAt)))
                j.error?.let { Caption(it, color = c.danger) }
            }
        }
    }
    }
}
