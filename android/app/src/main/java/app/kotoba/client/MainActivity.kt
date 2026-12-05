package app.kotoba.client

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.kotoba.core.CoreException
import app.kotoba.core.coreVersion
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val core = (application as KotobaApp).core
        setContent {
            MaterialTheme {
                Scaffold { padding ->
                    var url by remember { mutableStateOf("http://10.0.2.2:18100") }
                    var result by remember { mutableStateOf("") }
                    val scope = rememberCoroutineScope()
                    Column(
                        Modifier.fillMaxSize().padding(padding).padding(24.dp),
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        Text("Kotoba 原生版", style = MaterialTheme.typography.headlineMedium)
                        Text("Rust core ${coreVersion()}")
                        OutlinedTextField(url, { url = it }, Modifier.fillMaxWidth(), label = { Text("服务器地址") })
                        Button(onClick = {
                            scope.launch {
                                result = try {
                                    core.checkServer(url).toString()
                                } catch (e: CoreException) {
                                    "错误：${e.message}"
                                }
                            }
                        }) { Text("检查服务器") }
                        Text(result)
                    }
                }
            }
        }
    }
}
