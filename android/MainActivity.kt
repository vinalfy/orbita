package dev.dioxus.main

import android.os.Bundle
import androidx.activity.OnBackPressedCallback

typealias BuildConfig = dev.starlord.app.BuildConfig

class MainActivity : WryActivity() {

    private external fun onBack()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val callback = object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                onBack()
            }
        }
        onBackPressedDispatcher.addCallback(this, callback)
    }

    // Dipanggil dari Rust (JNI) setelah Back ditekan dua kali di layar paling awal.
    fun exitApp() {
        runOnUiThread {
            finishAndRemoveTask()
        }
    }
}
