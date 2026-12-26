//! TankDrop Android MainActivity (stub).
//!
//! Thin shell wiring to tankdrop-core via UniFFI/JNI (binding TBD).
//! Foreground service + SAF / MediaStore scoped grants + interface rebinding
//! handled in Phase 2.

package com.tankdrop

import android.os.Bundle
import androidx.appcompat.app.AppCompatActivity

class MainActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // UI wiring TBD
    }
}
