package com.droidforge.sample

class Greeter(private val appName: String) {
    fun formatGreeting(user: String): String {
        return "Hello, $user — welcome to $appName"
    }
}
