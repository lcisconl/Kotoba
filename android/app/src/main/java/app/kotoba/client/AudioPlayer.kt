package app.kotoba.client

import android.content.Context
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.speech.tts.TextToSpeech
import android.util.Log
import app.kotoba.core.AudioTarget
import app.kotoba.core.KotobaCore
import app.kotoba.core.audioFallbackText
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import java.util.Locale

/**
 * Plays VOICEVOX audio from the core's cache, falling back to the system TTS (Japanese) when
 * the server cannot synthesize (Expo `useAudio`). One clip at a time.
 */
class AudioPlayer(private val context: Context, private val core: KotobaCore) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var player: MediaPlayer? = null
    private var job: Job? = null
    private var tts: TextToSpeech? = null
    private var ttsReady = false

    /** Key of the target being loaded / played (`null` = idle). */
    private val _playing = MutableStateFlow<String?>(null)
    val playing: StateFlow<String?> = _playing.asStateFlow()
    private val _credit = MutableStateFlow<String?>(null)
    /** "VOICEVOX:<speaker>" of the last clip, or the fallback label. */
    val credit: StateFlow<String?> = _credit.asStateFlow()

    fun key(target: AudioTarget): String = when (target) {
        is AudioTarget.Word -> "w${target.wordId}"
        is AudioTarget.Example -> "e${target.exampleId}"
        is AudioTarget.Text -> "t${target.text.hashCode()}:${target.voiceId}"
    }

    fun play(target: AudioTarget, onError: (String) -> Unit = {}) {
        stop()
        val k = key(target)
        _playing.value = k
        job = scope.launch {
            try {
                val file = core.audioFile(target)
                _credit.value = file.credit
                val mp = MediaPlayer()
                mp.setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build())
                mp.setDataSource(file.path)
                mp.setOnCompletionListener { if (_playing.value == k) _playing.value = null; it.release(); if (player === it) player = null }
                mp.prepare()
                mp.start()
                player = mp
            } catch (e: Exception) {
                Log.i(TAG, "VOICEVOX unavailable, using system TTS", e)
                _credit.value = "系统语音（离线）"
                if (!speak(audioFallbackText(target))) onError("无法播放音频")
                _playing.value = null
            }
        }
    }

    fun stop() {
        job?.cancel()
        player?.let {
            try {
                it.stop()
            } catch (_: Exception) {
            }
            it.release()
        }
        player = null
        tts?.stop()
        _playing.value = null
    }

    private fun speak(text: String): Boolean {
        val engine = tts
        if (engine == null) {
            tts = TextToSpeech(context) { status ->
                ttsReady = status == TextToSpeech.SUCCESS
                if (ttsReady) {
                    tts?.language = Locale.JAPANESE
                    tts?.speak(text, TextToSpeech.QUEUE_FLUSH, null, "kotoba")
                }
            }
            return true
        }
        if (!ttsReady) return false
        engine.language = Locale.JAPANESE
        return engine.speak(text, TextToSpeech.QUEUE_FLUSH, null, "kotoba") == TextToSpeech.SUCCESS
    }

    private companion object {
        const val TAG = "KotobaAudio"
    }
}
