package app.kotoba.client.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.kotoba.client.ui.BackTopBar
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.AudioButton
import app.kotoba.client.ui.components.Body
import app.kotoba.client.ui.components.ButtonSize
import app.kotoba.client.ui.components.ButtonVariant
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.ConfirmHost
import app.kotoba.client.ui.components.ConfirmRequest
import app.kotoba.client.ui.components.DictionaryInfo
import app.kotoba.client.ui.components.ErrorView
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KChip
import app.kotoba.client.ui.components.KDivider
import app.kotoba.client.ui.components.KTextField
import app.kotoba.client.ui.components.LevelBadge
import app.kotoba.client.ui.components.LoadingView
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.Notice
import app.kotoba.client.ui.components.RubyWord
import app.kotoba.client.ui.components.SectionHeader
import app.kotoba.client.ui.components.SurfaceCard
import app.kotoba.client.ui.components.formatDateTime
import app.kotoba.client.ui.components.PollWhile
import app.kotoba.client.ui.components.StatusChip
import app.kotoba.client.ui.components.rememberAsync
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.AudioTarget
import app.kotoba.core.Card
import app.kotoba.core.CardState
import app.kotoba.core.Example
import app.kotoba.core.MeaningSource
import app.kotoba.core.NullableString
import app.kotoba.core.TranslationSource
import app.kotoba.core.Word
import app.kotoba.core.WordDetailView
import app.kotoba.core.WordPatch
import app.kotoba.core.WordStatus
import app.kotoba.core.toHiraganaText
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private fun isKana(ch: Char) = ch in '぀'..'ヿ' || ch == 'ー'

/** Word detail: meaning, status, edit form, examples, cards, dictionary (Expo `app/word/[id].tsx`). */
@Composable
fun WordScreen(id: Long) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val detail = rememberAsync(id) { app.core.wordDetail(id) }
    val intervals = remember { app.core.pollIntervals() }
    val d = detail.data
    // Expo refetchInterval: while the meaning, the AI gloss or any example translation is pending,
    // computed from the current (possibly locally patched) view, every poll re-armed.
    val pending = d != null && (d.pending || d.word.meaning.pending || d.lookup?.aiGlossPending == true || d.examples.any { it.translationPending })
    PollWhile(pending, intervals.wordDetailMs.toLong()) { detail.reload() }
    Scaffold(containerColor = c.background, topBar = { BackTopBar(d?.word?.lemma ?: Zh.Screens.word) }) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            when {
                d == null && detail.error != null -> ErrorView(detail.error!!, { detail.reload() })
                d == null -> LoadingView()
                else -> WordBody(d, onUpdate = { detail.set(it) })
            }
        }
    }
}

