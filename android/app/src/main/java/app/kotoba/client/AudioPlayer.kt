package app.kotoba.client

import android.content.Context
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.util.Log
import app.kotoba.core.AudioTarget
import app.kotoba.core.KotobaCore
import app.kotoba.core.audioFallbackText
import kotlinx.coroutines.CancellationException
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
 * the server cannot synthesize (Expo `useAudio`). One clip at a time. Like the Expo store it
 * tracks the target being downloaded ([loading]) apart from the one playing ([playing]), and a
 * request sequence number makes a superseded request (stopped, or replaced by a newer play)
 * never fall back to speech nor touch the state.
 */
class AudioPlayer(private val context: Context, private val core: KotobaCore) {
    enum class Source { VOICEVOX, SPEECH }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val main = Handler(Looper.getMainLooper())
    private var player: MediaPlayer? = null
    private var job: Job? = null
    private var tts: TextToSpeech? = null
    private var ttsReady = false
    /** Expo `requestSeq`: bumped by every stop / play. */
    private var seq = 0

    private val _playing = MutableStateFlow<String?>(null)
    /** Key of the target playing (`null` = nothing). */
    val playing: StateFlow<String?> = _playing.asStateFlow()
    private val _loading = MutableStateFlow<String?>(null)
    /** Key of the target being downloaded. */
    val loading: StateFlow<String?> = _loading.asStateFlow()
    private val _lastSource = MutableStateFlow<Source?>(null)
    /** What produced the last sound (`SPEECH` = the offline system voice). */
    val lastSource: StateFlow<Source?> = _lastSource.asStateFlow()

    fun key(target: AudioTarget): String = when (target) {
        is AudioTarget.Word -> "w${target.wordId}:${target.reading}"
        is AudioTarget.Example -> "e${target.exampleId}:${target.text.hashCode()}"
        is AudioTarget.Text -> "t${"${target.text}|${target.reading}".hashCode()}:${target.voiceId}"
    }

    /** Plays [target], stopping anything else. [onError] only when even the system voice fails. */
    fun play(target: AudioTarget, onError: (String) -> Unit = {}) {
        stop()
        val mySeq = seq
        val k = key(target)
        _loading.value = k
        job = scope.launch {
            val file = try {
                core.audioFile(target)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                if (mySeq != seq) return@launch
                Log.i(TAG, "VOICEVOX unavailable, using system TTS", e)
                speakFallback(target, k, mySeq, onError)
                return@launch
            }
            if (mySeq != seq) return@launch
            try {
                val mp = MediaPlayer()
                mp.setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build())
                mp.setDataSource(file.path)
                mp.setOnCompletionListener {
                    if (mySeq == seq) _playing.value = null
                    it.release()
                    if (player === it) player = null
                }
                mp.prepare()
                mp.start()
                player = mp
                _playing.value = k
                _loading.value = null
                _lastSource.value = Source.VOICEVOX
            } catch (e: Exception) {
                Log.i(TAG, "playback failed, using system TTS", e)
                if (mySeq == seq) speakFallback(target, k, mySeq, onError)
            }
        }
    }

    /** Stops whatever is playing or loading (VOICEVOX or speech). */
    fun stop() {
        seq++
        job?.cancel()
        job = null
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
        _loading.value = null
    }

    private fun speakFallback(target: AudioTarget, k: String, mySeq: Int, onError: (String) -> Unit) {
        _playing.value = k
        _loading.value = null
        _lastSource.value = Source.SPEECH
        if (!speak(audioFallbackText(target), utteranceId(mySeq))) {
            if (mySeq == seq) _playing.value = null
            onError("无法播放音频")
        }
    }

    private fun utteranceId(s: Int) = "kotoba-$s"

    /** Speech finished / stopped / failed: clear the playing key if that request is still current. */
    private fun speechEnded(id: String?) {
        main.post { if (id == utteranceId(seq)) _playing.value = null }
    }

    private fun speak(text: String, id: String): Boolean {
        val engine = tts
        if (engine == null) {
            tts = TextToSpeech(context) { status ->
                ttsReady = status == TextToSpeech.SUCCESS
                val t = tts ?: return@TextToSpeech
                if (ttsReady) {
                    t.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                        override fun onStart(utteranceId: String?) {}
                        override fun onDone(utteranceId: String?) = speechEnded(utteranceId)
                        override fun onStop(utteranceId: String?, interrupted: Boolean) = speechEnded(utteranceId)
                        @Deprecated("Deprecated in Java")
                        override fun onError(utteranceId: String?) = speechEnded(utteranceId)
                        override fun onError(utteranceId: String?, errorCode: Int) = speechEnded(utteranceId)
                    })
                    t.language = Locale.JAPANESE
                    // Only if this request is still the current one.
                    if (id == utteranceId(seq)) t.speak(text, TextToSpeech.QUEUE_FLUSH, null, id)
                } else {
                    speechEnded(id)
                }
            }
            return true
        }
        if (!ttsReady) return false
        engine.language = Locale.JAPANESE
        return engine.speak(text, TextToSpeech.QUEUE_FLUSH, null, id) == TextToSpeech.SUCCESS
    }

    private companion object {
        const val TAG = "KotobaAudio"
    }
}
