package io.github.anrandaniel2.robloxcreator

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** What goes on while nobody is looking. `ask` is a question that holds it up. */
data class Under(val title: String, val text: String, val progress: Float? = null, val ask: String? = null)

/**
 * Keeps the app alive and awake while a film is directed or exported, or a
 * sign-in waits to be confirmed in the Roblox app, and says so in a
 * notification. It ends when there is nothing left to do.
 */
class Work : Service() {
    private val scope = MainScope()
    private val studio get() = (application as Creator).studio
    private val notices by lazy { getSystemService(NotificationManager::class.java) }
    private var awake: PowerManager.WakeLock? = null
    private var watch: Job? = null
    private var last = 0

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        last = startId
        channels(this)
        val now = studio.under() ?: Under("Roblox Creator", "Getting started")
        val type = if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE else 0
        ServiceCompat.startForeground(this, ONGOING, ongoing(now), type)
        when (intent?.action) {
            STOP -> studio.stopAll()
            ALLOW -> studio.answer(true)
            REFUSE -> studio.answer(false)
        }
        if (awake == null) awake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "robloxcreator:work").apply { acquire(8 * 60 * 60 * 1000L) }
        if (watch?.isActive != true) watch = scope.launch { follow() }
        return START_NOT_STICKY
    }

    private suspend fun follow() {
        var shown: Under? = null
        var asked: String? = null
        var idle = 0
        while (idle < 3) {
            val now = studio.under()
            if (now == null) idle++ else {
                idle = 0
                if (now != shown) notices.notify(ONGOING, ongoing(now))
                shown = now
            }
            val ask = now?.ask?.takeIf { !studio.visible }
            if (ask != asked) if (ask != null) notices.notify(ASK, question(ask)) else notices.cancel(ASK)
            asked = ask
            delay(700)
        }
        notices.cancel(ASK)
        running = false
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        // (a start that came meanwhile keeps it, and begins to follow again)
        stopSelf(last)
    }

    override fun onDestroy() {
        running = false
        scope.cancel()
        awake?.let { if (it.isHeld) it.release() }
        super.onDestroy()
    }

    private fun action(what: String): PendingIntent =
        PendingIntent.getService(this, what.hashCode(), Intent(this, Work::class.java).setAction(what), PendingIntent.FLAG_IMMUTABLE)

    private fun ongoing(u: Under): Notification = base(this, "work", u.title, u.text).setOngoing(true).setOnlyAlertOnce(true).setShowWhen(false)
        .setCategory(NotificationCompat.CATEGORY_PROGRESS)
        .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
        .setProgress(100, ((u.progress ?: 0f) * 100).toInt(), u.progress == null)
        .addAction(0, "Stop", action(STOP))
        .build()

    private fun question(text: String): Notification = base(this, "ask", "The director asks", text).setOnlyAlertOnce(true)
        .addAction(0, "Don't allow", action(REFUSE))
        .addAction(0, "Allow", action(ALLOW))
        .build()

    companion object {
        private const val ONGOING = 1
        private const val ASK = 2
        private const val DONE = 3
        private const val STOP = "stop"
        private const val ALLOW = "allow"
        private const val REFUSE = "refuse"

        /** Started, and not done yet. */
        var running = false
            private set

        /** Only works while the app is on the screen, which is when work begins. */
        fun begin(context: Context) {
            if (running) return
            running = runCatching { ContextCompat.startForegroundService(context, Intent(context, Work::class.java)) }.isSuccess
        }

        /** Says that something is done, to someone who is elsewhere. */
        fun tell(context: Context, title: String, text: String) {
            channels(context)
            context.getSystemService(NotificationManager::class.java).notify(DONE, base(context, "done", title, text).setAutoCancel(true).build())
        }

        fun forget(context: Context) = context.getSystemService(NotificationManager::class.java).cancel(DONE)

        private fun channels(context: Context) = context.getSystemService(NotificationManager::class.java).createNotificationChannels(
            listOf(
                NotificationChannel("work", "Work under way", NotificationManager.IMPORTANCE_LOW),
                NotificationChannel("ask", "Questions from the director", NotificationManager.IMPORTANCE_HIGH),
                NotificationChannel("done", "Finished work", NotificationManager.IMPORTANCE_DEFAULT),
            ),
        )

        private fun base(context: Context, channel: String, title: String, text: String) = NotificationCompat.Builder(context, channel)
            .setSmallIcon(R.drawable.ic_mark).setColor(0xFF1C9CF0.toInt())
            .setContentTitle(title).setContentText(text.lineSequence().first()).setStyle(NotificationCompat.BigTextStyle().bigText(text.take(1500)))
            .setContentIntent(PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE))
    }
}
