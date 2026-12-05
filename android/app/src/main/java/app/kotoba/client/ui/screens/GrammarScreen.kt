package app.kotoba.client.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AddCircleOutline
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Scaffold
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.kotoba.client.ui.BackTopBar
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.Body
import app.kotoba.client.ui.components.ButtonSize
import app.kotoba.client.ui.components.ButtonVariant
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.ConfirmHost
import app.kotoba.client.ui.components.ConfirmRequest
import app.kotoba.client.ui.components.ErrorView
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KChip
import app.kotoba.client.ui.components.KTextField
import app.kotoba.client.ui.components.LevelBadge
import app.kotoba.client.ui.components.LoadingView
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.SectionHeader
import app.kotoba.client.ui.components.SurfaceCard
import app.kotoba.client.ui.components.formatRelativeTime
import app.kotoba.client.ui.components.PollWhile
import app.kotoba.client.ui.components.StatusChip
import app.kotoba.client.ui.components.rememberAsync
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.AddGrammar
import app.kotoba.core.CardState
import app.kotoba.core.NullableString
import app.kotoba.core.UserGrammarPatch
import app.kotoba.core.WordStatus
import app.kotoba.core.sentenceSegments
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Grammar point detail: status, texts, my sentences, published examples, note, cards. */
@Composable
fun GrammarScreen(id: Long) {
    val app = LocalApp.current
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    val detail = rememberAsync(id) { app.core.grammarDetail(id) }
    // Expo refetchInterval 15 s while the Chinese text or a sentence translation is pending.
    val pending = detail.data?.let { d -> d.point.zhPending || d.examples.any { it.translationPending } } == true
    PollWhile(pending, 15_000) { detail.reload() }
    var busy by remember { mutableStateOf<String?>(null) }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    val d = detail.data
    val mine = d?.mine
    var note by remember(mine?.id, mine?.note) { mutableStateOf(mine?.note ?: "") }

    fun run(key: String, block: suspend () -> Unit) {
        busy = key
        scope.launch {
            try {
                block()
                detail.reload()
            } catch (e: Exception) {
                app.toast(errorMessage(e))
            } finally {
                busy = null
            }
        }
    }

    Scaffold(containerColor = c.background, topBar = { BackTopBar(d?.point?.pattern ?: Zh.Screens.grammar) }) { padding ->
        Box(Modifier.padding(padding).fillMaxSize()) {
            if (d == null) {
                if (detail.error != null) ErrorView(detail.error!!, { detail.reload() }) else LoadingView()
                return@Box
            }
            val point = d.point
            Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(Space.lg), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Heading(point.pattern, Modifier.weight(1f), size = 24)
                    LevelBadge(point.level, large = true)
                }
                point.romaji?.let { Caption(it) }
                if (mine != null) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                        listOf(WordStatus.LEARNING, WordStatus.KNOWN, WordStatus.IGNORED).forEach { s ->
                            StatusChip(s, selected = mine.status == s, md = true, onClick = { if (s != mine.status) run(s.name) { app.core.updateUserGrammar(mine.id, UserGrammarPatch(status = s)) } })
                        }
                        if (busy != null && busy != "remove" && busy != "note") CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                    }
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        KButton(Zh.Grammar.add, { run("add") { app.core.addGrammar(point.id, AddGrammar(null, null)) } }, Modifier.weight(1f), icon = Icons.Filled.AddCircleOutline, loading = busy == "add")
                        KButton(Zh.status(WordStatus.KNOWN), {
                            run("known") { app.core.setGrammarStatus(app.core.addGrammar(point.id, AddGrammar(null, null)).id, WordStatus.KNOWN) }
                        }, variant = ButtonVariant.Secondary, loading = busy == "known")
                    }
                }
                if (!point.detectable) Caption(Zh.Grammar.notDetectable)
                SurfaceCard {
                    GrammarTextBlock(Zh.Grammar.meaning, point.meaning, point.zhPending)
                    Spacer(Modifier.size(4.dp))
                    GrammarTextBlock(Zh.Grammar.formation, point.formation, point.zhPending)
                    Spacer(Modifier.size(4.dp))
                    GrammarTextBlock(Zh.Grammar.explanation, point.explanation, point.zhPending)
                }
                if (mine != null) {
                    SectionHeader(Zh.Grammar.myExamples)
                    if (d.examples.isEmpty()) Caption(Zh.Grammar.noSentence)
                    d.examples.forEach { e ->
                        SurfaceCard {
                            HighlightedSentence(sentenceSegments(e.text, e.spans), c.level(point.level))
                            when {
                                !e.translation.isNullOrEmpty() -> Caption(e.translation!!, color = c.textSecondary)
                                e.translationPending -> Caption(Zh.Grammar.translating)
                            }
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                e.sourceId?.let { sid -> KButton("查看原文", { app.nav.navigate("source/$sid") }, variant = ButtonVariant.Ghost, size = ButtonSize.Sm) }
                                Spacer(Modifier.weight(1f))
                                IconButton({ run("ex${e.id}") { app.core.deleteGrammarExample(e.id) } }) { Icon(Icons.Outlined.Delete, Zh.Common.delete, tint = c.textSecondary) }
                            }
                        }
                    }
                }
                SectionHeader(Zh.Grammar.publishedExamples)
                point.examples.forEach { e ->
                    SurfaceCard {
                        HighlightedSentence(sentenceSegments(e.ja, e.spans), c.level(point.level))
                        e.en?.let { Caption(it) }
                    }
                }
                if (mine != null) {
                    SectionHeader(Zh.Grammar.note)
                    KTextField(note, { note = it }, Modifier.heightIn(min = 80.dp), placeholder = Zh.Grammar.notePlaceholder, singleLine = false, minLines = 3)
                    KButton(Zh.Grammar.saveNote, {
                        run("note") {
                            app.core.updateUserGrammar(mine.id, UserGrammarPatch(note = NullableString(note.trim().ifEmpty { null })))
                            app.toast(Zh.Grammar.noteSaved)
                        }
                    }, variant = ButtonVariant.Secondary, size = ButtonSize.Sm, enabled = note.trim() != (mine.note ?: ""), loading = busy == "note")
                    SectionHeader(Zh.Grammar.cards)
                    if (d.cards.isEmpty()) Caption(Zh.Grammar.noCards)
                    d.cards.forEach { card ->
                        Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                            Body(Zh.cardType(card.cardType), Modifier.weight(1f))
                            Caption(if (card.state == CardState.NEW) Zh.status(WordStatus.NEW) else formatRelativeTime(card.dueAt))
                        }
                    }
                    KButton(Zh.Grammar.remove, {
                        confirm = ConfirmRequest(Zh.Grammar.remove, Zh.Grammar.removeConfirm, Zh.Common.delete, true) {
                            run("remove") { app.core.removeUserGrammar(mine.id); app.toast(Zh.Grammar.removed) }
                        }
                    }, variant = ButtonVariant.Ghost, icon = Icons.Outlined.Delete, loading = busy == "remove")
                }
                Caption(Zh.Grammar.attribution)
                Spacer(Modifier.size(24.dp))
            }
        }
    }
    ConfirmHost(confirm) { confirm = null }
}
