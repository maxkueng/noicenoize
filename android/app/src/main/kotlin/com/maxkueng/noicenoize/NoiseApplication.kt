package com.maxkueng.noicenoize

import android.app.Application

class NoiseApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        Player.start(this)
    }
}