@Composable
private fun WordBody(d: WordDetailView, onUpdate: (WordDetailView) -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    val word = d.word
    val readOnly = d.readOnly
    var reading by remember(word) { mutableStateOf(word.reading) }
    var custom by remember(word) { mutableStateOf(word.customMeaning ?: "") }
    var mnemonic by remember(word) { mutableStateOf(word.mnemonic ?: "") }
    var tags by remember(word) { mutableStateOf(word.tags) }
    var tagInput by remember { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    var statusBusy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    val dirty = word.reading != reading.trim() || (word.customMeaning ?: "") != custom.trim() || (word.mnemonic ?: "") != mnemonic.trim() || word.tags != tags
    val readingError = when {
        reading.trim().isEmpty() -> Zh.Lib.readingRequired
        reading.trim().all(::isKana) -> null
        else -> Zh.Lib.readingInvalid
    }
    fun setWord(w: Word) = onUpdate(d.copy(word = w))

    Column(
        Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(Space.lg),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (readOnly) Notice(Zh.Lib.offlineDetail)
        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Column(Modifier.weight(1f)) {
                RubyWord(word.lemma, word.reading, fontSize = 34.sp, weight = FontWeight.SemiBold)
                val pitch = word.pitch?.takeIf { it.isNotEmpty() }?.joinToString(" ") { "[$it]" }
                Text(
                    listOfNotNull(Zh.pos(word.pos), Zh.verbClass(word.verbClass), if (word.suru) "可接する" else null, pitch?.let { "${Zh.Lib.pitch} $it" }).joinToString(" · "),
                    Modifier.padding(top = 4.dp), color = c.textSecondary, fontSize = 14.sp,
                )
            }
            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                LevelBadge(word.level, estimated = word.levelEstimated, large = true, showUnknown = true)
                AudioButton(AudioTarget.Word(word.id, word.lemma, word.reading))
            }
        }
        SurfaceCard {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(Zh.Lib.meaning, Modifier.weight(1f), color = c.textSecondary, fontSize = 14.sp)
                Caption(if (word.customMeaning != null) Zh.meaningSource(MeaningSource.CUSTOM) else Zh.meaningSource(word.meaning.source))
            }
            Heading(
                word.customMeaning?.ifBlank { null } ?: word.meaning.zh.joinToString("；").ifEmpty { if (word.meaning.pending) Zh.Lib.meaningPending else Zh.Token.noMeaning },
                size = 18,
            )
        }

        SectionHeader(Zh.Lib.status)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            listOf(WordStatus.LEARNING, WordStatus.KNOWN, WordStatus.IGNORED).forEach { s ->
                StatusChip(s, selected = word.status == s, md = true, onClick = {
                    if (readOnly || statusBusy || s == word.status) return@StatusChip
                    statusBusy = true; error = null
                    scope.launch {
                        try {
                            setWord(app.core.updateWord(word.id, WordPatch(status = s)))
                        } catch (e: Exception) {
                            error = errorMessage(e)
                        } finally {
                            statusBusy = false
                        }
                    }
                })
            }
            if (statusBusy) CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
        }

        SectionHeader(Zh.Common.edit)
        KTextField(reading, { reading = it }, label = Zh.Lib.reading, enabled = !readOnly, error = if (reading != word.reading) readingError else null)
        KTextField(custom, { custom = it }, label = Zh.Lib.customMeaning, placeholder = Zh.Lib.customMeaningPlaceholder, enabled = !readOnly, singleLine = false)
        KTextField(mnemonic, { mnemonic = it }, label = Zh.Lib.mnemonic, placeholder = Zh.Lib.mnemonicPlaceholder, enabled = !readOnly, singleLine = false)
        Text(Zh.Lib.tags, color = c.textSecondary, fontSize = 14.sp)
        if (tags.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                tags.forEach { t ->
                    Row(
                        Modifier.clip(RoundedCornerShape(50)).background(c.surfaceAlt).then(if (!readOnly) Modifier.clickable { tags = tags - t } else Modifier)
                            .padding(start = 12.dp, end = 8.dp, top = 6.dp, bottom = 6.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text("#$t", color = c.textSecondary, fontSize = 14.sp)
                        if (!readOnly) Icon(Icons.Filled.Close, null, tint = c.textMuted, modifier = Modifier.size(14.dp))
                    }
                }
            }
        }
        if (!readOnly) {
            KTextField(tagInput, { tagInput = it }, placeholder = Zh.Lib.tagPlaceholder, imeAction = ImeAction.Done, onSubmit = {
                val tag = tagInput.trim().removePrefix("#")
                if (tag.isNotEmpty() && tag !in tags) tags = tags + tag
                tagInput = ""
            })
        }
        error?.let { Body(it, color = c.danger) }
        if (!readOnly && dirty) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                KButton(Zh.Lib.discardChanges, {
                    reading = word.reading; custom = word.customMeaning ?: ""; mnemonic = word.mnemonic ?: ""; tags = word.tags
                }, Modifier.weight(1f), variant = ButtonVariant.Secondary)
                KButton(Zh.Lib.saveChanges, {
                    if (readingError != null) return@KButton
                    saving = true; error = null
                    scope.launch {
                        try {
                            setWord(app.core.updateWord(word.id, WordPatch(
                                reading = toHiraganaText(reading.trim()),
                                customMeaning = NullableString(custom.trim().ifEmpty { null }),
                                mnemonic = NullableString(mnemonic.trim().ifEmpty { null }),
                                tags = tags,
                            )))
                        } catch (e: Exception) {
                            error = errorMessage(e)
                        } finally {
                            saving = false
                        }
                    }
                }, Modifier.weight(1f), loading = saving, enabled = readingError == null)
            }
        }

        SectionHeader(Zh.Lib.examples)
        if (d.examples.isEmpty()) Body(Zh.Lib.noExamplesHint, color = c.textMuted)
        d.examples.forEach { ex ->
            ExampleItem(ex, readOnly) { next ->
                onUpdate(d.copy(examples = if (next != null) d.examples.map { if (it.id == ex.id) next else it } else d.examples.filter { it.id != ex.id }))
            }
        }

        SectionHeader(Zh.Lib.cards)
        val cards = d.cards.filter { it.deletedAt == null }
        if (cards.isEmpty()) Body(Zh.Lib.noCards, color = c.textMuted)
        cards.forEach { card -> CardRow(card) }

        d.lookup?.let { lookup ->
            SectionHeader(Zh.Lib.dictionary)
            DictionaryInfo(lookup, onUseExample = if (readOnly) null else { ja, zh ->
                scope.launch {
                    try {
                        val ex = app.core.addTatoebaExample(word.id, ja, zh.ifBlank { null })
                        onUpdate(d.copy(examples = d.examples.filter { it.id != ex.id } + ex))
                        app.toast(Zh.Lib.addedAsExample)
                    } catch (e: Exception) {
                        app.toast("${Zh.Lib.addAsExample}：${errorMessage(e)}")
                    }
                }
            })
        }

        if (!readOnly) {
            KButton(Zh.Lib.deleteWord, {
                confirm = ConfirmRequest("${Zh.Lib.deleteWord}「${word.lemma}」？", Zh.Lib.deleteWordConfirm, Zh.Common.delete, true) {
                    scope.launch {
                        try {
                            app.core.deleteWord(word.id)
                            app.toast(Zh.Lib.wordDeleted)
                            app.nav.popBackStack()
                        } catch (e: Exception) {
                            app.toast(errorMessage(e))
                        }
                    }
                }
            }, Modifier.padding(top = 24.dp), variant = ButtonVariant.Danger, icon = Icons.Outlined.Delete, fullWidth = true)
        }
        Spacer(Modifier.size(24.dp))
    }
    ConfirmHost(confirm) { confirm = null }
}

