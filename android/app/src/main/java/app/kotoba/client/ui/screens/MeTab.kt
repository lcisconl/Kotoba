package app.kotoba.client.ui.screens

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Logout
import androidx.compose.material.icons.filled.Person
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import app.kotoba.client.BuildConfig
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.ButtonVariant
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.ConfirmHost
import app.kotoba.client.ui.components.ConfirmRequest
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KDivider
import app.kotoba.client.ui.components.KTextField
import app.kotoba.client.ui.components.ListRow
import app.kotoba.client.ui.components.LocalApp
import app.kotoba.client.ui.components.RowGroup
import app.kotoba.client.ui.components.SectionHeader
import app.kotoba.client.ui.components.SurfaceCard
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.CoreException
import app.kotoba.core.ExportFile
import app.kotoba.core.ExportKind
import app.kotoba.core.UserRole
import app.kotoba.core.coreVersion
import kotlinx.coroutines.launch
import java.io.File

/** Opens the share sheet for a saved export file. */
fun shareFile(context: Context, file: ExportFile) {
    val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", File(file.path))
    val send = Intent(Intent.ACTION_SEND).apply {
        type = file.mimeType
        putExtra(Intent.EXTRA_STREAM, uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
    context.startActivity(Intent.createChooser(send, file.fileName))
}

/** Me tab: account, links to settings/stats/levels/sessions/admin/about, export, logout. */
@Composable
fun MeTab() {
    val app = LocalApp.current
    val c = Kotoba.colors
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val session by app.model.session.collectAsState()
    val sync by app.model.sync.collectAsState()
    val user = session.user
    var exporting by remember { mutableStateOf<ExportKind?>(null) }
    var loggingOut by remember { mutableStateOf(false) }
    var confirm by remember { mutableStateOf<ConfirmRequest?>(null) }
    var changingPassword by remember { mutableStateOf(false) }

    fun export(kind: ExportKind) {
        exporting = kind
        scope.launch {
            try {
                shareFile(context, app.core.exportFile(kind))
            } catch (e: Exception) {
                app.toast("${Zh.Me.exportFailed}：${errorMessage(e)}")
            } finally {
                exporting = null
            }
        }
    }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(Space.lg), verticalArrangement = Arrangement.spacedBy(Space.sm)) {
        SurfaceCard {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                Box(Modifier.size(52.dp).clip(CircleShape).background(c.primaryMuted), Alignment.Center) {
                    Icon(Icons.Filled.Person, null, tint = c.primary, modifier = Modifier.size(28.dp))
                }
                Column(Modifier.weight(1f)) {
                    Heading(user?.username ?: "", size = 18)
                    Caption(if (user != null) Zh.Me.role(user.role == UserRole.ADMIN) else "", color = c.textSecondary)
                    Caption("${Zh.Me.server}：${session.serverUrl ?: ""}", maxLines = 1)
                }
            }
        }
        Caption(if (sync.pendingCount > 0) Zh.Me.syncPending(sync.pendingCount) else Zh.Me.syncUpToDate)

        SectionHeader(Zh.Me.learning)
        RowGroup {
            ListRow(Zh.Me.settings, subtitle = Zh.Me.settingsHint, onClick = { app.nav.navigate("settings") })
            KDivider(inset = 16)
            ListRow(Zh.Me.stats, onClick = { app.nav.navigate("stats") })
            KDivider(inset = 16)
            ListRow(Zh.Me.levels, onClick = { app.nav.navigate("levels") })
        }

        SectionHeader(Zh.Me.data)
        RowGroup {
            ListRow(if (exporting == ExportKind.CSV) Zh.Me.exporting else Zh.Me.exportCsv, subtitle = Zh.Me.exportCsvHint, onClick = { export(ExportKind.CSV) }, chevron = false, enabled = exporting == null)
            KDivider(inset = 16)
            ListRow(if (exporting == ExportKind.ANKI) Zh.Me.exporting else Zh.Me.exportAnki, subtitle = Zh.Me.exportAnkiHint, onClick = { export(ExportKind.ANKI) }, chevron = false, enabled = exporting == null)
        }

        SectionHeader(Zh.Me.account)
        RowGroup {
            ListRow(Zh.Me.sessions, subtitle = Zh.Me.sessionsHint, onClick = { app.nav.navigate("sessions") })
            KDivider(inset = 16)
            ListRow(Zh.Auth.changePassword, subtitle = Zh.Me.changePasswordHint, onClick = { changingPassword = true })
            if (user?.role == UserRole.ADMIN) {
                KDivider(inset = 16)
                ListRow(Zh.Me.admin, subtitle = Zh.Me.adminHint, onClick = { app.nav.navigate("admin") })
            }
        }

        SectionHeader(Zh.Me.other)
        RowGroup {
            ListRow(Zh.Me.about, subtitle = Zh.Me.aboutHint, onClick = { app.nav.navigate("about") })
        }

        KButton(
            Zh.Auth.logout,
            {
                confirm = ConfirmRequest(Zh.Auth.logout, Zh.Auth.logoutConfirm, Zh.Auth.logout, true) {
                    loggingOut = true
                    scope.launch {
                        try {
                            app.core.logout()
                        } catch (e: Exception) {
                            app.toast(errorMessage(e))
                        } finally {
                            loggingOut = false
                        }
                    }
                }
            },
            Modifier.padding(top = Space.xl),
            variant = ButtonVariant.Danger, icon = Icons.AutoMirrored.Outlined.Logout, loading = loggingOut, fullWidth = true,
        )
        Caption("${Zh.Me.version(BuildConfig.VERSION_NAME)} · core ${coreVersion()}", Modifier.padding(top = Space.sm).align(Alignment.CenterHorizontally), align = TextAlign.Center)
    }
    ConfirmHost(confirm) { confirm = null }
    if (changingPassword) ChangePasswordDialog { changingPassword = false }
}

@Composable
private fun ChangePasswordDialog(onDismiss: () -> Unit) {
    val app = LocalApp.current
    val scope = rememberCoroutineScope()
    var old by remember { mutableStateOf("") }
    var new1 by remember { mutableStateOf("") }
    var new2 by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val valid = old.isNotEmpty() && new1.length in 8..128 && new1 == new2 && new1 != old
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(Zh.Auth.changePassword) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(Space.sm)) {
                KTextField(old, { old = it }, label = Zh.Auth.oldPassword, password = true)
                KTextField(new1, { new1 = it }, label = Zh.Auth.newPassword, password = true, hint = Zh.Auth.passwordHint,
                    error = when {
                        new1.isNotEmpty() && new1.length < 8 -> Zh.Auth.passwordTooShort
                        new1.isNotEmpty() && new1 == old -> Zh.Auth.sameAsOld
                        else -> null
                    })
                KTextField(new2, { new2 = it }, label = Zh.Auth.passwordConfirm, password = true, error = if (new2.isNotEmpty() && new2 != new1) Zh.Auth.passwordMismatch else null)
                error?.let { Caption(it, color = Kotoba.colors.danger) }
            }
        },
        confirmButton = {
            TextButton(enabled = valid && !busy, onClick = {
                busy = true
                scope.launch {
                    try {
                        app.core.changePassword(old, new1)
                        app.toast(Zh.Auth.passwordChanged)
                        onDismiss()
                    } catch (e: Exception) {
                        error = if (e is CoreException.Server && e.status.toInt() == 400) Zh.Auth.wrongOld else errorMessage(e)
                    } finally {
                        busy = false
                    }
                }
            }) { Text(Zh.Common.save) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(Zh.Common.cancel) } },
    )
}
