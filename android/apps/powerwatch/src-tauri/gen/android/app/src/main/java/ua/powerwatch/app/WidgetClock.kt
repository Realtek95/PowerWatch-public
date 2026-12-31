package ua.powerwatch.app

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.PowerManager
import android.util.Log
import androidx.core.content.ContextCompat
import java.util.concurrent.Executors

/** The chart is a bitmap. Redraw both the label and the line from one local
 * projection. This clock never queues a poll, claims a reminder or wakes the device. */
internal object WidgetClock : BroadcastReceiver() {
    const val ACTION = "ua.powerwatch.app.WIDGET_CLOCK"
    private const val MINUTE = 60_000L
    private val worker = Executors.newSingleThreadExecutor()
    private var registered = false
    private var deadline = 0L
    @Volatile private var precise = false

    fun interactive(context: Context) =
        context.getSystemService(PowerManager::class.java).isInteractive

    // Called under PowerWatchWidget.updateAll's lock. One non-wakeup timer
    // covers every large/2x2 instance, including after process eviction.
    fun sync(context: Context, enabled: Boolean) {
        val app = context.applicationContext
        if (enabled != registered) {
            if (enabled) {
                val filter = IntentFilter(Intent.ACTION_SCREEN_ON).apply {
                    addAction(Intent.ACTION_TIME_TICK)
                }
                ContextCompat.registerReceiver(app, this, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
            } else app.unregisterReceiver(this)
            registered = enabled
        }
        val alarm = app.getSystemService(AlarmManager::class.java)
        val intent = Intent(app, PowerWatchWidget::class.java).setAction(ACTION)
        if (!enabled) {
            if (deadline != -1L) {
                PendingIntent.getBroadcast(app, 0, intent, PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE)
                    ?.let { alarm.cancel(it) }
                deadline = -1L
            }
            return
        }
        val now = System.currentTimeMillis()
        // SCREEN_ON can be deferred while the process is cached. Keep the
        // next minute armed even when the screen is off. RTC does not wake
        // a sleeping device and updateAll skips rendering while inactive.
        val next = (now / MINUTE + 1) * MINUTE
        val exact = ReminderAlarms.exactAllowed(app)
        if (deadline == next && precise == exact) return
        val pending = PendingIntent.getBroadcast(app, 0, intent, PendingIntent.FLAG_IMMUTABLE)
        precise = false
        if (exact) {
            try {
                alarm.setExact(AlarmManager.RTC, next, pending)
                precise = true
            } catch (_: SecurityException) {
                // Access can be revoked between checking and scheduling.
            }
        }
        if (!precise) alarm.set(AlarmManager.RTC, next, pending)
        deadline = next
    }

    override fun onReceive(context: Context, intent: Intent) = receive(this, context, intent.action)

    fun receive(receiver: BroadcastReceiver, context: Context, action: String?) {
        val app = context.applicationContext
        // Use minute broadcasts opportunistically when exact alarms are denied.
        if (action == Intent.ACTION_TIME_TICK && (!interactive(app) || precise)) return
        val result = receiver.goAsync()
        worker.execute {
            try {
                PowerWatchWidget.updateAll(app, clockOnly = true)
            } catch (error: Exception) {
                Log.w("PowerWatch", "Local widget clock failed", error)
            } finally {
                result?.finish()
            }
        }
    }
}