@Composable
fun CardRow(card: Card) {
    val c = Kotoba.colors
    Column {
        Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Body(Zh.cardType(card.cardType), Modifier.weight(1f), weight = FontWeight.SemiBold)
            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Caption(if (card.suspended) Zh.Lib.cardSuspended else Zh.cardState(card.state), color = c.textSecondary)
                if (card.state != CardState.NEW) Caption(if (card.dueAt <= System.currentTimeMillis()) Zh.Lib.cardDueNow else Zh.Lib.cardDue(formatDateTime(card.dueAt)))
                Caption(Zh.Lib.cardReps(card.reps, card.lapses))
            }
        }
        KDivider()
    }
}

/** Example sentence of a word: highlighted surface, translation (edit / re-translate), audio. */
@Composable
private fun ExampleItem(ex: Example, readOnly: Boolean, onChanged: (Example?) -> Unit) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    var editing by remember(ex.id) { mutableStateOf(false) }
    var draft by remember(ex.id) { mutableStateOf(ex.translation ?: "") }
    var busy by remember(ex.id) { mutableStateOf<String?>(null) }
    var error by remember(ex.id) { mutableStateOf<String?>(null) }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    // Offsets are UTF-16 units, like Kotlin strings.
    val valid = ex.end > ex.start && ex.end.toInt() <= ex.text.length && ex.text.substring(ex.start.toInt(), ex.end.toInt()) == ex.surface

    fun run(kind: String, block: suspend () -> Unit) {
        busy = kind; error = null
        scope.launch {
            try {
                block()
            } catch (e: Exception) {
                error = errorMessage(e)
            } finally {
                busy = null
            }
        }
    }

    SurfaceCard {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                buildAnnotatedString {
                    if (valid) {
                        append(ex.text.substring(0, ex.start.toInt()))
                        withStyle(SpanStyle(fontWeight = FontWeight.SemiBold, color = c.token.newText, background = c.token.newFaintBg)) { append(ex.surface) }
                        append(ex.text.substring(ex.end.toInt()))
                    } else append(ex.text)
                },
                Modifier.weight(1f), color = c.text, fontSize = 16.sp, lineHeight = 24.sp,
            )
            AudioButton(AudioTarget.Example(ex.id, ex.text), size = 18.dp, showCredit = false)
        }
        when {
            editing -> Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                KTextField(draft, { draft = it }, placeholder = Zh.Lib.translationPlaceholder, singleLine = false)
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    KButton(Zh.Common.cancel, { editing = false }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm)
                    KButton(Zh.Common.save, {
                        run("save") { onChanged(app.core.updateExample(ex.id, draft.trim())); editing = false }
                    }, size = ButtonSize.Sm, loading = busy == "save", enabled = draft.isNotBlank())
                }
            }
            ex.translationPending -> Caption(Zh.Lib.translationPending, color = c.warning)
            !ex.translation.isNullOrEmpty() -> Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Body(ex.translation!!, color = c.textSecondary)
                Caption(when (ex.translationSource) {
                    TranslationSource.CUSTOM -> Zh.Lib.translationCustom
                    TranslationSource.AI -> Zh.Lib.translationAi
                    else -> ""
                })
            }
            else -> Caption(Zh.Lib.translationNone)
        }
        error?.let { Caption(it, color = c.danger) }
        if (!readOnly && !editing) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                KButton(Zh.Lib.editTranslation, { draft = ex.translation ?: ""; editing = true }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm)
                KButton(Zh.Lib.retranslate, { run("retranslate") { onChanged(app.core.retranslateExample(ex.id)) } }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm, loading = busy == "retranslate", enabled = !ex.translationPending)
                ex.sourceId?.let { sid -> KButton(Zh.Lib.fromSource, { app.nav.navigate("source/$sid") }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm) }
                KButton(Zh.Common.delete, {
                    confirm = ConfirmRequest(Zh.Lib.deleteExample, Zh.Lib.deleteExampleConfirm, Zh.Common.delete, true) {
                        run("delete") { app.core.deleteExample(ex.id); onChanged(null) }
                    }
                }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm, loading = busy == "delete")
            }
        }
    }
    ConfirmHost(confirm) { confirm = null }
}
