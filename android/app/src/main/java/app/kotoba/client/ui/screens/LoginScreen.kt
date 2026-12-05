package app.kotoba.client.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Visibility
import androidx.compose.material.icons.outlined.VisibilityOff
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import app.kotoba.client.AppModel
import app.kotoba.client.ui.Zh
import app.kotoba.client.ui.components.Body
import app.kotoba.client.ui.components.ButtonSize
import app.kotoba.client.ui.components.ButtonVariant
import app.kotoba.client.ui.components.Caption
import app.kotoba.client.ui.components.Heading
import app.kotoba.client.ui.components.KButton
import app.kotoba.client.ui.components.KTextField
import app.kotoba.client.ui.components.Segmented
import app.kotoba.client.ui.errorMessage
import app.kotoba.client.ui.theme.Kotoba
import app.kotoba.client.ui.theme.Space
import app.kotoba.core.Health
import kotlinx.coroutines.launch

private val USERNAME = Regex("^[A-Za-z0-9_.-]{3,32}$")

/** Sign in / register with an invite code against the user's own Kotoba server. */
@Composable
fun LoginScreen(model: AppModel) {
    val c = Kotoba.colors
    val scope = rememberCoroutineScope()
    val session = model.session.value
    var register by rememberSaveable { mutableStateOf(false) }
    var serverUrl by rememberSaveable { mutableStateOf(session.serverUrl ?: "") }
    var invite by rememberSaveable { mutableStateOf("") }
    var username by rememberSaveable { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var password2 by remember { mutableStateOf("") }
    var showPassword by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var checking by remember { mutableStateOf(false) }
    var health by remember { mutableStateOf<Health?>(null) }
    var error by remember { mutableStateOf(if (session.sessionExpired) Zh.Auth.sessionExpired else null) }

    val usernameError = if (username.isNotEmpty() && !USERNAME.matches(username.trim())) Zh.Auth.usernameInvalid else null
    val passwordError = if (register && password.isNotEmpty()) {
        when {
            password.length < 8 -> Zh.Auth.passwordTooShort
            password.length > 128 -> Zh.Auth.passwordTooLong
            else -> null
        }
    } else null
    val confirmError = if (register && password2.isNotEmpty() && password2 != password) Zh.Auth.passwordMismatch else null
    val canSubmit = serverUrl.isNotBlank() && username.isNotBlank() && password.isNotEmpty() && usernameError == null &&
        (!register || (invite.isNotBlank() && passwordError == null && password == password2))

    fun submit() {
        if (!canSubmit || busy) return
        busy = true
        error = null
        scope.launch {
            try {
                if (register) model.core.register(serverUrl, invite.trim(), username.trim(), password)
                else model.core.login(serverUrl, username.trim(), password)
            } catch (e: Exception) {
                error = errorMessage(e)
            } finally {
                busy = false
            }
        }
    }

    Column(
        Modifier
            .fillMaxSize()
            .background(c.background)
            .systemBarsPadding()
            .imePadding()
            .verticalScroll(rememberScrollState()),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(
            Modifier.widthIn(max = 440.dp).fillMaxWidth().padding(horizontal = Space.xl, vertical = Space.xxl),
            verticalArrangement = Arrangement.spacedBy(Space.lg),
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                Heading("Kotoba", size = 30)
                Body(Zh.Auth.subtitle, color = c.textSecondary)
            }
            Segmented(listOf(false to Zh.Auth.login, true to Zh.Auth.register), register, { register = it }, Modifier.fillMaxWidth())
            KTextField(
                serverUrl, { serverUrl = it; health = null },
                label = Zh.Auth.serverUrl, placeholder = Zh.Auth.serverUrlPlaceholder, hint = Zh.Auth.serverUrlHint,
                keyboardType = KeyboardType.Uri,
            )
            Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
                KButton(
                    if (checking) Zh.Auth.checking else Zh.Auth.testConnection,
                    {
                        checking = true; error = null; health = null
                        scope.launch {
                            try {
                                health = model.core.checkServer(serverUrl)
                            } catch (e: Exception) {
                                error = "无法连接服务器，请检查地址和网络（${errorMessage(e)}）"
                            } finally {
                                checking = false
                            }
                        }
                    },
                    variant = ButtonVariant.Secondary, size = ButtonSize.Sm, loading = checking, enabled = serverUrl.isNotBlank(),
                )
                health?.let { h ->
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.sm)) {
                        Caption("连接成功", color = c.success)
                        listOf(Zh.Health.db to h.db, Zh.Health.ocr to h.ocr, Zh.Health.voicevox to h.voicevox, Zh.Health.llm to h.llm).forEach { (name, ok) ->
                            Caption("$name ${if (ok) Zh.Health.ok else Zh.Health.down}", color = if (ok) c.success else c.warning)
                        }
                    }
                }
            }
            if (register) {
                KTextField(invite, { invite = it }, label = Zh.Auth.inviteCode, hint = Zh.Auth.inviteHint)
            }
            KTextField(username, { username = it }, label = Zh.Auth.username, hint = if (register) Zh.Auth.usernameHint else null, error = usernameError)
            KTextField(
                password, { password = it },
                label = Zh.Auth.password, hint = if (register) Zh.Auth.passwordHint else null, error = passwordError,
                password = !showPassword, imeAction = if (register) ImeAction.Next else ImeAction.Go, onSubmit = { if (!register) submit() },
                trailing = {
                    IconButton({ showPassword = !showPassword }) {
                        Icon(if (showPassword) Icons.Outlined.VisibilityOff else Icons.Outlined.Visibility, if (showPassword) "隐藏密码" else "显示密码")
                    }
                },
            )
            if (register) {
                KTextField(password2, { password2 = it }, label = Zh.Auth.passwordConfirm, error = confirmError, password = !showPassword, imeAction = ImeAction.Go, onSubmit = { submit() })
            }
            error?.let { Body(it, color = c.danger) }
            KButton(if (register) Zh.Auth.register else Zh.Auth.login, { submit() }, size = ButtonSize.Lg, fullWidth = true, loading = busy, enabled = canSubmit)
            KButton(if (register) Zh.Auth.toLogin else Zh.Auth.toRegister, { register = !register }, variant = ButtonVariant.Ghost, fullWidth = true)
        }
    }
}
