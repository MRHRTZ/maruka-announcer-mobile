package com.maruka.announcer

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.datasource.HttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy
import java.util.concurrent.Executors
import org.json.JSONObject
import org.schabi.newpipe.extractor.MediaFormat
import org.schabi.newpipe.extractor.NewPipe
import org.schabi.newpipe.extractor.ServiceList
import org.schabi.newpipe.extractor.exceptions.AgeRestrictedContentException
import org.schabi.newpipe.extractor.exceptions.ContentNotAvailableException
import org.schabi.newpipe.extractor.exceptions.GeographicRestrictionException
import org.schabi.newpipe.extractor.exceptions.PrivateContentException
import org.schabi.newpipe.extractor.localization.Localization
import org.schabi.newpipe.extractor.services.youtube.YoutubeParsingHelper
import org.schabi.newpipe.extractor.stream.DeliveryMethod
import org.schabi.newpipe.extractor.stream.StreamInfo

/**
 * Plays the song's audio in Android instead of in the web page's YouTube player. Android never
 * pauses it when the app leaves the screen, so there is no gap. The page sends commands (see
 * `bridge.js`) and gets back the same state numbers the YouTube player reports:
 * 0 ended, 1 playing, 2 paused, 3 buffering, 5 ready and waiting.
 */
object NativeAudio {
  private const val TAG = "Maruka"
  private const val ENDED = 0
  private const val PLAYING = 1
  private const val PAUSED = 2
  private const val BUFFERING = 3
  private const val CUED = 5

  /** Where the page listens; set by the activity. */
  var send: ((String) -> Unit)? = null

  private val main = Handler(Looper.getMainLooper())
  private val io = Executors.newSingleThreadExecutor()
  private var player: ExoPlayer? = null
  private var ready = false
  private lateinit var client: okhttp3.OkHttpClient
  @Volatile private var generation = 0
  private var current: String? = null
  private var retried = false
  /** The streams found for the song, best first, and which one is playing. */
  private var candidates: List<String> = emptyList()
  private var attempt = 0
  /** The song expected to play next. */
  @Volatile private var upNext: String? = null
  /** The streams found ahead of time for it, by song. Only touched on the [io] thread. */
  private var prepared: Pair<String, List<String>>? = null
  private var cueing = false
  private var lastState = -1
  private var volume = 1f

  private val ticker = object : Runnable {
    override fun run() {
      val p = player ?: return
      sendTime(p)
      if (p.isPlaying) main.postDelayed(this, 500)
    }
  }

  fun handle(context: Context, message: JSONObject) {
    when (message.optString("cmd")) {
      "load" -> load(context, message.getString("id"), message.optDouble("start", 0.0), message.optBoolean("play"))
      "prepare" -> prepare(context, message.getString("id"))
      "play" -> player?.play()
      "pause" -> player?.pause()
      "stop" -> stop()
      "seek" -> player?.let {
        it.seekTo((message.optDouble("t", 0.0) * 1000).toLong())
        sendTime(it)
      }
      "volume" -> {
        volume = (message.optDouble("v", 100.0) / 100.0).toFloat().coerceIn(0f, 1f)
        player?.volume = volume
      }
    }
  }

