package com.maruka.announcer

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.util.Log

/** What the page says is on air. */
data class NowPlaying(val title: String, val artist: String, val playing: Boolean, val active: Boolean)

/**
 * Keeps the app alive while it is out of sight or the screen is off, and shows the media
 * notification. The audio itself is played by the page; buttons are passed on to it.
 */
class PlaybackService : Service() {
  private lateinit var session: MediaSession
  private lateinit var wakeLock: PowerManager.WakeLock

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      getSystemService(NotificationManager::class.java).createNotificationChannel(
        NotificationChannel(CHANNEL, getString(R.string.playback_channel), NotificationManager.IMPORTANCE_LOW)
      )
    }
    session = MediaSession(this, "maruka").apply {
      setCallback(object : MediaSession.Callback() {
        override fun onPlay() = send("play")
        override fun onPause() = send("pause")
        override fun onSkipToNext() = send("nexttrack")
        override fun onSkipToPrevious() = send("previoustrack")
      })
      isActive = true
    }
    // The page still has work to do between two songs, when no audio keeps the phone awake.
    wakeLock = getSystemService(PowerManager::class.java)
      .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "maruka:playback")
      .apply { setReferenceCounted(false) }
    running = this
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    show()
    // Stopped again before it had started: Android insists on the notification first.
    if (!now.active) stopSelf()
    intent?.action?.let(::send)
    return START_NOT_STICKY
  }

  private fun show() {
    val on = now
    session.setMetadata(
      MediaMetadata.Builder()
        .putString(MediaMetadata.METADATA_KEY_TITLE, on.title)
        .putString(MediaMetadata.METADATA_KEY_ARTIST, on.artist)
        .build()
    )
    session.setPlaybackState(
      PlaybackState.Builder()
        .setActions(
          PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or
            PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS
        )
        .setState(
          if (on.playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
          PlaybackState.PLAYBACK_POSITION_UNKNOWN,
          1f
        )
        .build()
    )
    if (on.playing) wakeLock.acquire(WAKE_LIMIT_MS) else wakeLock.release()

    try {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        startForeground(ID, notification(on), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
      } else {
        startForeground(ID, notification(on))
      }
    } catch (e: IllegalStateException) {
      Log.w(TAG, "background playback refused", e)
      stopSelf()
    }
  }

  @Suppress("DEPRECATION") // The replacements need a newer Android than the oldest supported.
  private fun notification(on: NowPlaying): Notification {
    val builder =
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) Notification.Builder(this, CHANNEL)
      else Notification.Builder(this)
    val open = PendingIntent.getActivity(
      this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE
    )
    val toggle =
      if (on.playing) Notification.Action(android.R.drawable.ic_media_pause, getString(R.string.pause), button("pause"))
      else Notification.Action(android.R.drawable.ic_media_play, getString(R.string.play), button("play"))
    return builder
      .setSmallIcon(R.drawable.ic_notification)
      .setContentTitle(on.title)
      .setContentText(on.artist)
      .setContentIntent(open)
      .setOngoing(on.playing)
      .setShowWhen(false)
      .setVisibility(Notification.VISIBILITY_PUBLIC)
      .addAction(toggle)
      .addAction(Notification.Action(android.R.drawable.ic_media_next, getString(R.string.next), button("nexttrack")))
      .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken).setShowActionsInCompactView(0, 1))
      .build()
  }

  private fun button(action: String): PendingIntent = PendingIntent.getService(
    this, 0, Intent(this, PlaybackService::class.java).setAction(action), PendingIntent.FLAG_IMMUTABLE
  )

  private fun send(action: String) {
    onAction?.invoke(action)
  }

  /** Swiped away from the recent apps: the page is gone, so nothing can play any more. */
  override fun onTaskRemoved(rootIntent: Intent?) = stopSelf()

  override fun onDestroy() {
    running = null
    wakeLock.release()
    session.release()
    super.onDestroy()
  }

  companion object {
    private const val TAG = "Maruka"
    private const val CHANNEL = "playback"
    private const val ID = 1
    /** Safety net only; renewed at every song and clip. */
    private const val WAKE_LIMIT_MS = 3 * 60 * 60 * 1000L

    private var running: PlaybackService? = null
    private var now = NowPlaying("", "", playing = false, active = false)

    /** Receives the buttons pressed in the notification, on a headset or on the lock screen. */
    var onAction: ((String) -> Unit)? = null

    fun update(context: Context, state: NowPlaying) {
      now = state
      val service = running
      when {
        !state.active -> service?.stopSelf()
        service != null -> service.show()
        state.playing -> try {
          val intent = Intent(context, PlaybackService::class.java)
          if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) context.startForegroundService(intent)
          else context.startService(intent)
        } catch (e: IllegalStateException) {
          // Android only lets this start while the app is on screen.
          Log.w(TAG, "background playback refused", e)
        }
      }
    }

    fun stop() {
      now = now.copy(playing = false, active = false)
      running?.stopSelf()
    }
  }
}
