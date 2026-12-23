package io.github.anrandaniel2.robloxcreator

import android.app.Application
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner

/** Holds the studio for as long as the process lives: a film goes on being made when its window is gone. */
class Creator : Application(), ViewModelStoreOwner {
    override val viewModelStore = ViewModelStore()

    val studio: Studio by lazy { ViewModelProvider(this, ViewModelProvider.AndroidViewModelFactory.getInstance(this))[Studio::class.java] }

    override fun onCreate() {
        super.onCreate()
        Phone.start(this)
    }
}