  private fun exo(context: Context): ExoPlayer {
    player?.let { return it }
    if (!ready) {
      NewPipe.init(AppDownloader(), Localization("en", "US"))
      ready = true
    }
    // YouTube refuses (403) a stream link that is fetched like it came from another client:
    // each link gets the headers of the client that made it, and the app clients want the byte
    // range in the link (range=) rather than in a Range header, as NewPipe does.
    val rn = java.util.concurrent.atomic.AtomicInteger()
    client = okhttp3.OkHttpClient.Builder()
      .addInterceptor { chain ->
        val req = chain.request()
        val url = req.url.toString()
        val b = req.newBuilder()
        val web = YoutubeParsingHelper.isWebStreamingUrl(url)
        when {
          YoutubeParsingHelper.isVisionOsStreamingUrl(url) ->
            b.header("User-Agent", YoutubeParsingHelper.getVisionOsUserAgent(Localization.DEFAULT))
          else -> b.header("User-Agent", AppDownloader.USER_AGENT)
        }
        if (web) {
          b.header("Origin", "https://www.youtube.com")
          b.header("Referer", "https://www.youtube.com")
        }
        var ranged = false
        if (!web) {
          val m = Regex("bytes=(\\d+)-(\\d*)").find(req.header("Range") ?: "bytes=0-")
          val from = m?.groupValues?.get(1) ?: "0"
          val to = m?.groupValues?.get(2) ?: ""
          b.removeHeader("Range")
          b.url(
            req.url.newBuilder()
              .setQueryParameter("range", "$from-$to")
              .setQueryParameter("rn", rn.incrementAndGet().toString())
              .build()
          )
          ranged = true
        }
        val res = chain.proceed(b.build())
        // The link answers 200 with just that range; the player expects 206 for a range.
        if (ranged && res.code == 200) res.newBuilder().code(206).message("Partial Content").build() else res
      }
      .build()
    val http = androidx.media3.datasource.okhttp.OkHttpDataSource.Factory(client)
    val built = ExoPlayer.Builder(context.applicationContext)
      .setMediaSourceFactory(DefaultMediaSourceFactory(http).setLoadErrorHandlingPolicy(errorPolicy))
      .setAudioAttributes(
        AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(),
        true
      )
      .setHandleAudioBecomingNoisy(true)
      .setWakeMode(C.WAKE_MODE_NETWORK)
      .build()
    built.volume = volume
    built.addListener(listener)
    player = built
    return built
  }

  /** A refused link stays refused: go straight to the next one instead of retrying it for seconds. */
  private val errorPolicy = object : DefaultLoadErrorHandlingPolicy() {
    override fun getRetryDelayMsFor(info: LoadErrorHandlingPolicy.LoadErrorInfo): Long {
      val refused = (info.exception as? HttpDataSource.InvalidResponseCodeException)?.responseCode == 403
      return if (refused) C.TIME_UNSET else super.getRetryDelayMsFor(info)
    }
  }

  /** Looks up the next song while the current one plays, so that it can start without that wait. */
  private fun prepare(context: Context, id: String) {
    exo(context)
    upNext = id
    io.execute {
      if (id != upNext || prepared?.first == id) return@execute
      try {
        prepared = id to lookup(id)
      } catch (e: Exception) {
        // Looked up again, and reported, when its turn comes.
        Log.w(TAG, "could not prepare $id", e)
      }
    }
  }

  /** Asks for the whole file, as the player does: a bad link still answers a request for a few bytes. */
  private fun refused(url: String): Boolean =
    client.newCall(okhttp3.Request.Builder().url(url).build()).execute().use { it.code == 403 }

  private fun load(context: Context, id: String, start: Double, play: Boolean) {
    val p = exo(context)
    val mine = ++generation
    current = id
    retried = false
    cueing = !play
    lastState = -1
    p.stop()
    p.clearMediaItems()
    if (play) emit(BUFFERING)
    resolve(mine, id, start, play)
  }

  /** The song's audio links, best first. Blocks on the network. */
  private fun lookup(id: String, tries: Int = 3): List<String> {
    val info = StreamInfo.getInfo(ServiceList.YouTube, "https://www.youtube.com/watch?v=$id")
    val streams = info.audioStreams.filter { it.deliveryMethod == DeliveryMethod.PROGRESSIVE_HTTP && it.isUrl }
    // AAC first (plays everywhere), then the best bit rate.
    val ranked = streams.sortedWith(
      compareByDescending<org.schabi.newpipe.extractor.stream.AudioStream> { it.format == MediaFormat.M4A }
        .thenByDescending { it.averageBitrate }
    )
    if (ranked.isEmpty()) throw ContentNotAvailableException("no audio stream")
    Log.i(TAG, "streams for $id: " + ranked.joinToString { "${it.format} ${it.averageBitrate}k web=" +
      YoutubeParsingHelper.isWebStreamingUrl(it.content) + " vos=" + YoutubeParsingHelper.isVisionOsStreamingUrl(it.content) })
    // Now and then all the links of a lookup are refused; those of another one mostly work.
    if (tries > 1 && refused(ranked[0].content)) {
      Log.i(TAG, "links for $id refused, looking again")
      return lookup(id, tries - 1)
    }
    return ranked.map { it.content }
  }

