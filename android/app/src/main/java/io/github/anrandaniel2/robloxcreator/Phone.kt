package io.github.anrandaniel2.robloxcreator

import android.app.Application
import android.content.ComponentName
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import rikka.shizuku.Shizuku
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The phone's shell through Shizuku, which the user installs, starts and
 * allows. Connected the way Aether does it (MIT, see third_party/aether).
 */
object Phone {
    enum class State { Missing, Asleep, Unasked, Ready }

    const val SHIZUKU = "moe.shizuku.privileged.api"

    var state by mutableStateOf(State.Missing)
        private set

    private lateinit var app: Application

    @Volatile private var service: IPhone? = null

    private val args by lazy {
        Shizuku.UserServiceArgs(ComponentName(app.packageName, PhoneService::class.java.name))
            .daemon(false)
            .processNameSuffix("phone")
            .version(app.packageManager.getPackageInfo(app.packageName, 0).longVersionCode.toInt())
    }

    fun start(app: Application) {
        this.app = app
        Shizuku.addBinderReceivedListenerSticky { refresh() }
        Shizuku.addBinderDeadListener { service = null; refresh() }
        Shizuku.addRequestPermissionResultListener { _, _ -> refresh() }
        refresh()
    }

    fun refresh() {
        val on = runCatching { Shizuku.pingBinder() }.getOrDefault(false)
        state = when {
            on && runCatching { Shizuku.checkSelfPermission() == PackageManager.PERMISSION_GRANTED }.getOrDefault(false) -> State.Ready
            on -> State.Unasked
            runCatching { app.packageManager.getPackageInfo(SHIZUKU, 0) }.isSuccess -> State.Asleep
            else -> State.Missing
        }
    }

    /** Shizuku shows its own question. */
    fun ask() {
        runCatching { Shizuku.requestPermission(0) }
    }

    @Synchronized
    private fun connect(): IPhone {
        service?.takeIf { it.asBinder().pingBinder() }?.let { return it }
        if (!runCatching { Shizuku.pingBinder() }.getOrDefault(false)) throw Refused("Shizuku isn't running; the user can start it again in its app")
        val came = CountDownLatch(1)
        var why = "it didn't answer"
        val connection = object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName?, binder: IBinder?) {
                service = IPhone.Stub.asInterface(binder)
                came.countDown()
            }

            override fun onServiceDisconnected(name: ComponentName?) {
                service = null
            }
        }
        Handler(Looper.getMainLooper()).post {
            runCatching { Shizuku.bindUserService(args, connection) }.onFailure {
                why = it.message ?: "$it"
                came.countDown()
            }
        }
        came.await(15, TimeUnit.SECONDS)
        return service ?: throw Refused("Shizuku couldn't start the shell: $why")
    }

    /** Waits for the command to end: not for the main thread. */
    fun run(command: String, seconds: Int): String = connect().run(command, seconds)

    fun stop() {
        runCatching { service?.stop() }
    }
}
