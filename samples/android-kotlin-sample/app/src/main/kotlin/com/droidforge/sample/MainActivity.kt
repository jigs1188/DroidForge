package com.droidforge.sample

import android.os.Bundle
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity

class MainActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        val greeter = Greeter(getString(R.string.app_name))
        val label = TextView(this)
        label.text = greeter.formatGreeting("Developer")
    }
}