  /** Finds the audio stream off the main thread, then hands it to the player. */
  private fun resolve(mine: Int, id: String, start: Double, play: Boolean, fresh: Boolean = false) {
    io.execute {
      // Skipped while waiting for its turn.
      if (mine != generation) return@execute
      try {
        val links = prepared?.takeIf { !fresh && it.first == id }?.second ?: lookup(id)
        main.post {
          if (mine != generation) return@post
          candidates = links
          attempt = 0
          startStream(candidates[0], start, play)
        }
      } catch (e: Exception) {
        Log.w(TAG, "no audio for $id", e)
        main.post { if (mine == generation) fail(e) }
      }
    }
  }

  private fun startStream(url: String, start: Double, play: Boolean) {
    val p = player ?: return
    p.setMediaItem(MediaItem.fromUri(url), (start * 1000).toLong())
    p.playWhenReady = play
    p.prepare()
  }

  private fun fail(e: Exception) {
    // The codes the page already understands: 100 removed or private, 101 not allowed here.
    val code = when (e) {
      is AgeRestrictedContentException, is GeographicRestrictionException -> 101
      is PrivateContentException, is ContentNotAvailableException -> 100
      else -> 5
    }
    send?.invoke(JSONObject().put("e", "error").put("c", code).toString())
  }

  private fun stop() {
    generation++
    current = null
    main.removeCallbacks(ticker)
    player?.let {
      it.stop()
      it.clearMediaItems()
    }
  }

  fun release() {
    stop()
    player?.release()
    player = null
  }

  private fun emit(state: Int) {
    if (state == lastState) return
    lastState = state
    send?.invoke(JSONObject().put("e", "state").put("s", state).toString())
  }

  private fun sendTime(p: Player) {
    val duration = if (p.duration == C.TIME_UNSET) 0.0 else p.duration / 1000.0
    send?.invoke(JSONObject().put("e", "time").put("t", p.currentPosition / 1000.0).put("d", duration).toString())
  }

  private val listener = object : Player.Listener {
    override fun onPlaybackStateChanged(state: Int) {
      val p = player ?: return
      when (state) {
        Player.STATE_BUFFERING -> if (p.playWhenReady) emit(BUFFERING)
        Player.STATE_READY -> {
          sendTime(p)
          if (p.playWhenReady) emit(PLAYING) else emit(if (cueing) CUED else PAUSED)
        }
        Player.STATE_ENDED -> emit(ENDED)
      }
    }

    override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
      val p = player ?: return
      if (p.playbackState != Player.STATE_READY) return
      if (playWhenReady) {
        cueing = false
        emit(PLAYING)
      } else {
        emit(PAUSED)
      }
    }

    override fun onIsPlayingChanged(isPlaying: Boolean) {
      main.removeCallbacks(ticker)
      if (isPlaying) main.post(ticker)
    }

    override fun onPlayerError(error: PlaybackException) {
      Log.w(TAG, "player error", error)
      val id = current ?: return
      val p = player ?: return
      // This link was refused: try the next one found for the song.
      if (attempt + 1 < candidates.size) {
        attempt++
        Log.i(TAG, "trying stream ${attempt + 1} of ${candidates.size}")
        startStream(candidates[attempt], p.currentPosition / 1000.0, p.playWhenReady)
        return
      }
      // The links may simply have expired: look the song up once more.
      if (!retried) {
        retried = true
        val at = p.currentPosition / 1000.0
        val play = p.playWhenReady
        resolve(generation, id, at, play, fresh = true)
        return
      }
      failPlayback()
    }
  }

  private fun failPlayback() {
    send?.invoke(JSONObject().put("e", "error").put("c", 5).toString())
  }
}
